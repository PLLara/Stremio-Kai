window.HeroPlugin = window.HeroPlugin || {};

(() => {
  const plugin = window.HeroPlugin;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const decoder = document.createElement("textarea");

  function decode(value) {
    if (!value) return "";
    if (typeof value !== "string" || !value.includes("&")) return String(value);
    decoder.innerHTML = value;
    return decoder.value;
  }

  function titleName(title) {
    return decode(title.extractedTitle || title.title || title.name || title.originalTitle);
  }

  function formatRuntime(value) {
    if (!value || value === "Unknown") return "";
    const minutes = /^(\d+)(?:\s*min)?$/i.exec(String(value))?.[1];
    if (!minutes) return String(value);
    if (+minutes < 60) return minutes + " min";
    const rest = minutes % 60;
    return Math.floor(minutes / 60) + "h" + (rest ? " " + rest + "min" : "");
  }

  // Cached enrichments and the built-in cold-start titles use different keys.
  function details(title) {
    const id = title.imdb || title.id || title.extractedIds?.imdb;
    const type = title.type || title.extractedType || "movie";
    const name = titleName(title);
    const seasons = parseInt(title.seasons, 10);
    const year = title.releaseInfo || title.year;
    const meta = [
      year ? String(year).replace(/(\d)-(?=\d)/, "$1–") : "",
      type === "series" && seasons > 0
        ? seasons + (seasons === 1 ? " temporada" : " temporadas")
        : "",
      formatRuntime(title.duration || title.runtime),
      title.isAnime ? title.studio?.name : title.network?.name,
    ].filter(Boolean);

    return {
      name, id, type, meta,
      synopsis: decode(title.plot || title.description || title.tagline),
    };
  }

  // All media-specific text and attributes are assigned through DOM properties.
  const markup = `
    <section class="hero-container" aria-roledescription="carrossel" aria-label="Destaques">
      <img alt="" class="hero-image" id="heroImage" decoding="async">
      <div class="hero-overlay">
        <h1 class="hero-logo-container" id="heroLogo"></h1>
        <div class="hero-meta-row" id="heroMetaRow"></div>
        <div class="hero-tags-track"></div>
        <p class="hero-overlay-description" id="heroDescription"></p>
        <div class="hero-overlay-actions">
          <button type="button" class="hero-overlay-button-watch">
            <svg aria-hidden="true" viewBox="0 0 24 24" fill="currentColor"><path d="M6 3.6a1.1 1.1 0 0 1 1.7-.93l13.1 8.4a1.1 1.1 0 0 1 0 1.86l-13.1 8.4A1.1 1.1 0 0 1 6 20.4Z"/></svg>
            <span></span>
          </button>
          <button type="button" id="heroCatalogToggle" class="hero-catalog-btn">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m16 3 4 4-4 4M20 7H4m4 14-4-4 4-4M4 17h16"/></svg>
            <span></span>
          </button>
        </div>
      </div>
      <div class="hero-controls" role="group" aria-label="Navegar pelos destaques">
        <button type="button" class="hero-control-btn" aria-label="Destaque anterior"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 5-7 7 7 7"/></svg></button>
        <div class="hero-indicators"></div>
        <button type="button" class="hero-control-btn" aria-label="Próximo destaque"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg></button>
        <button type="button" class="hero-rotation-toggle"><svg viewBox="0 0 24 24" aria-hidden="true"><path/></svg></button>
      </div>
      <div class="hero-banner-loader" role="status" hidden><span></span><progress></progress></div>
    </section>
  `.trim(); // Keep all inserted nodes inside the section removed on navigation.

  function renderLogo(heading, title, name) {
    heading.title = decode(title.originalTitle) || name;
    heading.textContent = name;
    heading.classList.toggle("long-title", name.length > 20);
    if (!title.logo) return;
    const image = new Image();
    image.decoding = "async";
    image.alt = name;
    image.className = "hero-overlay-image";
    // Retain the readable title on slow connections and broken logos.
    image.onload = () => {
      if (heading.pendingLogo === image) heading.replaceChildren(image);
    };
    heading.pendingLogo = image;
    image.src = title.logo;
  }

  function renderMetadata(row, title, info) {
    row.replaceChildren();
    const utils = window.MetadataModules?.ratingsUtils;
    const showImdb = window.MetadataModules?.preferences?.get("ratings")?.imdb !== false;
    const score = Number(title.ratings?.imdb?.score || title.ratingsImdb || title.numericRating);
    if (showImdb && score > 0 && /^tt\d+$/.test(info.id)) {
      const link = document.createElement("a");
      link.className = "hero-score";
      link.href = "https://www.imdb.com/title/" + info.id + "/";
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      link.innerHTML = '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 1 15.3 8 23 9l-5.6 5.4 1.4 7.6L12 18.4 5.2 22l1.4-7.6L1 9l7.7-1Z"/></svg>';
      const label = score.toLocaleString("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
      link.title = "IMDb " + label + "/10";
      link.setAttribute("aria-label", link.title);
      link.append(label);
      row.append(link);
    }
    for (const text of info.meta) {
      const span = document.createElement("span");
      span.textContent = decode(text);
      row.append(span);
    }
    if (title.contentRating) {
      const cert = document.createElement("span");
      cert.className = "hero-certification";
      cert.textContent = title.contentRating;
      cert.title = utils?.getContentRatingDefinition?.(title.contentRating) || "";
      row.append(cert);
    }
    // Keep Kai's other rating providers, their links and the user's preferences.
    if (utils?.createRatingsHTML) {
      const ratings = { ...title.ratings };
      delete ratings.imdb;
      const html = utils.createRatingsHTML({ ...title, ratings }, {
        prefix: "hero-rating", containerClass: "hero-ratings-row",
      });
      if (html) row.insertAdjacentHTML("beforeend", html);
    }
  }

  const standardGenres = new Set([
    "action", "adventure", "animation", "biography", "comedy", "crime",
    "documentary", "drama", "family", "fantasy", "history", "horror",
    "mystery", "romance", "sci-fi", "sport", "thriller", "war", "western",
    "reality-tv", "talk-show", "game-show",
  ]);

  function renderGenres(track, title, type) {
    track.replaceChildren();
    const seen = new Set();
    for (const value of [title.demographics, title.genres, title.interests].flat()) {
      const genre = decode(value?.name || value).trim();
      if (!genre || seen.has(genre.toLowerCase())) continue;
      seen.add(genre.toLowerCase());
      const link = document.createElement("a");
      link.className = "hero-badge";
      link.textContent = genre;
      link.href = standardGenres.has(genre.toLowerCase())
        ? "#/discover/https%3A%2F%2Fv3-cinemeta.strem.io%2Fmanifest.json/" + type + "/top?genre=" + encodeURIComponent(genre)
        : "#/search?search=" + encodeURIComponent(genre);
      track.append(link);
    }
  }

  // The native preview already has the right links, progress and menu actions.
  // Add paging only when there are more real entries than can fit on one screen.
  function bindResumeRail(track) {
    const header = track.parentElement.querySelector(".header-container-tR3Ev");
    if (!header) return;
    const controls = document.createElement("div");
    controls.className = "kai-rail-controls";
    controls.innerHTML = `
      <button type="button" aria-label="Itens anteriores de Continuar assistindo">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 5-7 7 7 7"/></svg>
      </button>
      <button type="button" aria-label="Próximos itens de Continuar assistindo">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 5 7 7-7 7"/></svg>
      </button>`;
    header.insertBefore(controls, header.querySelector(".see-all-container-MoOtW"));
    const [prev, next] = controls.children;
    function update() {
      const max = track.scrollWidth - track.clientWidth;
      controls.hidden = max < 2;
      const first = track.scrollLeft < 1;
      const last = track.scrollLeft >= max - 1;
      // Move focus before disabling the paging button at either boundary.
      if (!first) prev.disabled = false;
      if (!last) next.disabled = false;
      if (first && !last && document.activeElement === prev) next.focus({ preventScroll: true });
      if (last && !first && document.activeElement === next) prev.focus({ preventScroll: true });
      prev.disabled = first;
      next.disabled = last;
    }
    function advance(direction) {
      const first = track.querySelector(".meta-item-container-Tj0Ib");
      if (!first) return;
      const gap = parseFloat(getComputedStyle(track).columnGap) || 0;
      const step = first.offsetWidth + gap;
      const perPage = Math.max(1, Math.round(track.clientWidth / step));
      track.scrollBy({
        left: direction * step * perPage,
        behavior: reducedMotion.matches ? "instant" : "smooth",
      });
    }
    prev.addEventListener("click", () => advance(-1));
    next.addEventListener("click", () => advance(1));
    track.addEventListener("scroll", update, { passive: true });
    const layout = new ResizeObserver(update);
    layout.observe(track);
    const items = new MutationObserver(update);
    items.observe(track, { childList: true });
    update();
    return () => {
      layout.disconnect();
      items.disconnect();
      track.removeEventListener("scroll", update);
      controls.remove();
    };
  }

  const UI = plugin.UI = {
    isBoardPage() {
      return ["#/", "", "#"].includes(location.hash);
    },

    findParentElement() {
      return document.querySelector(".board-container-DTN_b .board-content-nPWv1");
    },

    shouldShowHero() {
      // Rely on the active board, not the language or visibility of the sidebar.
      return this.isBoardPage() && !!this.findParentElement() && !plugin.State.isHeroDisabled;
    },

    updateResumeRail() {
      const board = this.isBoardPage() && this.findParentElement();
      if (board !== this.resumeBoard) {
        this.resumeObserver?.disconnect();
        this.resumeBoard = board;
        if (board) {
          this.resumeObserver = new MutationObserver(() => this.updateResumeRail());
          this.resumeObserver.observe(board, { childList: true });
        }
      }
      const track = board && board.querySelector(
        ".continue-watching-row-ZiNSa .meta-items-container-qcuUA",
      );
      if (track === this.resumeTrack) return;
      this.releaseRail?.();
      this.resumeTrack = track;
      this.releaseRail = track ? bindResumeRail(track) : null;
    },

    addHeroDiv() {
      const state = plugin.State;
      if (!this.shouldShowHero() || this.root?.isConnected) return;
      if (state.heroTitles.length) this.createHeroDirect();
      else if (!state.isInitializing) window.dispatchEvent(new CustomEvent("hero-request-init"));
    },

    createHeroDirect() {
      if (!this.shouldShowHero()) return;
      const state = plugin.State;
      if (!state.heroTitles.length) state.heroTitles = [...state.fallbackTitles];
      if (state.currentIndex >= state.heroTitles.length) state.currentIndex = 0;
      const parent = this.findParentElement();
      this.updateResumeRail();
      if (this.root?.isConnected && this.root.parentNode === parent) {
        this.updateHeroContent(state.heroTitles[state.currentIndex], false);
        this.hideBannerLoading();
        window.dispatchEvent(new Event("hero-start-rotation"));
        return;
      }

      this.removeHero();
      // Live inside the board scroller. Catalogs can fill the window after the hero
      // scrolls out, and the native ordering of Continue Watching stays intact.
      parent.insertAdjacentHTML("afterbegin", markup);
      const root = this.root = parent.firstElementChild;
      document.body.classList.add("hero-active");

      const [prev, next] = root.querySelectorAll(".hero-control-btn");
      prev.addEventListener("click", () => window.previousTitle());
      next.addEventListener("click", () => window.nextTitle());
      root.querySelector(".hero-overlay-button-watch").addEventListener("click", () => {
        const info = details(state.heroTitles[state.currentIndex]);
        if (info.id) window.playTitle(info.type, info.id);
        else location.hash = "#/search?search=" + encodeURIComponent(info.name);
      });
      root.querySelector("#heroCatalogToggle").addEventListener("click", () => window.toggleCatalog());
      root.querySelector(".hero-indicators").addEventListener("click", (event) => {
        const button = event.target.closest(".hero-indicator");
        if (button) window.goToTitle(Number(button.dataset.index));
      });
      root.querySelector(".hero-rotation-toggle").addEventListener("click", () => {
        state.isAutoRotating = !state.isAutoRotating;
        this.updateRotationButton();
        window.dispatchEvent(new Event("hero-start-rotation"));
      });
      root.querySelector(".hero-image").addEventListener("error", (event) => {
        event.target.hidden = true;
      });
      const scroll = window.MetadataModules?.scrollUtils?.ScrollUtils;
      scroll?.attachMomentumScroll(root.querySelector(".hero-tags-track"));

      this.observeRotation();
      this.updateHeroContent(state.heroTitles[state.currentIndex], false);
      if (this.pendingCatalog) this.showBannerLoading(this.pendingCatalog);
      window.dispatchEvent(new CustomEvent("hero-banner-created"));
    },

    removeHero() {
      clearTimeout(this.noticeTimer);
      this.visibilityObserver?.disconnect();
      this.root?.remove();
      this.root = null;
      this.inView = false;
      document.body?.classList.remove("hero-active");
      window.dispatchEvent(new Event("hero-stop-rotation"));
    },

    observeRotation() {
      const root = this.root;
      const schedule = () => window.dispatchEvent(new Event("hero-start-rotation"));
      root.addEventListener("mouseenter", schedule);
      root.addEventListener("mouseleave", schedule);
      root.addEventListener("focusin", schedule);
      root.addEventListener("focusout", () => queueMicrotask(schedule));
      this.visibilityObserver = new IntersectionObserver(([entry]) => {
        if (entry.target !== this.root) return;
        this.inView = entry.isIntersecting;
        schedule();
      });
      this.visibilityObserver.observe(root);
    },

    canRotate() {
      return this.root?.isConnected && this.inView && !document.hidden &&
        !this.root.matches(":hover") && !this.root.querySelector(":focus-visible") &&
        !plugin.State.isSwitching &&
        plugin.State.isAutoRotating && (plugin.State.heroTitles.length > 1 || !!plugin.State.queuedTitles);
    },

    updateRotationButton() {
      if (!this.root) return;
      const playing = plugin.State.isAutoRotating;
      const button = this.root.querySelector(".hero-rotation-toggle");
      button.title = playing ? "Pausar destaques" : "Iniciar destaques";
      button.setAttribute("aria-label", button.title);
      button.querySelector("path").setAttribute("d", playing
        ? "M8 5v14m8-14v14" : "M6 4v16l13-8Z");
    },

    injectCatalogToggle() {
      const button = this.root?.querySelector("#heroCatalogToggle");
      if (!button) return;
      const movies = plugin.State.currentCatalog === "movies";
      button.title = movies ? "Mostrar destaques de animes" : "Mostrar destaques de filmes e séries";
      button.querySelector("span").textContent = movies ? "Ver animes" : "Filmes e séries";
    },

    updateHeroContent(title, animate = true) {
      const root = this.root;
      if (!root?.isConnected || !title) return;
      // Reset the previous slide before changing any DOM. Setting scrollLeft
      // after populating each row would force layout mid-render.
      const meta = root.querySelector("#heroMetaRow");
      const tags = root.querySelector(".hero-tags-track");
      if (meta.childElementCount) meta.scrollLeft = 0;
      if (tags.childElementCount) tags.scrollLeft = 0;
      const info = details(title);
      const image = root.querySelector("#heroImage");
      // Never leave a broken image or the preceding film's artwork under a new title.
      if (!title.background || image.getAttribute("src") !== title.background) {
        image.hidden = true;
        image.onload = () => { image.hidden = !image.naturalWidth; };
        image.onerror = () => { image.hidden = true; };
        if (title.background) image.src = title.background;
        else image.removeAttribute("src");
      } else if (image.complete) {
        image.hidden = !image.naturalWidth;
      }
      const heading = root.querySelector("#heroLogo");
      heading.pendingLogo = null;
      renderLogo(heading, title, info.name);
      renderMetadata(meta, title, info);
      renderGenres(tags, title, info.type);
      root.querySelector("#heroDescription").textContent = info.synopsis;
      const action = root.querySelector(".hero-overlay-button-watch");
      const label = !info.id ? "Buscar título" : info.type === "series" ? "Ver episódios" : "Ver filme";
      action.querySelector("span").textContent = label;
      action.setAttribute("aria-label", label + " • " + info.name);

      this.updateIndicators();
      this.injectCatalogToggle();
      this.updateRotationButton();
      // State changes immediately, including when a remote sends several keypresses.
      // No animation timeout can bring back a superseded title.
      if (animate && !reducedMotion.matches) {
        image.animate([{ opacity: 0.5 }, { opacity: 1 }], { duration: 260, easing: "ease-out" });
      }
    },

    updateIndicators() {
      if (!this.root) return;
      const { currentIndex, heroTitles } = plugin.State;
      const track = this.root.querySelector(".hero-indicators");
      track.parentElement.hidden = heroTitles.length < 2 && !plugin.State.queuedTitles;
      // A sliding set of five targets keeps 20-title catalogs operable on narrow displays.
      const count = Math.min(heroTitles.length, 5);
      const first = Math.max(0, Math.min(currentIndex - 2, heroTitles.length - count));
      const focused = track.contains(document.activeElement);
      while (track.childElementCount > count) track.lastElementChild.remove();
      for (let i = 0; i < count; i++) {
        const index = first + i;
        const button = track.children[i] || track.appendChild(document.createElement("button"));
        button.type = "button";
        button.className = "hero-indicator";
        button.dataset.index = index;
        button.title = titleName(heroTitles[index]);
        button.setAttribute("aria-label", (index + 1) + " de " + heroTitles.length + " • " + button.title);
        button.setAttribute("aria-current", String(index === currentIndex));
        button.tabIndex = index === currentIndex ? 0 : -1;
      }
      if (focused) track.children[currentIndex - first]?.focus({ preventScroll: true });
    },

    showBannerLoading({ catalog, total } = {}) {
      this.pendingCatalog = { catalog, total };
      const loader = this.root?.querySelector(".hero-banner-loader");
      if (!loader) return;
      clearTimeout(this.noticeTimer);
      this.root.querySelector("#heroCatalogToggle").setAttribute("aria-disabled", "true");
      loader.querySelector("progress").hidden = false;
      loader.hidden = false;
      loader.querySelector("span").textContent = catalog === "anime"
        ? "Carregando animes" : "Atualizando destaques";
      this.updateBannerLoading({ total });
    },

    showCatalogError(message = "Catálogo indisponível. Tente de novo.") {
      const loader = this.root?.querySelector(".hero-banner-loader");
      if (!loader) return;
      loader.querySelector("span").textContent = message;
      loader.querySelector("progress").hidden = true;
      loader.hidden = false;
      this.noticeTimer = setTimeout(() => this.hideBannerLoading(), 4500);
    },

    updateBannerLoading({ current = 0, total } = {}) {
      const progress = this.root?.querySelector(".hero-banner-loader progress");
      if (!progress) return;
      if (total && current) {
        progress.max = total;
        progress.value = Math.max(progress.value, current);
      }
    },

    hideBannerLoading() {
      this.pendingCatalog = null;
      if (!this.root) return;
      const loader = this.root.querySelector(".hero-banner-loader");
      loader.hidden = true;
      loader.querySelector("progress").removeAttribute("value");
      this.root.querySelector("#heroCatalogToggle").removeAttribute("aria-disabled");
    },

    setupHeroObserver(callback) {
      this.disconnectHeroObserver();
      window.heroObserver = new MutationObserver(() => {
        if (!this.isBoardPage()) return;
        if (!this.resumeBoard?.isConnected && this.findParentElement()) this.updateResumeRail();
        if (!plugin.State.isHeroDisabled && !this.root?.isConnected &&
            (!plugin.State.isInitializing || plugin.State.heroTitles.length)) callback();
      });
      window.heroObserver.observe(document.body || document.documentElement, { childList: true, subtree: true });
    },

    disconnectHeroObserver() {
      window.heroObserver?.disconnect();
      delete window.heroObserver;
    },
  };

  reducedMotion.addEventListener("change", () => {
    if (!plugin.State) return;
    plugin.State.isAutoRotating = !reducedMotion.matches;
    UI.updateRotationButton();
    window.dispatchEvent(new Event("hero-start-rotation"));
  });
})();
