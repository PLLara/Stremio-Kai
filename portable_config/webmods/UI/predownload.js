// Keep filenames, the torrent URL and the file picker in the native player.
(() => {
  "use strict";
  if (window.KaiDownloads) return;
  window.KaiDownloads = true;
  const property = "user-data/kai-download";
  const playerSelector = '[class*="player-container"]';
  const tabsSelector = ".main-nav-bars-container-wNjS5 .buttons-container-Oc5z1";
  const icons = {
    download: '<path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>',
    pause: '<path d="M8 5v14M16 5v14" stroke-width="3"/>',
    resume: '<path d="m6 4 13 8-13 8Z"/>',
    saved: '<path d="m4 12 5 5L20 6"/>',
    library: '<path d="M12 3v11m-4-4 4 4 4-4M5 13l-2 4v3h18v-3l-2-4"/>',
  };
  let state = "idle";
  let playerButton, libraryButton;

  function send(command, args) {
    window.chrome?.webview?.postMessage(JSON.stringify({
      type: 6, object: "transport", method: "handleInboundJSON",
      args: [command, args],
    }));
  }

  function button(id, action) {
    const element = document.createElement("button");
    element.type = "button";
    element.id = id;
    element.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"></svg><span></span>';
    element.addEventListener("click", (event) => {
      event.stopPropagation();
      send("mpv-command", ["script-message-to", "predownload", action()]);
    });
    return element;
  }

  function label(element, icon, caption, description) {
    if (!element?.isConnected || element.title === description) return;
    element.title = description;
    element.setAttribute("aria-label", description);
    if (element.dataset.icon !== icon) {
      element.querySelector("svg").innerHTML = icons[icon];
      element.dataset.icon = icon;
    }
    element.querySelector("span").textContent = caption;
  }

  function render() {
    const progress = /^\d{1,2}$/.test(state) ? state + "%" : "";
    const active = progress || state === "starting";
    label(libraryButton, "library", progress,
      "Assistir offline" + (active ? " · Baixando " + progress : " · Abrir vídeos salvos"));
    if (playerButton) playerButton.disabled = state === "busy";
    if (state === "busy") {
      label(playerButton, "download", "Em uso", "Outro vídeo está sendo baixado. Volte a ele para pausar.");
    } else if (active) {
      label(playerButton, "pause", progress || "Preparando", "Pausar download " + progress + " (Ctrl+D)");
    } else if (state === "saved") {
      label(playerButton, "saved", "Salvo", "Abrir vídeos salvos");
    } else if (state === "error") {
      label(playerButton, "download", "Tentar de novo", "Falha no download. Tentar novamente (Ctrl+D)");
    } else if (state === "paused") {
      label(playerButton, "resume", "Retomar", "Retomar download (Ctrl+D)");
    } else {
      label(playerButton, "download", "Baixar", "Baixar para assistir offline (Ctrl+D)");
    }
  }

  function mount() {
    // The router retains previous pages, including their headers, in the DOM.
    const route = document.querySelector(".routes-container > .route-container:last-child") || document;
    if (location.hash.startsWith("#/player")) {
      libraryButton?.remove();
      const player = route.querySelector(playerSelector);
      const nav = player?.querySelector('[class*="horizontal-nav-bar-container"]')
        || player?.querySelector('[class*="nav-bar-layer"]');
      if (!nav || nav.contains(playerButton)) return;
      playerButton ??= button("kai-predownload",
        () => state === "saved" ? "browse-downloads" : "toggle-download");
      nav.insertBefore(playerButton, nav.querySelector(':scope > [class*="buttons-container"]'));
    } else {
      playerButton?.remove();
      const actions = route.querySelector(tabsSelector);
      if (!actions || actions.contains(libraryButton)) return;
      libraryButton ??= button("kai-offline", () => "browse-downloads");
      actions.prepend(libraryButton);
    }
    render();
  }

  function start() {
    const bridge = window.chrome?.webview;
    if (!bridge?.postMessage) return;
    bridge.addEventListener?.("message", ({ data }) => {
      if (typeof data === "string") {
        if (!data.includes(property)) return;
        try { data = JSON.parse(data); } catch { return; }
      }
      const [type, event] = Array.isArray(data?.args) ? data.args : [];
      if (type !== "mpv-prop-change" || event?.name !== property) return;
      state = String(event.data ?? "idle");
      render();
    });
    send("mpv-observe-prop", property);
    // Routes and full-screen player controls can mount after hashchange.
    const observer = new MutationObserver(() => {
      const current = location.hash.startsWith("#/player") ? playerButton : libraryButton;
      if (!current?.isConnected || current.closest(".route-container:not(:last-child)")) mount();
    });
    observer.observe(document.body, {subtree: true, childList: true});
    window.addEventListener("hashchange", mount);
    mount();
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start, {once: true});
  else start();
})();
