"""Replay home navigation with anonymous synthetic history in isolated Kai WebView contexts.

Uses the asset cache described in performance.md. Without --interval, run one
case. For a longer matrix pass --count 144 --interval 600, in seconds.
"""
import argparse
from datetime import datetime, timezone
from itertools import product
import json
from pathlib import Path
import random
import time
from urllib.parse import urlsplit

from playwright.sync_api import Error, sync_playwright
from performance import load_cache, lookup, snapshot, ROOT, SHELL

SIZES = [(360, 640), (540, 740), (800, 600), (1280, 720), (1440, 900), (1920, 1080)]
CASES = list(product(SIZES, ("eng", "pt-BR"), ("reduce", "no-preference"),
                     ("before", "after"), ("cached", "missing-hero", "missing-posters")))
random.Random(480).shuffle(CASES)
INIT = r"""
if (location.hostname !== 'stremio.zarg.me') return;
localStorage.setItem("stremio-kai-welcomed","true");
const items = {};
films.forEach(({id,name,type,poster},i)=>{
    const time = new Date(Date.now() - i*60000).toISOString();
    const offset = (i+1)*510000;
    items[id] = {
        _id:id, name, type, poster, posterShape:'poster', removed:false, temp:false, _ctime:time, _mtime:time,
        state:{lastWatched:time,timeWatched:offset,timeOffset:offset,overallTimeWatched:offset,
               timesWatched:0,flaggedWatched:0,duration:5400000,video_id:id,watched:null,noNotif:false},
        behaviorHints:{defaultVideoId:id,featuredVideoId:null,hasScheduledVideos:false}
    };
});
window.seedHistory = () => localStorage.setItem('library_recent',JSON.stringify({uid:null,items}));
window.testMessages=[];
document.addEventListener('DOMContentLoaded',()=>{
    window.chrome=window.chrome||{};
    window.chrome.webview=Object.assign(new EventTarget(),{postMessage(m){testMessages.push(m)}});
},{once:true});
function inject() {
    for (const text of css) {
        const style=document.createElement('style');
        style.textContent=text;
        (document.head || document.documentElement).appendChild(style);
    }
}
if (order==='before' && document.documentElement) inject();
else document.addEventListener('DOMContentLoaded',inject,{once:true});
for (const [name,text] of js) {
    try { (0,eval)(text); } catch { throw Error('Failed module ' + name); }
}
"""
ACTIVE = """() => {
    const n=document.activeElement, r=n.getBoundingClientRect();
    const x=Math.max(0,r.left),y=Math.max(0,r.top);
    const w=Math.min(innerWidth,r.right)-x,h=Math.min(innerHeight,r.bottom)-y;
    const hit=w>0 && h>0 && n.contains(document.elementFromPoint(x+w/2,y+h/2));
    return {hit, width:Math.round(w),height:Math.round(h),
      hero:!!n.closest('.hero-container'), resume:!!n.closest('.continue-watching-row-ZiNSa .meta-item-container-Tj0Ib')};
}"""


