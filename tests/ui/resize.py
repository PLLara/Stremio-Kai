"""Check live resizes, tab hit targets and title changes at responsive boundaries."""
import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright
from run import HERE, SCRIPTS, SHELL, assets


PROBE = """async () => {
  const frames = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const issues = [];
  const box = node => node.getBoundingClientRect();
  const fits = n => {
    const {left,top,width,height,right,bottom}=box(n);
    return width>=24 && height>=24 && left>=-1 && right<=innerWidth+1 &&
        top>=-1 && bottom<=innerHeight+1 && n.contains(document.elementFromPoint(left+width/2,top+height/2));
  };
  for (const status of ['idle','87']) {
    downloadEvent(status);
    await frames();
    const tabs = [...document.querySelectorAll('.nav-tab-button-tW6qT')];
    const actions = [...document.querySelectorAll('.search-bar-container-asfq1,.buttons-container-Oc5z1 > *')];
    for (const n of [...tabs, ...actions]) {
      if (!fits(n)) issues.push(status+': '+(n.title || n.id || n.className));
    }
    if (tabs.length !== 6 || !document.querySelector('#kai-offline')) issues.push('missing controls');
  }
  const track = document.querySelector('.continue-watching-row-ZiNSa');
  const controls = document.querySelector('.hero-controls');
  const start = [box(controls).top,box(track).top];
  nextTitle();
  await frames();
  if (Math.abs(box(controls).top-start[0])>2 || Math.abs(box(track).top-start[1])>2)
    issues.push('title shift '+Math.round(box(track).top-start[1]));
  for (const selector of ['.hero-overlay-button-watch','#heroCatalogToggle','.hero-control-btn']) {
    if (!fits(document.querySelector(selector))) issues.push('covered '+selector);
  }
  previousTitle();
  return issues;
}"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    parser.add_argument("--ref", default="worktree")
    args = parser.parse_args()
    revision, files = assets(args.ref)
    boundaries = (540, 740, 920, 940, 1120)
    widths = sorted({320, 360, 390, 480, 600, 768, 800, 1024, 1280, 1366, 1536, 1920, 2560, 3840}
                    | {w + delta for w in boundaries for delta in (-1, 0, 1)})
    failures = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu", "--disable-background-networking"])
        page = browser.new_page(offline=True, reduced_motion="reduce")
        page.route("**/*", lambda route: route.fulfill(body=SHELL, content_type="text/html")
                   if route.request.resource_type == "document" else route.abort())
        page.on("pageerror", lambda error: failures.append(str(error)))
        page.goto("https://kai.invalid/#/")
        page.add_style_tag(path=args.shell_css)
        for name, text in files.items():
            if name.endswith(".css"):
                page.add_style_tag(content=text)
        page.add_script_tag(path=HERE / "fixture.js")
        for script in SCRIPTS:
            page.add_script_tag(content=files[script])
        page.evaluate("mountHero()")
        for w in widths:
            h = 720 if w < 540 else max(600, min(2160, int(w*9/16)))
            page.set_viewport_size({"width": w, "height": h})
            issues = page.evaluate(PROBE)
            if issues:
                failures.append((w, h, issues))
        browser.close()
    print(revision, len(widths), 'sizes', failures or 'PASS')
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
