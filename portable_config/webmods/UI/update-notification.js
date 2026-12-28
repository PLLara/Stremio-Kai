// Keep news about the original distribution in Settings. Its installer does
// not include this fork's UI, so the home logo must never redirect to it.
(() => {
  if (window.KaiUpdatePlugin?.initialized) return;
  const config = {
    CURRENT_VERSION: "4.8.0",
    REPO_URL: "https://api.github.com/repos/allecsc/Stremio-Kai/releases/latest",
    RELEASES_URL: "https://allecsc.github.io/Stremio-Kai/changelog.html",
  };
  window.KaiUpdatePlugin = { initialized: true, config };

  let check;
  const observer = new MutationObserver(render);
  const link = document.createElement("a");
  link.className = "kai-release-notice";
  link.href = config.RELEASES_URL;
  link.target = "_blank";
  link.rel = "noopener noreferrer";

  function render() {
    const side = document.querySelector(".route-container:last-child .settings-container-b0DCu .side-menu-container-NG17D");
    if (!side || side.contains(link) || !link.textContent) return;
    side.append(link);
    observer.disconnect();
  }

  async function visit() {
    observer.disconnect();
    if (!location.hash.startsWith("#/settings")) return;
    try {
      check ??= fetch(config.REPO_URL, { signal: AbortSignal.timeout(8000) })
        .then(response => response.ok ? response.json() : null);
      const release = await check;
      if (!release?.tag_name || release.tag_name === "v" + config.CURRENT_VERSION ||
          !location.hash.startsWith("#/settings")) return;
      link.textContent = "Novidades do Kai original · " + release.tag_name;
      observer.observe(document.body, { childList: true, subtree: true });
      render();
    } catch {
      // Settings, including offline playback, remain usable without GitHub.
      check = undefined;
    }
  }

  window.addEventListener("hashchange", visit);
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", visit, {once:true});
  else visit();
})();
