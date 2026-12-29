"""Run with python -B tests/ui/catalog.py [--shell-css PATH] [--ref LOCAL_COMMIT].

Offline Edge checks for live Kai hero modules. Only the shell and responses from
catalogService are fixtures. No application profile, account or network needed.
"""
import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from run import HERE, MODS, ROOT, SHELL, assets, git


SIZES = [(390, 844), (800, 600), (1280, 720), (1440, 900), (2000, 1200)]
HERO = "UI/Hero Banner/modules/"
WATCH = ".hero-overlay-button-watch"


def next_button(page):
    return page.locator(".hero-control-btn").last


def scenario(page, scripts, shell, case):
    page.set_default_timeout(5000)
    page.mouse.move(0, 0)

    def intercept(route):
        if route.request.url == "https://kai.invalid/" and route.request.resource_type == "document":
            route.fulfill(content_type="text/html", body=SHELL)
        else:
            route.abort("blockedbyclient")

    page.route("**/*", intercept)
    if case in ("hover", "calendar"):
        page.clock.install()
    page.goto("https://kai.invalid/#/")
    page.add_style_tag(content=shell)
    for name, source in scripts.items():
        if name.endswith(".css"):
            page.evaluate("""css => {
                const style = document.createElement("style");
                style.textContent = css;
                document.head.append(style);
            }""", source)
    page.add_script_tag(content=(HERE / "fixture.js").read_text(encoding="utf8"))
    if case.startswith("anime"):
        page.evaluate("localStorage.setItem('heroCatalogPreference', 'anime')")
    for module in ("config", "state", "cache", "ui", "main"):
        page.add_script_tag(content=scripts[HERO + module + ".js"])
    page.evaluate("""scenario => {
        const {State, Cache, Main} = HeroPlugin;
        window.calls = [];
        const request = kind => {
            calls.push(kind);
            return new Promise(resolve => { window.finishCatalog = resolve; });
        };
        HeroPlugin.catalogService = {
            getMoviesAndSeries: () => request("movies"),
            getAnimeCatalog: () => request("anime")
        };
        if (scenario.startsWith("anime")) {
            Cache.saveMovieCache([{...fixtureTitles[0], title: "Filme salvo", type: "movie"}]);
            Cache.clearAll(); // Exercise persistent storage, not just the memory map.
        }
        if (scenario === "geometry") {
            const full = {...fixtureTitles[1], numericRating: 8.5, seasons: 3};
            const logo = document.querySelector(".poster-image-NiV7O").src;
            Cache.saveMovieCache([
                fixtureTitles[0], full, {...full, title: "UMA HISTÓRIA"},
                {...full, logo}, {title: "Sem metadados", type: "movie"}
            ]);
        }
        Main.init();
    }""", case)
    page.locator(WATCH).wait_for()
    if case == "geometry":
        assert page.evaluate("calls") == []
        geometry(page)
        page.set_viewport_size({"width": 390, "height": 844})
        rail = page.locator(".continue-watching-row-ZiNSa .meta-items-container-qcuUA")
        buttons = page.locator(".kai-rail-controls button")
        for direction, x in ((1, "e.scrollWidth"), (0, "0")):
            buttons.nth(direction).focus()
            rail.evaluate(f"e => e.scrollLeft = {x}")
            page.wait_for_function("i => document.activeElement === document.querySelectorAll("
                                   "'.kai-rail-controls button')[i]", arg=1-direction)
            assert buttons.nth(direction).is_disabled()
        positions = page.evaluate("""() => {
            const movie = {...fixtureTitles[0], network:{name:"Canal ".repeat(30)},
                genres:Array.from({length:25}, (_, i) => "Gênero " + i)};
            HeroPlugin.UI.updateHeroContent(movie, false);
            const rows = [document.querySelector('#heroMetaRow'),
                document.querySelector('.hero-tags-track')];
            for (const row of rows) row.scrollLeft = row.scrollWidth;
            const before = rows.map(row => row.scrollLeft);
            HeroPlugin.UI.updateHeroContent({...movie, title:"Outro filme"}, false);
            return [before, rows.map(row => row.scrollLeft)];
        }""")
        assert min(positions[0]) > 0 and positions[1] == [0, 0], positions
        for background in ("https://kai.invalid/broken", None):
            page.evaluate("""url => HeroPlugin.UI.updateHeroContent(
                {...fixtureTitles[0], background:url}, false)""", background)
            page.wait_for_function("heroImage.hidden && heroImage.complete")
            assert page.evaluate("""getComputedStyle(document.querySelector('.hero-container'),
                '::after').backgroundImage.includes('data:image/svg+xml')""")
            page.evaluate("HeroPlugin.UI.updateHeroContent(fixtureTitles[1], false)")
            page.wait_for_function("!heroImage.hidden && heroImage.naturalWidth > 0")
        return

    assert page.evaluate("calls") == ["anime" if case.startswith("anime") else "movies"]
    assert page.locator(".hero-banner-loader").is_visible()
    if case == "calendar":
        page.evaluate("finishCatalog(fixtureTitles)")
        page.wait_for_function("HeroPlugin.State.initializationComplete")
        board = page.locator(".board-content-nPWv1")
        initial = board.evaluate("el => el.childNodes.length")
        page.evaluate("location.hash = '#/calendar'")
        page.locator(WATCH).wait_for(state="detached")
        # A busy shell can keep changing the DOM while cards are loading.
        # Simulate one change per frame for longer than the route probe.
        page.evaluate("""() => {
            const progress = document.createElement('span');
            progress.hidden = true;
            document.body.append(progress);
            window.loading = setInterval(() => progress.textContent = Date.now(), 16);
            location.hash = '#/';
        }""")
        page.clock.run_for(1300)
        assert page.locator(WATCH).is_visible(), "hero starved by continuing board updates"
        page.evaluate("clearInterval(loading)")
        assert page.locator(WATCH).count() == 1 and page.evaluate("calls") == ["movies"]
        assert board.evaluate("el => el.childNodes.length") == initial, "nodes left by remount"
        return
    if case == "revisit":
        page.evaluate("location.hash = '#/search'")
        page.locator(WATCH).wait_for(state="detached")
        page.evaluate("location.hash = '#/'")
        page.locator(WATCH).wait_for()
        assert page.locator(".hero-banner-loader").is_visible()
        assert page.locator("#heroCatalogToggle").is_disabled()
        assert page.evaluate("calls") == ["movies"]
    elif case == "manual":
        next_button(page).click()
        page.mouse.move(0, 0)
        page.evaluate("document.activeElement.blur()")
        assert page.locator("#heroLogo").inner_text() == "A Origem"
    elif case == "focus":
        page.locator(WATCH).focus()
    elif case in ("hover", "anime-hover"):
        page.locator(WATCH).hover()
    elif case == "pause":
        page.locator(".hero-rotation-toggle").click()
        page.mouse.move(0, 0)
        page.evaluate("document.activeElement.blur()")
        assert not page.evaluate("HeroPlugin.State.isAutoRotating")

    before = page.locator(WATCH).get_attribute("aria-label")
    page.evaluate("finishCatalog([])" if case == "anime-failure" else "finishCatalog(fixtureTitles)")
    page.wait_for_function("HeroPlugin.State.initializationComplete && !HeroPlugin.State.isInitializing")
    assert page.locator("#heroCatalogToggle").is_enabled()
    if case == "anime-failure":
        assert page.evaluate("HeroPlugin.State.currentCatalog") == "movies"
        assert page.locator("#heroLogo").inner_text() == "Filme salvo"
        assert "Animes indisponíveis" in page.locator(".hero-banner-loader").inner_text()
        assert page.evaluate("calls") == ["anime"]
        toggle = page.locator("#heroCatalogToggle")
        toggle.focus()
        for outcome in ("[]", "fixtureTitles"):
            page.keyboard.press("Enter")
            assert toggle.is_disabled() and toggle.evaluate("e => e === document.activeElement")
            page.keyboard.press("Enter")
            page.evaluate(f"finishCatalog({outcome})")
            page.wait_for_function("!HeroPlugin.State.isSwitching")
            assert toggle.is_enabled() and toggle.evaluate("e => e === document.activeElement")
        page.wait_for_function("HeroPlugin.State.currentCatalog === 'anime'")
        toggle.click()
        page.wait_for_function("HeroPlugin.State.currentCatalog === 'movies'")
        assert page.locator("#heroLogo").inner_text() == "Filme salvo"
        assert page.evaluate("calls") == ["anime"] * 3, "repeated request or lost movie cache"
        return

    assert page.locator(".hero-banner-loader").is_hidden()
    if case not in ("idle", "reduced", "revisit"):
        assert page.locator(WATCH).get_attribute("aria-label") == before, "response changed selection"
        if case == "focus":
            page.keyboard.press("Enter")
            assert page.evaluate("location.hash") == "#/detail/series/tt0903747"
            return
        if case in ("pause", "hover"):
            assert page.evaluate("HeroPlugin.State.autoRotateInterval === null")
        if case == "hover":
            page.mouse.move(0, 0)
            page.wait_for_function("HeroPlugin.State.autoRotateInterval !== null")
            page.clock.fast_forward(page.evaluate("HeroPlugin.Config.ROTATION_INTERVAL"))
        else:
            next_button(page).click()
    assert page.locator("#heroLogo").inner_text() == "Fronteira"
    if case == "reduced":
        next_button(page).click()
        assert page.evaluate("HeroPlugin.State.autoRotateInterval === null")
        assert not page.evaluate("document.querySelector('#heroImage').getAnimations().length")


