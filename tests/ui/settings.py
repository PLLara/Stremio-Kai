"""Exercise Kai's settings injections offline. Run python tests/ui/settings.py."""
import argparse
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


MODS = Path(__file__).resolve().parents[2] / "portable_config/webmods"
SCRIPTS = [
    "Settings/auto-fullscreen.js",
    "Settings/custom-shortcuts.js",
    "Settings/mpv-settings.js",
    "Settings/oled-theme-toggle.js",
    "UI/player-clock-eta.js",
]
NATIVE = """<!doctype html><body class="settings-container-b0DCu">
<div class="settings-content-lLXmk">
  <div class="side-menu-button-vbkJ1">Player Shortcuts</div>
  <div class="option-container-EGlcv"><div class="option-name-container-exGMI">
    <div class="label-FFamJ" id="language"></div>
  </div></div>
  <div id="categories"></div>
  <div class="section-container-twzKQ"><div class="section-title-Nt71Z">Player Shortcuts</div></div>
</div>
<script>
  const categories = document.getElementById("categories");
  categories.innerHTML = ["subs","audio","controls","advanced"].map(id =>
    '<div class="section-container-twzKQ"><div class="section-category-container-EOuS0">' +
    '<div class="label-FFamJ" id="' + id + '"></div></div></div>'
  ).join("");
  function translate(pt) {
    const labels = pt
      ? ["Idioma da interface", "Legendas", "Áudio", "Controles", "Avançado"]
      : ["UI Language", "Subtitles", "Audio", "Controls", "Advanced"];
    ["language", "subs", "audio", "controls", "advanced"].forEach((id, i) => {
      document.getElementById(id).textContent = labels[i];
    });
  }
</script>"""


def check(page, pt):
    expect(page.locator(".kai-mpv-section")).to_have_count(2)
    expect(page.locator(".kai-mpv-setting.option-container-EGlcv")).to_have_count(19)
    expect(page.locator(".side-menu-button-vbkJ1")).to_have_text("Atalhos do Kai" if pt else "Kai Shortcuts")
    expect(page.locator(".shortcut-container-ZSm5O")).to_have_count(44)
    download = page.locator(".option-container-EGlcv").filter(
        has_text="Baixar torrent" if pt else "Download torrent"
    )
    expect(download.locator("kbd")).to_have_text(["Ctrl", "D"])
    for label in (["Tema OLED", "Iniciar em tela cheia", "Mostrar relógio e horário de término",
                   "Usar formato de 24 horas", "Saída HDR direta"] if pt else
                  ["OLED Theme", "Auto Fullscreen", "Show Playback Clock & ETA",
                   "Use 24-Hour Time Format", "HDR Passthrough"]):
        expect(page.get_by_role("switch", name=label, exact=True)).to_have_count(1)
    expect(page.get_by_role("combobox", name="Modo de imagem" if pt else "Picture Mode")).to_have_count(1)


def run(browser, pt):
    # Deliberately disagree with navigator.language. The app chooses its own locale.
    page = browser.new_page(offline=True, locale="en-US" if pt else "pt-BR")
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.route("**/*", lambda r: r.fulfill(body=NATIVE, content_type="text/html; charset=utf-8"))
    page.goto("https://kai.test/#/settings")
    page.evaluate("translate", pt)
    page.add_style_tag(path=str(MODS / "Theme/Settings.css"))
    for path in SCRIPTS:
        page.add_script_tag(path=str(MODS / path))
    check(page, pt)
    for locale in [not pt, pt]:
        page.evaluate("translate", locale)
        check(page, locale)
    assert page.evaluate("localStorage.length") == 0

    hdr = page.get_by_role("switch", name="Saída HDR direta" if pt else "HDR Passthrough")
    hdr.press("Space")
    expect(hdr).to_have_attribute("aria-checked", "true")
    expect(page.locator(".kai-mpv-section input")).to_be_enabled()
    assert page.evaluate("MpvSettings.getHdrPassthrough()")

    field = page.get_by_role("combobox", name="Modo de imagem" if pt else "Picture Mode")
    field.press("Enter")
    field.locator('[role=option]').last.press("Enter")
    expect(field).to_have_attribute("aria-expanded", "false")
    assert page.evaluate("MpvSettings.getColorProfile()") == "vivid"

    labels = "Ignorar legendas por palavra-chave" if pt else "Subtitle Reject Keywords"
    field = page.get_by_role("combobox", name=labels)
    field.press("Enter")
    field.get_by_role("option", name="Limpar seleção" if pt else "None").click()
    assert page.evaluate("MpvSettings.getSmartTrackConfig().sub_reject_keywords") == []
    field.get_by_role("option", name="Selecionar tudo" if pt else "All").click()
    assert "commentary" in page.evaluate("MpvSettings.getSmartTrackConfig().sub_reject_keywords")
    page.keyboard.press("Escape")
    expect(field).to_have_attribute("aria-expanded", "false")

    languages = page.get_by_role("combobox", name="Idiomas de áudio ignorados" if pt else "Rejected Audio Languages")
    languages.press("Enter")
    languages.get_by_role("option", name="Português" if pt else "Portuguese", exact=True).click()
    assert page.evaluate("MpvSettings.getSmartTrackConfig().audio_reject_langs[0] === MpvSettings.expandLanguage('pt')")
    page.keyboard.press("Escape")
    page.evaluate("translate", not pt)
    check(page, not pt)
    expect(page.locator(".kai-mpv-section input")).to_be_enabled()
    assert page.evaluate("MpvSettings.getColorProfile()") == "vivid"
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--channel", default="msedge")
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=None if args.channel == "bundled" else args.channel)
        for pt in [True, False]:
            run(browser, pt)
            print("pt-BR" if pt else "en", "PASS")
        browser.close()
