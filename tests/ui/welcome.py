"""Check guest onboarding, native locale opt-in, focus and error recovery offline."""
from playwright.sync_api import sync_playwright
from run import ROOT, MODS, SHELL, HERE


def check(browser, width, height, mode):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(3500)
    page.route("**/*", lambda route: route.fulfill(body=SHELL, content_type="text/html")
               if route.request.resource_type == "document" else route.abort())
    page.goto("https://kai.invalid/#/")
    page.add_style_tag(path=HERE / "shell.css")
    for path in ["Theme/Main.css", "UI/welcome-wizard.css"]:
        page.add_style_tag(path=ROOT / MODS / path)
    page.evaluate("""() => {
        window.actions=[];
        window.services={core:{transport:{
            getState:async () => ({profile:{settings:{interfaceLanguage:"eng",volume:83}}}),
            dispatch:action => actions.push(action)
        }}};
    }""")
    page.add_script_tag(path=ROOT / MODS / "UI/welcome-wizard.js")
    modal = page.locator("#kai-wizard-overlay")
    modal.wait_for()
    page.wait_for_function("document.activeElement.id === 'kz-defaults'")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "horizontal overflow"
    locale = page.locator("#kz-locale")
    assert locale.get_attribute("aria-checked") == "false"
    if mode == "pt":
        locale.click()
        assert locale.get_attribute("aria-checked") == "true"
    if mode == "unavailable":
        page.evaluate("delete window.services")
        locale.click()
        page.locator("#kz-defaults").click()
        page.get_by_text("O idioma não mudou.", exact=False).wait_for()
        assert locale.evaluate("e=>e===document.activeElement")
        locale.click()
    if mode == "customize":
        for i in range(5):
            page.locator("#kz-next").click()
            step = page.locator(".kai-wizard-step.active")
            assert step.get_attribute("data-step") == str(i + 1)
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            if i == 0:
                page.locator('[data-key="herobanner"]').click()
                page.locator("#kz-back").click()
                assert page.locator("#kz-defaults").inner_text() == "Explorar agora"
                page.locator("#kz-next").click()
            if i == 3:
                assert step.locator("select option").count() > 50
        assert page.evaluate("localStorage.getItem('hero-series-source-index')") == "0"
    else:
        page.locator("#kz-defaults").click()
        modal.wait_for(state="detached")
        assert page.evaluate("localStorage.getItem('stremio-kai-welcomed') === 'true' && location.hash === '#/'")
        expected = [{"action": "Ctx", "args": {"action": "UpdateSettings",
                     "args": {"interfaceLanguage": "pt-BR", "volume": 83}}}] if mode == "pt" else []
        assert page.evaluate("actions") == expected, "unexpected profile changes"
    assert not errors, errors
    page.close()
    print(width, height, mode, "PASS")


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        for w, h in [(390, 660), (1280, 720)]:
            for choice in ("default", "pt", "customize", "unavailable"):
                check(browser, w, h, choice)
        browser.close()