def geometry(page):
    errors = []
    for width, height in SIZES:
        page.set_viewport_size({"width": width, "height": height})
        positions = []
        for index in range(5):
            page.evaluate("goToTitle", index)
            if index == 3:
                page.locator("#heroLogo img").wait_for()
            positions.append(page.evaluate("""() => {
                const rect = sel => document.querySelector(sel).getBoundingClientRect();
                const heading = rect("#heroLogo");
                const hero = rect(".hero-container");
                const watch = rect(".hero-overlay-button-watch");
                const toggle = rect("#heroCatalogToggle");
                const controls = rect(".hero-controls");
                const shelf = rect(".continue-watching-row-ZiNSa");
                if (heading.top < hero.top || heading.height < 30 ||
                    watch.bottom > shelf.top || toggle.right > hero.right ||
                    (controls.left < toggle.right && controls.top < toggle.bottom))
                    throw Error("clipping or overlap");
                return [watch.x, watch.y, watch.width, toggle.x, toggle.y, controls.x, controls.y, shelf.y];
            }"""))
        print(f"{width}x{height} [watch x/y/w, toggle x/y, carousel x/y, shelf y]", positions[0])
        for index, actual in enumerate(positions[1:], start=1):
            if max(abs(a-b) for a, b in zip(positions[0], actual)) > 0.5:
                errors.append(f"{width}x{height}, slide {index}: {actual}")
    assert not errors, "geometry changed: " + str(errors)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    parser.add_argument("--ref", default="worktree")
    args = parser.parse_args()
    ref, scripts = assets(args.ref)
    for module in ("config", "cache", "main"):
        name = HERO + module + ".js"
        scripts[name] = ((ROOT / MODS / name).read_text(encoding="utf8") if ref == "worktree"
                         else git("show", ref + ":" + MODS + "/" + name))
    shell = args.shell_css.read_text(encoding="utf8")
    errors = []
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        for case in ("geometry", "idle", "manual", "focus", "hover", "pause", "reduced",
                     "anime-failure", "anime-hover", "revisit", "calendar"):
            ctx = browser.new_context(offline=True, service_workers="block", locale="pt-BR",
                                      reduced_motion="reduce" if case in ("geometry", "reduced") else "no-preference")
            page = ctx.new_page()
            exceptions = []
            page.on("pageerror", lambda error: exceptions.append(str(error)))
            try:
                scenario(page, scripts, shell, case)
                assert not exceptions, exceptions
                print("PASS", case)
            except Exception as exc:
                errors.append(f"{case}: {exc!r} {exceptions}")
            finally:
                ctx.close()
        browser.close()
    if errors:
        raise SystemExit("\n".join(errors))


if __name__ == "__main__":
    main()
