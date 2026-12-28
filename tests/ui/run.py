"""Isolated Kai WebView contract checks. See README.md before comparing results."""
import argparse
import base64
import hashlib
from itertools import product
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
SIZES = ["1280x720", "1440x900", "2000x1200", "800x600", "390x844"]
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


def check_downloads(page, capture, errors):
    active = page.locator(".routes-container > .route-container:last-child")
    offline = active.locator(".buttons-container-Oc5z1 #kai-offline")
    player = active.locator(".player-container-wIELK #kai-predownload")
    envelope = {"type": 6, "object": "transport", "method": "handleInboundJSON"}
    observe = {**envelope, "args": ["mpv-observe-prop", "user-data/kai-download"]}
    if page.evaluate("messages").count(observe) != 1:
        errors.append("expected one MPV download observer")

    def route(hash_value):
        page.evaluate("changeRoute", hash_value)
        page.evaluate("commitRoute()")

    def check_button(button, label):
        if button.count() != 1 or not button.evaluate("""button => {
            const r = button.getBoundingClientRect();
            return r.left >= 0 && r.right <= innerWidth && r.width >= 32 && r.height >= 32 &&
                button.contains(document.elementFromPoint(r.x+r.width/2, r.y+r.height/2));
        }"""):
            errors.append(label + " missing, covered, offscreen or too small")
            return False
        return True

    def check_action(button, action):
        page.evaluate("messages.length = 0")
        button.click()
        command = ["mpv-command", ["script-message-to", "predownload", action]]
        if page.evaluate("messages") != [{**envelope, "args": command}]:
            errors.append("expected exactly one MPV " + action)

    def check_offline(label):
        if not check_button(offline, label):
            return
        if page.locator("#kai-offline").count() != 1:
            errors.append(label + " duplicate offline button in retained route")
        check_action(offline, "browse-downloads")

    # All five keystrokes occur before the native search input is committed.
    page.keyboard.type("kz")
    page.keyboard.press("Backspace")
    page.keyboard.type("ai")
    if not page.evaluate("location.hash.startsWith('#/search')"):
        errors.append("keyboard search did not open")
    route("#/search")
    field = active.locator(".search-bar-container-asfq1 input")
    if not field.evaluate("el => el === document.activeElement && el.value === 'kai'"):
        errors.append("search did not preserve kz, Backspace, ai before mount")
    check_offline("search header")
    route("#/")
    check_offline("restored home header")

    route("#/player/fixture")
    player.first.wait_for()
    active.locator("#player-clock-eta").wait_for(state="attached")
    capture("player")
    if page.locator("#kai-offline").count():
        errors.append("offline header action retained in player")
    if check_button(player, "download action"):
        check_action(player, "toggle-download")
        for state, caption, action in [
            ("47", "47%", "toggle-download"),
            ("paused", "Retomar", "toggle-download"),
            ("saved", "Salvo", "browse-downloads"),
            ("idle", "Baixar", None),
            ("busy", "Em uso", None),
        ]:
            page.evaluate("([value, serialized]) => downloadEvent(value, serialized)",
                          [state, state in ("47", "saved")])
            if player.text_content().strip() != caption:
                errors.append("incorrect download label for " + state)
            if state == "busy":
                page.evaluate("messages.length = 0")
                player.evaluate("el => el.click()")
                if not player.is_disabled() or page.evaluate("messages.length"):
                    errors.append("another title's download can be interrupted")
            elif player.is_disabled():
                errors.append("disabled download action for " + state)
            elif action:
                check_action(player, action)
    route("#/library")
    check_offline("library header")
    if page.locator("#kai-predownload").count():
        errors.append("download action not detached on exit")
    route("#/")
    check_offline("home after player and library")


def exercise(page, scripts, shell_css, folder, size, result, order):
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
    styles = list(scripts.items())
    if order == "reverse":
        styles.reverse()
    for path, source in styles:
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
    posters = page.locator(".continue-watching-row-ZiNSa .meta-item-container-Tj0Ib")
    page.keyboard.press("ArrowDown")
    if not posters.first.evaluate("el => el.contains(document.activeElement)"):
        errors.append("down from hero missed first Continue Watching poster")
    page.evaluate("document.querySelector('.board-content-nPWv1').scrollTop = 0")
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
    posters.first.focus()
    for key, index in [("ArrowRight", 1), ("ArrowLeft", 0)]:
        page.keyboard.press(key)
        if not posters.nth(index).evaluate("el => el.contains(document.activeElement)"):
            errors.append("poster focus failed " + key)
    check_downloads(page, capture, errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", help="Optional baseline commit or branch")
    parser.add_argument("--after", default="worktree", help="Candidate commit or worktree")
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    parser.add_argument("--out", type=Path, default=ROOT / ".local/qa/render")
    parser.add_argument("--size", nargs="+", default=SIZES)
    parser.add_argument("--css-order", choices=["normal", "reverse", "both"], default="normal")
    parser.add_argument("--channel", default="msedge", help="Installed Chromium channel or 'bundled'")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    shell = args.shell_css.read_bytes()
    orders = ["normal", "reverse"] if args.css_order == "both" else [args.css_order]
    report = {"shellSha256": hashlib.sha256(shell).hexdigest(), "cssOrder": orders}
    with sync_playwright() as p:
        browser = p.chromium.launch(
            channel=None if args.channel == "bundled" else args.channel,
            headless=True, args=["--disable-background-networking", "--disable-gpu"],
        )
        report["browser"] = browser.version
        for label, ref in [("before", args.before), ("after", args.after)]:
            if not ref:
                continue
            revision, scripts = assets(ref)
            digest = hashlib.sha256(json.dumps(scripts, sort_keys=True).encode()).hexdigest()
            report[label] = {"ref": revision, "assetsSha256": digest, "cases": {}}
            for order, size in product(orders, args.size):
                case_name = size if len(orders) == 1 else f"{order}/{size}"
                folder = args.out / label
                if len(orders) > 1:
                    folder /= order
                folder.mkdir(parents=True, exist_ok=True)
                context = browser.new_context(service_workers="block", locale="pt-BR",
                                              timezone_id="America/Sao_Paulo", offline=True)
                page = context.new_page()
                case = {"errors": [], "views": {}}
                try:
                    exercise(page, scripts, shell.decode("utf-8"), folder, size, case, order)
                except Error as ex:
                    case["errors"].append(str(ex))
                    if not page.is_closed():
                        try:
                            page.screenshot(path=folder / f"{size}-failure.png", timeout=10000)
                        except Error as error:
                            case["errors"].append(str(error))
                finally:
                    context.close()
                report[label]["cases"][case_name] = case
                print(label, case_name, "; ".join(case["errors"]) or "PASS", flush=True)
        browser.close()
    (args.out / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    return int(any(case["errors"] for case in report["after"]["cases"].values()))


if __name__ == "__main__":
    raise SystemExit(main())