def exercise(browser, local, payload, case, save_failure):
    (width, height), language, motion, order, images = case
    context = browser.new_context(viewport={"width":width,"height":height}, offline=True,
                                  service_workers="block", reduced_motion=motion, locale="pt-BR")
    errors, journey = [], []
    page = context.new_page()
    page.set_default_timeout(8500)
    page.on("pageerror", lambda e: errors.append(e.name + ": " + str(e)[:140]))

    def respond(route):
        key = lookup(urlsplit(route.request.url))
        if (key not in local or
                images == "missing-hero" and key.startswith(("background-", "logo-")) or
                images == "missing-posters" and key.startswith("poster-")):
            route.abort()
            return
        data, mime = local[key]
        route.fulfill(body=data, content_type=mime, headers={"Access-Control-Allow-Origin": "*"})

    try:
        context.route("**/*", respond)
        page.add_init_script(script=payload[order])
        page.goto("https://" + SHELL + "/#/", wait_until="domcontentloaded", timeout=30000)
        # First boot migrates storage. Only populate our fresh, isolated profile
        # after the core has finished creating the empty library.
        page.wait_for_function("() => window.services?.core?.transport && document.querySelector('.board-content-nPWv1')")
        page.evaluate("seedHistory()")
        page.reload(wait_until="domcontentloaded", timeout=30000)
        page.wait_for_function("""() => document.querySelector('.continue-watching-row-ZiNSa .meta-item-container-Tj0Ib')
          && document.querySelector('.hero-overlay-button-watch') && window.services?.core?.transport""")
        if language == "pt-BR":
            page.evaluate("""async () => {
                const t=services.core.transport,{profile}=await t.getState('ctx');
                await t.dispatch({action:'Ctx', args:{action:'UpdateSettings',args:{...profile.settings,interfaceLanguage:'pt-BR'}}});
            }""")
            page.wait_for_function("""() => document.querySelector('.vertical-nav-bar-qGRze')?.innerText.includes('Biblioteca') ||
                document.querySelector('.vertical-nav-bar-qGRze')?.textContent.includes('Biblioteca')""")
        page.wait_for_timeout(650)
        warning = page.locator(".board-warning-container-a4m04 .actions-IOe34 .action-t06kj")
        if warning.count() > 1:
            warning.nth(1).click()
        page.mouse.move(width-1, height-1)
        page.wait_for_timeout(300)
        if page.locator("#kai-offline:visible").count() != 1:
            errors.append("offline control count")
        home = page.locator(".vertical-nav-bar-container-UPAkA a.nav-tab-button-tW6qT").first
        home.focus()
        for key, expect in (("ArrowDown","hero"),("ArrowDown","resume"),("ArrowRight","resume"),("ArrowLeft","resume")):
            page.keyboard.press(key)
            page.wait_for_timeout(260)
            state = page.evaluate(ACTIVE)
            journey.append(state)
            if not state[expect] or not state["hit"]:
                errors.append(key+" failed to reach "+expect)
        if not page.locator('.nav-tab-button-tW6qT.selected').first.is_visible():
            errors.append("selected tab missing")
        # Keep the shell busy during a return trip. The hero must not depend
        # on 32 ms of inactivity elsewhere in the document to mount.
        page.evaluate("location.hash = '#/calendar'")
        page.locator(".hero-container").wait_for(state="detached")
        page.wait_for_function("document.querySelectorAll('.route-container').length >= 2")
        page.evaluate("""() => {
            const status = document.createElement("span");
            status.hidden = true;
            document.body.appendChild(status);
            window.churn = setInterval(() => status.textContent = Date.now(), 16);
            location.hash = "#/";
        }""")
        page.wait_for_function("document.querySelectorAll('.route-container').length === 1")
        page.wait_for_timeout(1250)
        if page.locator(".hero-overlay-button-watch:visible").count() != 1:
            errors.append("hero missing or repeated on return from calendar")
        if page.locator("#kai-offline:visible").count() != 1:
            errors.append("offline control missing or repeated on return from calendar")
        page.evaluate("clearInterval(churn)")
    except Error as e:
        errors.append(str(e)[:240])
    finally:
        if errors and save_failure:
            try:
                page.screenshot(path=save_failure, timeout=5000)
            except Error:
                pass
        context.close()
    return {"errors":errors,"journey":journey}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets",type=Path,default=ROOT/".local")
    parser.add_argument("--ref",default="HEAD")
    parser.add_argument("--out",type=Path,default=ROOT/".local/journeys")
    parser.add_argument("--start",type=int,default=0)
    parser.add_argument("--count",type=int,default=1)
    parser.add_argument("--interval",type=float,default=0)
    args=parser.parse_args()
    if not (0 <= args.start < len(CASES) and 0 < args.count <= len(CASES)-args.start and args.interval>=0):
        parser.error("Select a valid range of the 144 scenarios.")
    args.out.mkdir(parents=True,exist_ok=True)
    local,_=load_cache(args.assets)
    films=json.loads(local["top.json"][0])["metas"][:8]
    info,css,js=snapshot(args.ref)
    payload={order:"(({css,js,films,order})=>{"+INIT+"})("+json.dumps(dict(css=css,js=js,films=films,order=order))+");"
             for order in ("before","after")}
    failed=0
    with sync_playwright() as pw:
        for index in range(args.start,args.start+args.count):
            start=time.monotonic()
            if (args.out/"stop").exists():
                return 2
            browser=pw.chromium.launch(channel="msedge",headless=True,args=["--disable-gpu","--disable-background-networking"])
            try:
                result=exercise(browser,local,payload,CASES[index],args.out/f"failure-{index}.png")
                result.update(when=datetime.now(timezone.utc).isoformat(),revision=info["sha"],browser=browser.version,
                              index=index,case=CASES[index],seconds=round(time.monotonic()-start,2))
                with (args.out/"report.jsonl").open("a",encoding="utf8") as report:
                    print(json.dumps(result,ensure_ascii=False),file=report)
                print(index,CASES[index],result["errors"] or "PASS",flush=True)
                failed+=int(bool(result["errors"]))
            finally:
                browser.close()
            if index+1 < args.start+args.count:
                time.sleep(max(0,args.interval-(time.monotonic()-start)))
    return int(bool(failed))


if __name__=="__main__":
    raise SystemExit(main())
