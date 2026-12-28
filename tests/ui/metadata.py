"""Offline settings checks. Run python -B tests/ui/metadata.py [--shell-css PATH]."""
import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from run import HERE, ROOT, MODS, SHELL, assets


FIXTURE = """
<div class="settings-container-b0DCu">
 <div class="settings-content-lLXmk">
  <div class="side-menu-container-NG17D"><div class="version-info-label-uMkm7">Version</div></div>
  <div class="sections-container-EUKAe">
   <div class="section-container-twzKQ">
    <div class="option-container-EGlcv link-container-ERYsD">
     <a class="option-input-container-NPgpT" href="#stremio-community-v5">
      <div class="label-FFamJ">GitHub</div>
     </a>
    </div>
    <div class="option-container-EGlcv">
     <div class="option-name-container-exGMI"><div class="label-FFamJ" id="interface">UI Language</div></div>
    </div>
    <div id="untouched">Movie Catalog</div>
   </div>
  </div>
 </div>
</div>
"""


def check(page, shell):
    def respond(route):
        if route.request.url == "https://kai.invalid/" and route.request.resource_type == "document":
            route.fulfill(content_type="text/html", body=SHELL)
        else:
            route.abort("blockedbyclient")

    page.route("**/*", respond)
    page.set_default_timeout(5000)
    page.goto("https://kai.invalid/#/settings")
    page.add_style_tag(content=shell.read_text(encoding="utf8"))
    for name, source in assets("worktree")[1].items():
        if name.endswith(".css"):
            page.evaluate("""css => {
              const style = document.createElement("style");
              style.textContent = css;
              document.head.append(style);
            }""", source)
    page.locator(".route-content").evaluate("(node, markup) => node.innerHTML=markup", FIXTURE)
    page.evaluate("""() => {
      // No credential storage or validation service is loaded.
      const enabled = new Set(["tmdb", "mdblist"]);
      window.prefs = {language:"pt", ratings:{rottenTomatoes:false}};
      window.MetadataModules = {
        preferences:{
          get:k => prefs[k],
          set:(k,v) => { prefs[k]=v; },
          setSubField:(k,id,v) => { prefs[k][id]=v; },
        },
        apiKeys:{
          getKey:k => enabled.has(k) ? "example" : "",
          hasKey:k => enabled.has(k),
          clearKey:k => enabled.delete(k),
          setKey:k => enabled.add(k),
          validateKey:async (k,v) => v === "pending"
            ? new Promise(resolve => { window.finishValidation = resolve; })
            : {valid:v==="example", error:"Invalid API key"}
        }
      };
      localStorage.setItem("hero-movie-source-index", "5");
      localStorage.setItem("hero-series-source-index", "3");
      localStorage.setItem("heroCustomMovieUrl", "https://example.invalid/fiction.json");
      window.confirm = message => { window.question=message; return false; };
    }""")
    for name in ("UI/Hero Banner/modules/config.js", "Settings/enhanced-metadata.js",
                 "UI/Hero Banner/modules/api-selector.js"):
        page.add_script_tag(content=(ROOT / MODS / name).read_text(encoding="utf8"))

    metadata = page.locator(".kai-api-keys-section")
    hero = page.locator(".hero-banner-settings-section")
    language = page.locator("#kai-language-container .multiselect-container-w0c9l")
    movie = page.locator(".api-selector-movie .multiselect-container-w0c9l")
    custom = hero.locator(".custom-input-row input").first
    links = page.locator(".kai-links-row")

    def switch(pt):
        # React updates existing text nodes when switching language.
        page.evaluate("value => document.querySelector('#interface').firstChild.data=value",
                      "Idioma da interface" if pt else "UI Language")
        locale = "pt-BR" if pt else "en"
        for selector in (".kai-api-keys-section", ".hero-banner-settings-section"):
            page.locator(f'{selector}[lang="{locale}"]').wait_for()
            assert page.locator(selector).count() == 1
        assert page.locator("#untouched").inner_text() == "Movie Catalog"
        assert links.locator("a").count() == 3
        assert page.locator(".kai-version-label").count() == 1
        assert (("Metadados avançados" if pt else "Enhanced Metadata") in metadata.inner_text())
        assert (("Catálogo de filmes" if pt else "Movie Catalog") in hero.inner_text())
        assert (("Apoiar o projeto" if pt else "Support Development") in links.inner_text())
        assert metadata.locator(".kai-settings-input").first.get_attribute("placeholder") == (
            "Insira a chave de API" if pt else "Enter API Key...")

    switch(False)
    assert language.inner_text().strip() == "Portuguese"
    assert movie.inner_text().strip() == "Custom"
    original = page.evaluate("JSON.stringify([localStorage, prefs, HeroPlugin.Config.SOURCES])")
    switch(True)
    assert page.evaluate("JSON.stringify([localStorage, prefs, HeroPlugin.Config.SOURCES])") == original
    assert language.inner_text().strip() == "Português"
    assert movie.inner_text().strip() == "Personalizado"
    assert custom.input_value() == "https://example.invalid/fiction.json"
    assert "Cinemeta · populares" in hero.inner_text()
    assert "Rotten Tomatoes (crítica)" in metadata.inner_text()
    assert "Rotten Tomatoes (público)" in metadata.inner_text()
    for width in (1440, 800, 320, 390):
        page.set_viewport_size({"width": width, "height": 844})
        assert not page.evaluate("""() => Array.from(document.querySelectorAll(
          ":is(.kai-api-keys-section,.hero-banner-settings-section) :is(.label-FFamJ,.kai-info-note,.section-title-Nt71Z,.kai-settings-input,.option-input-container-NPgpT)"
        )).filter(el => {
          const r=el.getBoundingClientRect();
          return r.width && (r.x < -1 || r.right > innerWidth+1 || el.scrollWidth > el.clientWidth+2);
        }).map(el => el.className)""")
    print("PASS native locale, unchanged settings, narrow and desktop layout")

    movie.click()
    movie.locator('[data-value="0"]').click()
    assert not custom.is_visible()
    assert page.evaluate("localStorage.getItem('hero-movie-source-index')") == "0"
    movie.click()
    movie.locator('[data-value="5"]').click()
    assert custom.is_visible() and custom.input_value() == "https://example.invalid/fiction.json"
    assert page.evaluate("HeroPlugin.Config.MOVIE_CATALOG_URL") == custom.input_value()
    assert page.evaluate("localStorage.getItem('hero-series-source-index')") == "3"
    for code, shown in (("en", "Inglês"), ("fr", "Francês")):
        language.click()
        language.locator(f'[data-value="{code}"]').click()
        assert language.inner_text().strip() == shown
        assert page.evaluate("prefs.language") == code
        assert "Idioma salvo" in page.evaluate("question")
    metadata.get_by_role("switch", name="Notas do Rotten Tomatoes (crítica)").press("Space")
    assert page.evaluate("prefs.ratings") == {"rottenTomatoes": True}
    print("PASS custom/none indices, source URL, repeat language changes, provider IDs")

    field = metadata.locator("input").first
    field.fill("")
    assert not language.is_visible()
    field.fill("pending")
    page.wait_for_function("typeof finishValidation === 'function'")
    field.fill("bad-example")
    page.evaluate("finishValidation({valid:true})")
    metadata.locator('[data-status="invalid"][title="Chave inválida"]').wait_for()
    assert not language.is_visible(), "stale response enabled a new input"
    field.fill("example")
    language.wait_for()
    switch(False)
    assert language.inner_text().strip() == "French"
    assert movie.inner_text().strip() == "Custom"
    assert page.evaluate("prefs.language") == "fr"
    assert "Rotten Tomatoes (Critics)" in metadata.inner_text()
    print("PASS simulated validation and switching back to English")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shell-css", type=Path, default=HERE / "shell.css")
    args = parser.parse_args()
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(locale="pt-BR", offline=True, service_workers="block")
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        check(page, args.shell_css)
        assert not errors, errors
        browser.close()
