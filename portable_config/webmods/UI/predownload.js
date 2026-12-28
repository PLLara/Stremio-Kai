// Save the current torrent through mpv. Only mpv knows the actual playback URL.
(() => {
  "use strict";

  function mount() {
    const player = document.querySelector('[class*="player-container"]');
    const nav = player?.querySelector('[class*="horizontal-nav-bar-container"]')
      || player?.querySelector('[class*="nav-bar-layer"]');
    if (!nav || nav.querySelector("#kai-predownload")) return;

    const button = document.createElement("button");
    button.id = "kai-predownload";
    button.type = "button";
    button.title = "Baixar ou pausar o torrent em Vídeos / Stremio Kai (Ctrl+D)";
    button.innerHTML = `<svg width="20" height="20" viewBox="0 0 24 24"
      fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"
      stroke-linejoin="round" aria-hidden="true">
      <path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>
    </svg>Baixar`;
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      window.chrome.webview.postMessage(JSON.stringify({
        type: 6,
        object: "transport",
        method: "handleInboundJSON",
        args: ["mpv-command", ["script-message-to", "predownload", "toggle-download"]],
      }));
    });
    const actions = nav.querySelector(':scope > [class*="buttons-container"]');
    nav.insertBefore(button, actions);
  }

  let timer;
  function onRoute() {
    clearInterval(timer);
    if (location.hash.startsWith("#/player")) {
      mount();
      timer = setInterval(mount, 1000);
    } else {
      document.getElementById("kai-predownload")?.remove();
    }
  }

  window.addEventListener("hashchange", onRoute);
  onRoute();
})();
