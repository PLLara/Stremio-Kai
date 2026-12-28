"""Offline popup regression checks. Run python tests/ui/popup.py [--ref SHA]."""
import argparse
from pathlib import Path
import subprocess

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODS = "portable_config/webmods/"


def source(ref, path):
    if ref:
        return subprocess.check_output(["git", "show", f"{ref}:{MODS}{path}"], cwd=ROOT).decode()
    return (ROOT / MODS / path).read_text(encoding="utf8")


def check(page, ref, shell_css):
    page.set_content("""<!doctype html><html lang="pt-BR"><body>
        <a tabindex="0" id="A"><div class="poster-container-qkw48"></div></a>
        <a tabindex="0" id="B"><div class="poster-container-qkw48"></div></a>
        <style>.poster-container-qkw48 {position:fixed;left:40%;top:30%;width:20%;height:40%}</style>
        </body></html>""")
    page.add_style_tag(content=shell_css)
    for name in ["Theme/Main.css", "UI/hover-popup.css"]:
        page.add_style_tag(content=source(ref, name))
    page.add_script_tag(content=source(ref, "UI/hover-popup.js"))
    errors = page.evaluate("""async () => {
      POPUP_CONFIG.showDelay = POPUP_CONFIG.hideDelay = 0;
      const requests = [], pending = [], enrichments = [], errors = [];
      const defer = list => new Promise(resolve => list.push(resolve));
      const service = window.service = new MetadataModules.hoverPopup.MetadataHoverPopupService(
        {extractMediaInfo: (_, el) => ({title: el.id, type: 'movie'})},
        {processAndSaveTitleElement: () => defer(pending)},
        {findExistingTitle: () => defer(requests)}
      );
      service.ENRICHMENT_DEBOUNCE_MS = 0;
      MetadataModules.metadataService = {triggerLazyJikan: () => defer(enrichments)};
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      const wait = async condition => {
        for (let i = 0; i < 90; i++) {
          if (condition()) return;
          await frame();
        }
        throw new Error('Popup did not settle: ' + condition);
      };
      const open = async id => {
        const n = requests.length;
        document.getElementById(id).focus();
        await wait(() => requests.length > n);
      };
      const popup = service.popup;
      const title = () => popup.querySelector('.metadata-popup-title-main')?.textContent.trim();
      const data = title => ({title, plot:'A'.repeat(1200), metaSource:'cinemeta'});
      const expect = (ok, reason) => {if (!ok) errors.push(reason)};
      const settle = async () => {await frame(); await frame(); await frame()};
      await open('A');
      await open('B');
      requests[1](data('B'));
      await wait(() => popup.classList.contains('ready'));
      window.inBounds = () => {
        const r = popup.getBoundingClientRect();
        return r.width > 0 && r.height > 0 && r.left >= 0 && r.top >= 0 &&
          r.right <= innerWidth && r.bottom <= innerHeight;
      };
      expect(inBounds(), 'bounds ' + JSON.stringify(popup.getBoundingClientRect().toJSON()));
      const poster = service.activeContainer.getBoundingClientRect();
      const r = popup.getBoundingClientRect();
      expect(r.right <= poster.left || r.left >= poster.right ||
             r.bottom <= poster.top || r.top >= poster.bottom, 'poster covered');
      const content = popup.querySelector('.metadata-hover-popup-content');
      const plot = popup.querySelector('.metadata-popup-plot-text');
      expect(plot.scrollWidth <= plot.clientWidth && content.scrollHeight > content.clientHeight,
        'long text must wrap and scroll vertically');
      if (matchMedia('(prefers-reduced-motion: reduce)').matches)
        expect(getComputedStyle(popup).transitionDuration === '0s', 'unexpected motion');
      requests[0](data('Stale A'));
      await settle();
      expect(title() === 'B', 'slow lookup overwrote B');
      await open('A');
      requests[2](null);
      await wait(() => pending.length === 1);
      await open('B');
      requests[3](data('B again'));
      await wait(() => title() === 'B again' && popup.classList.contains('ready'));
      enrichments[0](data('Stale B'));
      await settle();
      expect(title() === 'B again', 'enrichment from previous visit restored');
      pending[0](data('Stale priority A'));
      await settle();
      expect(title() === 'B again', 'late priority result restored');
      const longTitle = 'B'.repeat(100);
      enrichments.at(-1)(data(longTitle));
      await wait(() => title() === longTitle);
      const header = popup.querySelector('.metadata-popup-title-main');
      expect(header.scrollWidth <= header.clientWidth, 'title clipped');
      window.checkDisposal = async () => {
        await open('A');
        requests[4](data('Late frame'));
        await Promise.resolve(); // The lookup continued and queued its frame.
        service.destroy();
        await settle();
        return title() !== 'Late frame';
      };
      return errors;
    }""")
    page.set_viewport_size({"width": 320, "height": 250})
    if not page.evaluate("""async () => {
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        service.popup.querySelector('.metadata-hover-popup-content').scrollTop = 90;
        return inBounds() && service.popup.querySelector('.metadata-hover-popup-content').scrollTop > 0;
    }"""):
        errors.append("popup outside resized viewport or unable to scroll")
    if not page.evaluate("checkDisposal()"):
        errors.append("queued frame mutated disposed content")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ref")
    parser.add_argument("--channel", default="msedge")
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    args = parser.parse_args()
    if args.ref:
        args.ref = subprocess.check_output(
            ["git", "rev-parse", "--verify", "--end-of-options", args.ref + "^{commit}"], cwd=ROOT
        ).decode().strip()
    shell_css = args.shell_css.read_text(encoding="utf8")
    failed = False
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=None if args.channel == "bundled" else args.channel)
        for w, h, motion in [(800, 600, 'reduce'), (360, 400, 'no-preference'), (1280, 720, 'reduce')]:
            page = browser.new_page(viewport={"width": w, "height": h}, reduced_motion=motion, offline=True)
            page.route("**/*", lambda route: route.abort())
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            errors.extend(check(page, args.ref, shell_css))
            print(w, h, motion, errors or "PASS")
            failed |= bool(errors)
            page.close()
        browser.close()
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
