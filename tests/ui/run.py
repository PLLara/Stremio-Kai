"""Isolated Kai WebView contract checks. See README.md before comparing results."""
import argparse
import base64
import hashlib
import json
import subprocess
from pathlib import Path

from playwright.sync_api import Error, sync_playwright

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODS = "portable_config/webmods"
SCRIPTS = (
    "UI/Hero Banner/modules/state.js",
    "UI/Hero Banner/modules/ui.js",
    "Utilities/navigation.js",
    "UI/player-clock-eta.js",
    "UI/predownload.js",
)
SIZES = ["1280x720", "1440x900", "2000x1200", "800x600"]
SHELL = """<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"></head>
<body><div id="app"><div class="router-_65XU routes-container">
<div class="route-container"><div class="route-content"></div></div></div></div></body></html>"""


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode("utf8")


def assets(ref):
    if ref == "worktree":
        source = ROOT / MODS
        files = [p.relative_to(source).as_posix() for p in source.rglob("*.css")]

        def read(name):
            return (source / name).read_text(encoding="utf8")

    else:
        ref = git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").strip()
        files = git("ls-tree", "-r", "--name-only", ref + ":" + MODS).splitlines()

        def read(name):
            return git("show", ref + ":" + MODS + "/" + name)

    css = sorted(f for f in files if f.endswith(".css"))
    return ref, {f: read(f) for f in [*css, *SCRIPTS]}


