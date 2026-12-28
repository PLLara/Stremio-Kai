"""Offline Edge controller checks. Run python -B tests/ui/gamepad.py [--ref HEAD]."""
import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from run import HERE, SCRIPTS, SHELL, assets


MOCK = """() => {
  const pad = {
    id: 'Fixture', index: 0, mapping: 'standard', axes: [0,0,0,0],
    buttons: Array.from({length:17}, () => ({pressed:false, value:0}))
  };
  let focused = true;
  document.hasFocus = () => focused;
  window.controller = {
    polls: 0, clicks: [], keys: [],
    connect(connected) {
      pad.connected = connected;
      const event = new Event(connected ? 'gamepadconnected' : 'gamepaddisconnected');
      window.dispatchEvent(Object.assign(event, {gamepad:pad}));
    },
    focus(value) {
      focused = value;
      window.dispatchEvent(new FocusEvent(value ? 'focus' : 'blur'));
    },
    press(button) {
      pad.buttons.forEach((b,i) => { b.pressed = i === button; b.value = +b.pressed; });
    }
  };
  Object.defineProperty(navigator, 'getGamepads', {value() {
    controller.polls++;
    return [pad.connected ? pad : null];
  }});
  window.addEventListener('keydown', e => controller.keys.push(e.key), true);
  // Observe exactly which node received A without leaving the fixture.
  window.addEventListener('click', e => {
    controller.clicks.push(e.target.dataset.test || e.target.className);
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);
}"""


def check(page, files, shell_css, issues):
    page.route("**/*", lambda route: route.fulfill(body=SHELL, content_type="text/html")
               if route.request.resource_type == "document" else route.abort())
    page.on("pageerror", lambda error: issues.append(str(error)))
    page.clock.install(time="2026-01-01T00:00:00Z")
    page.clock.pause_at("2026-01-01T01:00:00Z")
    page.goto("https://kai.invalid/#/")
    page.add_style_tag(path=shell_css)
    for name, text in files.items():
        if name.endswith(".css"):
            page.add_style_tag(content=text)
    page.add_script_tag(path=HERE / "fixture.js")
    page.evaluate(MOCK)
    for name in SCRIPTS:
        page.add_script_tag(content=files[name])
    page.evaluate("mountHero()")
    page.clock.run_for(500)
    page.evaluate("""() => {
      const [home,discover] = document.querySelectorAll('.nav-tab-button-tW6qT');
      const row = document.querySelector('.continue-watching-row-ZiNSa');
      const [first,second] = row.querySelectorAll('.meta-item-container-Tj0Ib');
      const hero = document.querySelector('.hero-overlay-button-watch');
      const more = row.querySelector('.see-all-container-MoOtW');
      const play = document.createElement('div');
      play.className = 'play-icon-layer-vpQIo';
      play.tabIndex = -1;
      first.querySelector('.poster-container-qkw48').append(play);
      for (const [key,node] of Object.entries({home,discover,hero,first,second,more,play}))
        node.dataset.test = key;
      home.focus();
      controller.connect(true);
    }""")

    def press(button, focus, click=None, key=None, duration=48, state="connected"):
        page.evaluate("b => controller.press(b)", button)
        page.clock.run_for(duration)
        page.evaluate("controller.press(null)")
        page.clock.run_for(224)  # Release beyond both button and D-pad repeat delays.
        actual = page.evaluate("""() => [document.activeElement.dataset.test,
            controller.clicks.splice(0), controller.keys.splice(0)]""")
        expected = [focus, [click] if click else [], [key] if key else []]
        if actual != expected:
            name = {0: "A", 13: "Down", 14: "Left", 15: "Right"}[button]
            issues.append(f"{state} {name} ({duration} ms) expected focus/clicks/keys {expected}, got {actual}")

    def poll_count():
        page.evaluate("controller.polls = 0")
        page.clock.run_for(160)
        return page.evaluate("controller.polls")

    press(15, "discover", key="ArrowRight")
    press(14, "home", key="ArrowLeft")
    press(13, "hero", key="ArrowDown")
    press(0, "hero", "hero")
    press(13, "first", key="ArrowDown")
    press(0, "first", "play")
    press(15, "second", key="ArrowRight")
    press(0, "second", "second")
    press(14, "first", key="ArrowLeft")
    page.locator('[data-test="play"]').focus()
    press(0, "play", "play")
    page.locator('[data-test="more"]').focus()
    press(0, "more", "more")
    press(0, "more", "more", duration=352)
    page.evaluate("controller.focus(false)")
    press(0, "more", state="blurred")
    press(13, "more", state="blurred")
    page.evaluate("controller.focus(true)")
    press(0, "more", "more")
    baseline = poll_count()
    page.evaluate("controller.connect(false)")
    press(0, "more", state="disconnected")
    if poll_count():
        issues.append("polling continued after last disconnect")
    page.evaluate("controller.connect(true)")
    press(0, "more", "more", state="reconnected")

    # Reconnect before the next frame. A cooldown can conceal duplicate polling loops.
    page.evaluate("controller.connect(false); controller.connect(true)")
    polls = poll_count()
    if polls != baseline:
        issues.append(f"rapid reconnect changed poll count per 160 ms from {baseline} to {polls}")
    press(0, "more", "more", state="rapid reconnect")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ref", default="worktree")
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    args = parser.parse_args()
    revision, files = assets(args.ref)
    issues = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True,
                                     args=["--disable-gpu", "--disable-background-networking"])
        page = browser.new_page(offline=True, service_workers="block", reduced_motion="reduce")
        check(page, files, args.shell_css, issues)
        print(revision, "Edge", browser.version, issues or "PASS")
        browser.close()
    return int(bool(issues))


if __name__ == "__main__":
    raise SystemExit(main())
