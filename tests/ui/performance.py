"""Offline Kai web catalog comparison. See performance.md for protocol and limits."""
import argparse
from collections import Counter
import ctypes
from datetime import datetime, timezone
from hashlib import sha256
from importlib.metadata import version
import io
import json
import os
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import tarfile
from time import perf_counter, process_time, time_ns
from urllib.parse import urlsplit

from playwright.sync_api import Error, sync_playwright

ROOT = Path(__file__).resolve().parents[2]
REVISIONS = dict(A="d40b466202fb982c8f7a71e4be6776e9211c02d3",
                 B="2a59f2cb454b1d55f10592873197e5b1d0c95997")
SHELL = "stremio.zarg.me"
FILES = {
    "/": ("kai.html", "text/html"),
    "main.js": ("qa/kai.js", "application/javascript"),
    "worker.js": ("worker.js", "application/javascript"),
    "main.css": ("kai.css", "text/css"),
    "PlusJakartaSans.ttf": ("PlusJakartaSans.ttf", "font/ttf"),
    "stremio_core_web_bg.wasm": ("core.wasm", "application/wasm"),
    "dexie.min.js": ("dexie.js", "application/javascript"),
    "top.json": ("movies.json", "application/json"),
}
PAIRS = ["AB", "BA", "AB", "BA", "AB", "BA", "AB"]
WINDOW_MS = 5000
CLAIM = "30x lower median navigation-to-first-usable-native-movie time with identical local responses"