def exercise(page, scripts, shell_css, folder, size, result):
    width, height = map(int, size.split("x"))
    page.set_viewport_size({"width": width, "height": height})
    page.set_default_timeout(5000)
    page.mouse.move(width-1, height-1)
    errors = result["errors"]
    page.on("pageerror", lambda ex: errors.append(str(ex)))
    # A synthetic HTTPS origin provides localStorage. Nothing goes to the network.
    def intercept(route):
        if route.request.url == "https://kai.invalid/" and route.request.resource_type == "document":
            route.fulfill(status=200, content_type="text/html", body=SHELL)
        elif route.request.resource_type == "image" and "github.com/user-attachments" in route.request.url:
            # Match the synthetic logo used for the native image element.
            route.fulfill(content_type="image/svg+xml", body=(
                '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40">'
                '<path fill="white" d="M4 4L36 20L4 36Z"/></svg>'
            ))
        else:
            route.abort("blockedbyclient")

    page.context.route("**/*", intercept)
    page.clock.set_fixed_time("2026-01-01T23:15:00Z")
    page.goto("https://kai.invalid/#/")
    page.add_style_tag(content=shell_css)
    for path, source in scripts.items():
        if path.endswith(".css"):
            # An offline @import failure must not discard the rest of a stylesheet.
            page.evaluate("""text => {
                const style = document.createElement("style");
                style.textContent = text;
                document.head.append(style);
            }""", source)
    page.add_script_tag(content=(HERE / "fixture.js").read_text(encoding="utf8"))
    for name in SCRIPTS:
        page.add_script_tag(content=scripts[name])
    page.evaluate("mountHero()")

    def capture(label):
        return page.screenshot(path=folder / f"{size}-{label}.png", animations="disabled", timeout=15000)

    def inspect(label):
        image = capture(label)
        view = page.evaluate(
            (HERE / "probes.js").read_text(encoding="utf8"),
            {"image": base64.b64encode(image).decode(), "sparse": label == "sparse"},
        )
        result["views"][label] = view
        errors.extend(label + ": " + error for error in view["errors"])

    page.wait_for_function("document.querySelector('#heroImage')?.naturalWidth > 0")
    inspect("sparse")
    tabs = page.locator(".vertical-nav-bar-container-UPAkA .nav-tab-button-tW6qT")
    tabs.first.focus()
    for key, index in [("ArrowRight", 1), ("ArrowLeft", 0)]:
        page.keyboard.press(key)
        if not tabs.nth(index).evaluate("el => el === document.activeElement"):
            errors.append("navigation failed " + key)
    page.keyboard.press("ArrowDown")
    if not page.evaluate("document.activeElement.closest('.hero-container') !== null"):
        errors.append("down from navigation missed the hero")
    page.locator(".hero-control-btn").last.focus()
    page.keyboard.press("Enter")
    page.wait_for_function("document.querySelector('#heroLogo')?.textContent.includes('A última')")
    page.locator(".hero-control-btn").first.focus()
    page.keyboard.press("Enter")
    page.wait_for_function("document.querySelector('#heroLogo')?.textContent.includes('Fronteira')")
    page.wait_for_function("""() => getComputedStyle(
        document.querySelector('.hero-overlay-button-watch')).opacity === "1" """)
    # Don't charge a still-running transition from the first two actions to
    # the next one after the media preference changes.
    page.wait_for_function("""() => document.querySelector('.hero-container')
       .getAnimations({subtree:true}).every(a => a.playState !== 'running' ||
         a.effect.getTiming().iterations === Infinity)""")
    # Use real controls. Trigger the same movement with reduction enabled.
    page.emulate_media(reduced_motion="reduce")
    page.locator(".hero-control-btn").last.focus()
    page.keyboard.press("Enter")
    reduced = page.evaluate("""() => document.querySelector('.hero-container')
       .getAnimations({subtree:true}).filter(a => a.effect.getTiming().duration > 100)
       .map(a => a.transitionProperty || a.animationName || 'web-animation')""")
    if reduced:
        errors.append("reduced motion still active: " + ", ".join(sorted(set(reduced))))
    page.wait_for_function("document.querySelector('#heroLogo')?.textContent.includes('A última')")
    page.wait_for_function("""() => getComputedStyle(
        document.querySelector('.hero-overlay-button-watch')).opacity === "1" """)
    inspect("long")
    page.locator(".hero-overlay-button-watch").focus()
    page.keyboard.press("Enter")
    if page.evaluate("location.hash") != "#/detail/movie/tt202":
        errors.append("watch opened wrong title")
    page.evaluate("location.hash='#/'")
    page.wait_for_function("location.hash==='#/'")
    posters = page.locator(".continue-watching-row-ZiNSa .meta-item-container-Tj0Ib")
    posters.first.focus()
    for key, index in [("ArrowRight", 1), ("ArrowLeft", 0)]:
        page.keyboard.press(key)
        if not posters.nth(index).evaluate("el => el.contains(document.activeElement)"):
            errors.append("poster focus failed " + key)
    page.keyboard.type("kai")
    field = page.locator(".search-bar-container-asfq1 input")
    try:
        field.wait_for()
        if not field.evaluate("el => el === document.activeElement && el.value === 'kai'"):
            errors.append("search dropped characters during route change")
    except Error:
        errors.append("keyboard search did not open")
    page.evaluate("location.hash='#/player/fixture'")
    download = page.locator("#kai-predownload")
    download.first.wait_for()
    page.locator("#player-clock-eta").wait_for(state="attached")
    capture("player")
    if download.count() != 1:
        errors.append("duplicate download action")
    if not download.first.evaluate("""button => {
        const r = button.getBoundingClientRect();
        return r.left >= 0 && r.right <= innerWidth && r.width >= 32 && r.height >= 32 &&
            button.contains(document.elementFromPoint(r.x+r.width/2, r.y+r.height/2));
    }"""):
        errors.append("download action offscreen, covered or too small")
    download.first.click()
    messages = page.evaluate("messages")
    command = ["mpv-command", ["script-message-to", "predownload", "toggle-download"]]
    expected = {"type": 6, "object": "transport", "method": "handleInboundJSON", "args": command}
    if [m for m in messages if m.get("args") == command] != [expected]:
        errors.append("mpv download bridge must fire exactly once")
    page.evaluate("location.hash='#/library'")
    download.wait_for(state="detached")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", help="Optional baseline commit or branch")
    parser.add_argument("--after", default="worktree", help="Candidate commit or worktree")
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    parser.add_argument("--out", type=Path, default=ROOT / ".local/qa/render")
    parser.add_argument("--size", nargs="+", default=SIZES)
    parser.add_argument("--channel", default="msedge", help="Installed Chromium channel or 'bundled'")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    shell = args.shell_css.read_bytes()
    report = {"shellSha256": hashlib.sha256(shell).hexdigest()}
    with sync_playwright() as p:
        browser = p.chromium.launch(
            channel=None if args.channel == "bundled" else args.channel,
            headless=True, args=["--disable-background-networking", "--disable-gpu"],
        )
        report["browser"] = browser.version
        for label, ref in [("before", args.before), ("after", args.after)]:
            if not ref:
                continue
            folder = args.out / label
            folder.mkdir(exist_ok=True)
            revision, scripts = assets(ref)
            digest = hashlib.sha256(json.dumps(scripts, sort_keys=True).encode()).hexdigest()
            report[label] = {"ref": revision, "assetsSha256": digest, "cases": {}}
            for size in args.size:
                context = browser.new_context(service_workers="block", locale="pt-BR",
                                              timezone_id="America/Sao_Paulo", offline=True)
                page = context.new_page()
                case = {"errors": [], "views": {}}
                try:
                    exercise(page, scripts, shell.decode("utf-8"), folder, size, case)
                except Error as ex:
                    case["errors"].append(str(ex))
                    if not page.is_closed():
                        try:
                            page.screenshot(path=folder / f"{size}-failure.png", timeout=10000)
                        except Error as error:
                            case["errors"].append(str(error))
                finally:
                    context.close()
                report[label]["cases"][size] = case
                print(label, size, "; ".join(case["errors"]) or "PASS", flush=True)
        browser.close()
    (args.out / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    return int(any(case["errors"] for case in report["after"]["cases"].values()))


if __name__ == "__main__":
    raise SystemExit(main())