def snapshot(ref):
    sha = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                   ref + "^{commit}"], cwd=ROOT, text=True).strip()
    raw = subprocess.check_output(["git", "archive", "--format=tar",
                                   sha + ":portable_config/webmods"], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        files = [(item.name, archive.extractfile(item).read().decode("utf-8-sig"))
                 for item in sorted(archive, key=lambda f: f.name.lower())
                 if item.isfile() and item.name.endswith((".css", ".js"))]
    css = [text for name, text in files if name.endswith(".css")]
    js = [(name, text) for name, text in files if name.endswith(".js")]
    return {"sha": sha, "css": len(css), "js": len(js)}, css, js


def load_cache(folder):
    local = {key: ((folder / name).read_bytes(), mime)
             for key, (name, mime) in FILES.items()}
    for path in sorted((folder / "art").iterdir()):
        if re.fullmatch("(poster|background|logo)-tt[0-9]+", path.name):
            local[path.name] = (path.read_bytes(), "image/png" if path.name.startswith("logo") else "image/jpeg")
    films = [x for x in json.loads(local["top.json"][0])["metas"] if x["type"] == "movie"]
    assert len(films) == 50 and "poster-" + films[0]["id"] in local
    return local, {film["id"]: film["name"] for film in films}


def lookup(url):
    key = url.path.split("/")[-1] or "/"
    if url.hostname == SHELL and key in FILES and key not in {"dexie.min.js", "top.json"}:
        return key
    if url.hostname == "unpkg.com" and key == "dexie.min.js":
        return key
    if url.hostname == "v3-cinemeta.strem.io" and url.path == "/catalog/movie/top.json":
        return "top.json"
    parts = url.path.split("/")
    if url.hostname == "images.metahub.space" and len(parts) > 3:
        return parts[1] + "-" + parts[3]


# Renderer timestamps are relative to navigation, never the Python stopwatch.
# Wait for an actual decoded in-viewport image, matching native link and hit target.
PROBE = r"""
const timing = window.__kaiTiming = {jsErrors:0, css:0, js:0, later:0};
localStorage.setItem("stremio-kai-welcomed", "true");
document.addEventListener("DOMContentLoaded", () => {
  window.chrome = window.chrome || {};
  window.chrome.webview = Object.assign(new EventTarget(), {postMessage(){}});
}, {once:true});
function inject() {
  for (const text of SHEETS) {
    const style = document.createElement("style");
    style.textContent = text;
    (document.head || document.documentElement).appendChild(style);
    timing.css++;
  }
}
if (document.documentElement) inject();
else document.addEventListener("DOMContentLoaded", inject, {once:true});
for (const [name, text] of SCRIPTS) {
  try { (0,eval)(text); timing.js++; } catch { timing.jsErrors++; }
}
const q = s => document.querySelector(s);
function available(el, target = el) {
  if (!el || el.disabled || !el.checkVisibility({opacityProperty:true, visibilityProperty:true})) return false;
  const r = el.getBoundingClientRect();
  return r.width > 10 && r.height > 10 && r.x >= 0 && r.y >= 0 &&
    r.right <= innerWidth && r.bottom <= innerHeight &&
    target.contains(document.elementFromPoint(r.x+r.width/2, r.y+r.height/2));
}
let decoding;
function frame() {
  const now = performance.now();
  if (now > LIMIT) return;
  const prompt = [...document.querySelectorAll('.action-t06kj')].find(x => x.textContent.trim() === "Later");
  if (prompt && !timing.later && available(prompt)) {
    timing.later = now;
    prompt.click();
  }
  const poster = q('.board-content-nPWv1 a.meta-item-container-Tj0Ib[href^="#/detail/movie/"]');
  const img = poster?.querySelector("img.poster-image-NiV7O");
  if (poster && !timing.row) timing.row = now;
  if (img?.complete && img.naturalWidth && img !== decoding) {
    decoding = img;
    timing.decoded = 0;
    img.decode().then(() => {
      if (img === decoding) timing.decoded = performance.now();
    }).catch(() => { decoding = null; });
  }
  if (timing.decoded && img && !timing.movie && available(img, poster) &&
      poster.id === FIRST && poster.title === FIRST_NAME &&
      img.src.includes("/"+FIRST+"/") && poster.hash.includes("/"+FIRST)) {
    timing.movie = performance.now();
  }
  const cta = q('.hero-overlay-button-watch');
  if (!timing.hero && cta?.textContent.trim() && available(cta)) timing.hero = performance.now();
  if (now < LIMIT && !(timing.movie && timing.hero)) requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
"""

END = """() => {
  const nav = performance.getEntriesByType('navigation')[0];
  const posters = [...document.querySelectorAll('.board-content-nPWv1 a.meta-item-container-Tj0Ib[href^="#/detail/movie/"]')];
  const visible = posters.filter(el => {
    const r = el.getBoundingClientRect();
    return r.width && r.height && r.x < innerWidth && r.right > 0 && r.y < innerHeight && r.bottom > 0;
  });
  const resources = performance.getEntriesByType('resource');
  const firstEnd = path => resources.find(x=>new URL(x.name).pathname.endsWith(path))?.responseEnd;
  const rect = visible[0]?.querySelector('img')?.getBoundingClientRect();
  const hit = rect && document.elementFromPoint(rect.x+rect.width/2, rect.y+rect.height/2);
  return {...__kaiTiming, origin:performance.timeOrigin, dcl:nav.domContentLoadedEventEnd, end:performance.now(),
    rect:rect?.toJSON(), hit:hit?.className, hitLink:hit?.closest('a')?.id,
    rows:document.querySelectorAll('.board-row-CoJrZ').length, posters:posters.length,
    visible:visible.length, loaded:visible.filter(a => a.querySelector('img')?.naturalWidth).length,
    first:visible[0]?.id, home:location.hash==='#/', heroCount:document.querySelectorAll('.hero-container').length,
    module:!!window.HeroPlugin?.UI, resources:resources.length,
    mainJsEnd:firstEnd('/main.js'),
    firstPosterEnd:resources.find(x=>x.name.includes('/'+visible[0]?.id+'/'))?.responseEnd};
}"""


def init_script(css, js, films):
    first = next(iter(films))
    values = dict(SHEETS=css, SCRIPTS=js, FIRST=first, FIRST_NAME=films[first], LIMIT=WINDOW_MS)
    return "(() => {\n" + "".join(f"const {key}={json.dumps(value)};\n"
                                    for key, value in values.items()) + PROBE + "})();"


def machine_ticks():
    if os.name != "nt":
        return None
    ticks = [ctypes.c_ulonglong() for _ in range(3)]
    if ctypes.windll.kernel32.GetSystemTimes(*(ctypes.byref(x) for x in ticks)):
        idle, kernel, user = [x.value for x in ticks]
        return idle, kernel + user


def cpu_profile(profile):
    frames = {n["id"]: n["callFrame"] for n in profile["nodes"]}
    totals = Counter()
    for key, delta in zip(profile.get("samples", []), profile.get("timeDeltas", [])):
        frame = frames[key]
        # Keep only script basenames, never entire URLs or profile data.
        source = frame["url"].split("?")[0].split("/")[-1][:42]
        name = frame["functionName"][:50] or "anonymous"
        totals[f"{source}:{frame['lineNumber']+1} {name}"] += delta
    return {k: round(v/1000, 2) for k, v in totals.most_common(12)}


def sample(browser, local, script, films, snapshot_info, diagnostic):
    context = browser.new_context(offline=True, service_workers="block", locale="pt-BR",
                                  viewport={"width": 1440, "height": 900})
    page = context.new_page()
    served, blocked, failed, statuses = Counter(), Counter(), Counter(), Counter()
    dispatched = []
    problems = []

    def respond(route):
        url = urlsplit(route.request.url)
        key = lookup(url)
        if key not in local:
            blocked[url.hostname or "unknown"] += 1
            route.abort("blockedbyclient")
            return
        data, mime = local[key]
        served[key] += 1
        dispatched.append((key, time_ns() / 1_000_000))
        route.fulfill(body=data, content_type=mime, headers={"Access-Control-Allow-Origin": "*"})

    context.route("**/*", respond)
    context.on("requestfailed", lambda req: failed.update([req.failure or "unknown"]))
    context.on("response", lambda resp: statuses.update([str(resp.status)]))
    page.on("pageerror", lambda err: problems.append("uncaught " + err.name))
    page.add_init_script(script=script)
    if diagnostic:
        session = context.new_cdp_session(page)
        session.send("Performance.enable")
        session.send("Profiler.enable")
        session.send("Profiler.start")
    result = {"issues": problems, "served": served, "blocked": blocked, "failures": failed,
              "status": statuses, "utc": datetime.now(timezone.utc).isoformat()}
    ticks, start, cpu = machine_ticks(), perf_counter(), process_time()
    try:
        page.goto("https://" + SHELL + "/#/", wait_until="commit", timeout=15000)
        if diagnostic:
            try:
                page.wait_for_function("limit => window.__kaiTiming?.movie || performance.now() >= limit",
                                       arg=WINDOW_MS, timeout=10000)
            finally:
                metrics = session.send("Performance.getMetrics")["metrics"]
                result["renderer"] = {m["name"]: m["value"] for m in metrics
                                      if m["name"] in {"TaskDuration", "ScriptDuration", "LayoutDuration",
                                                       "RecalcStyleDuration", "LayoutCount", "TaskOtherDuration"}}
                result["profileMs"] = cpu_profile(session.send("Profiler.stop")["profile"])
        page.wait_for_function("limit => performance.now() >= limit", arg=WINDOW_MS,
                               polling=100, timeout=10000)
        state = result["state"] = page.evaluate(END)
        # Approximate dispatch accounting only. The primary metric uses the renderer clock alone.
        result["dispatchMs"] = [(k, round(t - state["origin"], 1)) for k, t in dispatched]
        result["beforeMovie"] = Counter(k for k, t in dispatched
                                        if t - state["origin"] <= state.get("movie", 0))
        result["wallMs"] = round((perf_counter()-start)*1000)
        result["pythonMs"] = round((process_time()-cpu)*1000)
        end = machine_ticks()
        if ticks and end and end[1] > ticks[1]:
            result["systemBusyPct"] = round(100*(1-(end[0]-ticks[0])/(end[1]-ticks[1])), 1)
        result["bytes"] = sum(len(local[k][0])*n for k,n in served.items())
        first = next(iter(films))
        if state.get("first") != first or not state["home"] or not state["loaded"]:
            problems.append("unexpected movie catalog")
        if not state.get("movie") or state["movie"] > WINDOW_MS:
            problems.append("movie deadline")
        if not state.get("hero") or state["hero"] > WINDOW_MS:
            problems.append("hero deadline")
        if any(not served[k] for k in ("/", "main.js", "main.css", "worker.js",
                                       "stremio_core_web_bg.wasm", "top.json", "poster-" + first)):
            problems.append("missing native assets")
        if not state["module"] or any(state[k] != snapshot_info[k] for k in ["js", "css"]):
            problems.append("webmod injection mismatch")
        if any(int(k) >= 400 for k in statuses):
            problems.append("HTTP error")
        if any("ERR_BLOCKED_BY_CLIENT" not in k for k in failed):
            problems.append("unexpected network error")
        # Real native click verifies link wiring after the timed window.
        result.update(served=dict(served), blocked=dict(blocked), failures=dict(failed), status=dict(statuses))
        if state.get("movie") and state.get("hitLink") == first:
            rect = state["rect"]
            page.mouse.click(rect["x"] + rect["width"]/2, rect["y"] + rect["height"]/2)
            page.wait_for_function("id => location.hash.startsWith('#/detail/movie/' + id)", arg=first, timeout=2000)
            result["correctClick"] = True
        else:
            problems.append("poster center not actionable at verification")
    except Error as exc:
        problems.append(type(exc).__name__ + " " + str(exc).split(":")[0][:50])
    finally:
        context.close()
    return result


def summary(runs):
    output = {}
    for side in "AB":
        rows = [r for r in runs if r["side"] == side]
        stats = {"n": len(rows), "errors": sum(bool(r["issues"]) for r in rows),
                 "verified": sum(bool(r.get("correctClick")) for r in rows)}
        for key in ["movie", "hero", "row", "decoded", "dcl",
                    "mainJsEnd", "firstPosterEnd", "systemBusyPct", "pythonMs"]:
            values = [r.get("state", {}).get(key, r.get(key)) for r in rows]
            values = [v for v in values if v is not None]
            if values:
                stats[key] = {"median": round(median(values), 1), "min": round(min(values), 1),
                              "max": round(max(values), 1), "n": len(values)}
        output[side] = stats
    return output


def parity(runs):
    def signature(row):
        state = row.get("state", {})
        return {key: state.get(key) for key in ("rows", "posters", "visible", "loaded", "first", "heroCount")}

    return {"content": all(signature(row) == signature(runs[0]) for row in runs),
            "assets": all(row["served"] == runs[0]["served"] for row in runs),
            "beforeMovie": all(row.get("beforeMovie") == runs[0].get("beforeMovie") for row in runs),
            "responses": all(sum(row["served"].values()) == row["status"].get("200", 0) for row in runs),
            "verified": all(row.get("correctClick") and not row["issues"] for row in runs)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, default=ROOT / ".local")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--diagnostics", action="store_true")
    parser.add_argument("--after", default=REVISIONS["B"], help="Candidate local commit or branch")
    args = parser.parse_args()
    if args.out is None:
        args.out = ROOT / ".local/performance" / ("diagnostics.json" if args.diagnostics else "results.json")
    local, films = load_cache(args.assets)
    report = {"claim": CLAIM, "os": platform.platform(), "logicalCpus": os.cpu_count(),
              "python": platform.python_version(), "playwright": version("playwright"),
              "harnessSHA256": sha256(Path(__file__).read_bytes()).hexdigest(),
              "pairs": PAIRS, "deadline": WINDOW_MS, "snapshots": {},
              "cache": {k: sha256(v[0]).hexdigest() for k,v in local.items()},
              "diagnosis": [], "warmup": [], "runs": []}
    scripts = {}
    for side, sha in {**REVISIONS, "B": args.after}.items():
        report["snapshots"][side], css, js = snapshot(sha)
        scripts[side] = init_script(css, js, films)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    phases = [("diagnosis", "AB")] if args.diagnostics else [("warmup", "AB"), ("runs", "".join(PAIRS))]
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="msedge", headless=True,
                                    args=["--disable-background-networking", "--disable-gpu"])
        report["browser"] = browser.version
        for phase, order in phases:
            for side in order:
                data = sample(browser, local, scripts[side], films, report["snapshots"][side],
                              phase == "diagnosis")
                data["side"] = side
                report[phase].append(data)
                print(phase, side, data.get("state",{}).get("movie"), data["issues"], flush=True)
                report["summary"] = summary(report[phase])
                report["parity"] = parity(report[phase])
                args.out.write_text(json.dumps(report, indent=2), encoding="utf8")
        browser.close()
    return int(any(r["issues"] for name, _ in phases for r in report[name]) or
               not all(report["parity"].values()))


if __name__ == "__main__":
    raise SystemExit(main())
