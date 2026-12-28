// Ensure namespace exists
window.HeroPlugin = window.HeroPlugin || {};

// Main logic wrapper
window.HeroPlugin.Main = {
  /**
   * Initialize the Hero Banner Plugin.
   * Sets up state, attempts to load from cache, or fetches new data.
   */
  init: function () {
    // Idempotency: prevent double-init zombies
    if (window.HeroPlugin.Main.initialized) {
      console.log("[Hero Plugin] Main module already initialized, skipping.");
      return;
    }
    window.HeroPlugin.Main.initialized = true;

    const CONFIG = window.HeroPlugin.Config;
    const HeroState = window.HeroPlugin.State;
    const Cache = window.HeroPlugin.Cache;
    const Service = window.HeroPlugin.catalogService;
    const UI = window.HeroPlugin.UI;

    // ==========================================
    // UTILITIES
    // ==========================================

    /**
     * Debounces function execution to prevent excessive calls.
     * @param {Function} func - Function to debounce
     * @param {number} wait - Delay in milliseconds
     * @returns {Function} Debounced function
     */
    function debounce(func, wait) {
      let timeout;
      return function (...args) {
        const later = () => {
          clearTimeout(timeout);
          func(...args);
        };
        clearTimeout(timeout);
        timeout = setTimeout(later, wait);
      };
    }

    // A cold start can show the built-in titles while the requested catalog loads.
    // A cached visit must not fetch a second collection the viewer has not opened.
    function cachedCatalog(catalog) {
      const anime = catalog === "anime";
      const key = anime ? "animeTitles" : "movieSeriesTitles";
      if (!HeroState[key].length) {
        const cache = anime ? Cache.loadAnimeCache()?.titles : Cache.loadMovieCache();
        if (Array.isArray(cache) && cache.length) HeroState[key] = cache;
      }
      return HeroState[key];
    }

    async function loadCatalog(catalog) {
      const cached = cachedCatalog(catalog);
      if (cached.length) return cached;

      const anime = catalog === "anime";
      const total = anime ? CONFIG.ANIME_CATALOG_LIMIT :
        CONFIG.MOVIE_CATALOG_LIMIT + CONFIG.SERIES_CATALOG_LIMIT;
      UI.showBannerLoading({ catalog, total });
      let timer;
      let pending = true;
      let completed = 0;
      const report = (_msg, _progress, current) => {
        // Movie and series enrichments run concurrently with separate counters.
        if (pending && current) UI.updateBannerLoading({ current: ++completed, total });
      };
      try {
        const titles = await Promise.race([
          anime ? Service.getAnimeCatalog(total, report) : Service.getMoviesAndSeries(report),
          new Promise(resolve => { timer = setTimeout(() => resolve([]), 20000); }),
        ]);
        if (titles?.length) {
          if (anime) {
            HeroState.animeTitles = titles;
          } else {
            HeroState.movieSeriesTitles = titles;
            Cache.saveMovieCache(titles);
          }
          return titles;
        }
      } catch (error) {
        console.warn("[Hero Plugin] Catalog unavailable", error);
      } finally {
        pending = false;
        clearTimeout(timer);
        UI.hideBannerLoading();
      }
      return [];
    }

    async function initializeTitles() {
      if (HeroState.isInitializing || HeroState.isHeroDisabled) return;
      if (!CONFIG.MOVIE_CATALOG_URL && !CONFIG.SERIES_CATALOG_URL) {
        HeroState.isHeroDisabled = true;
        UI.removeHero();
        return;
      }

      HeroState.isInitializing = true;
      try {
        const catalog = HeroState.currentCatalog;
        if (!cachedCatalog(catalog).length) UI.createHeroDirect();
        const titles = await loadCatalog(catalog);
        if (titles.length) {
          HeroState.heroTitles = titles;
          HeroState.currentIndex = 0;
        } else {
          HeroState.heroTitles = [...HeroState.fallbackTitles];
          HeroState.movieSeriesTitles = HeroState.heroTitles;
          HeroState.currentCatalog = "movies";
        }
        HeroState.initializationComplete = true;
        HeroState.titlesReady = true;
        UI.createHeroDirect();
        if (!titles.length) UI.showCatalogError("Catálogo indisponível. Exibindo seleções do Kai.");
        setupBackgroundTimers(titles.length > 0);
      } finally {
        HeroState.isInitializing = false;
      }
    }

    /**
     * Sets up background refresh interval and initial check.
     */
    function setupBackgroundTimers(hasCatalog) {
      if (!HeroState.backgroundRefreshInterval) {
        HeroState.backgroundRefreshInterval = setInterval(
          silentBackgroundRefresh,
          CONFIG.CHECK_INTERVAL
        );
        if (hasCatalog && !Cache.isCacheValid()) {
          setTimeout(silentBackgroundRefresh, 2000);
        }
      }
    }

    // ==========================================
    // BACKGROUND LOGIC
    // ==========================================

    /**
     * Performs a background refresh of data without interrupting the UI.
     * Checks if the daily cache is stale and refetches if necessary.
     *
     * IMPORTANT: This function updates the CACHE and STATE only.
     * It does NOT update the visible UI - user continues seeing stale content.
     * New content will be visible on next app launch/navigation.
     */
    async function silentBackgroundRefresh() {
      if (HeroState.isRefreshing || Cache.isCacheValid()) return;

      if (!window.MetadataModules || !window.MetadataModules.ready) {
        window.addEventListener("metadata-modules-ready", silentBackgroundRefresh, { once: true });
        return;
      }

      HeroState.isRefreshing = true;

      try {
        if (!Cache.isCacheValid()) {
          console.log(
            "[Hero Plugin] Global cache stale (new day detected), refreshing ALL catalogs in background..."
          );

          const collectedTitles = await Service.getMoviesAndSeries();
          if (collectedTitles.length > 0) {
            Cache.saveMovieCache(collectedTitles);
            HeroState.movieSeriesTitles = collectedTitles;
            console.log(
              `[Hero Plugin] Background refresh: Cached ${collectedTitles.length} movies for next launch`
            );
          }

          const existingAnime =
            HeroState.animeTitles.length > 0
              ? HeroState.animeTitles
              : Cache.loadAnimeCache()?.titles || [];

          if (!existingAnime.length) return;
          console.log(
            `[Hero Plugin] Prepending today's anime to ${existingAnime.length} existing titles...`
          );
          const updatedAnime = await Service.refreshAnimeCatalog(existingAnime);
          if (updatedAnime.length > 0) {
            Cache.saveAnimeCache({
              titles: updatedAnime,
              lastUpdated: Date.now(),
              daysProcessed: 0,
              targetSize: updatedAnime.length,
            });
            HeroState.animeTitles = updatedAnime;
            console.log(
              `[Hero Plugin] Background refresh: Cached ${updatedAnime.length} anime (prepended today's titles) for next launch`
            );
          }

          console.log(
            "[Hero Plugin] Background refresh complete. New content will be visible on next app launch."
          );
        }
      } catch (error) {
        console.warn("[Hero Plugin] Silent background refresh failed:", error);
      } finally {
        HeroState.isRefreshing = false;
      }
    }

    // ==========================================
    // ROTATION LOGIC
    // ==========================================

    function startAutoRotate() {
      stopAutoRotate();
      if (UI.canRotate()) {
        HeroState.autoRotateInterval = setInterval(() => {
          HeroState.currentIndex =
            (HeroState.currentIndex + 1) % HeroState.heroTitles.length;
          UI.updateHeroContent(HeroState.heroTitles[HeroState.currentIndex]);
        }, CONFIG.ROTATION_INTERVAL);
      }
    }

    function stopAutoRotate() {
      if (HeroState.autoRotateInterval) {
        clearInterval(HeroState.autoRotateInterval);
        HeroState.autoRotateInterval = null;
      }
    }

    function resetAutoRotate() {
      if (HeroState.isAutoRotating) {
        stopAutoRotate();
        startAutoRotate();
      }
    }

    // ==========================================
    // GLOBAL FUNCTIONS & API
    // ==========================================

    Object.assign(window, {
      playTitle: (type, imdbId) => {
        window.location.hash = `#/detail/${type}/${imdbId}`;
      },
      showMoreInfo: (type, imdbId) => {
        window.location.hash = `#/detail/${type}/${imdbId}`;
      },
      goToTitle: (index) => {
        if (
          index !== HeroState.currentIndex &&
          index >= 0 &&
          index < HeroState.heroTitles.length
        ) {
          HeroState.currentIndex = index;
          UI.updateHeroContent(HeroState.heroTitles[HeroState.currentIndex]);
          resetAutoRotate();
        }
      },
      nextTitle: () => {
        HeroState.currentIndex =
          (HeroState.currentIndex + 1) % HeroState.heroTitles.length;
        UI.updateHeroContent(HeroState.heroTitles[HeroState.currentIndex]);
        resetAutoRotate();
      },
      previousTitle: () => {
        HeroState.currentIndex =
          (HeroState.currentIndex - 1 + HeroState.heroTitles.length) %
          HeroState.heroTitles.length;
        UI.updateHeroContent(HeroState.heroTitles[HeroState.currentIndex]);
        resetAutoRotate();
      },
      skipLoading: () => {
        UI.hideBannerLoading();
        HeroState.heroTitles = [...HeroState.fallbackTitles];
        UI.createHeroDirect();
      },
      toggleCatalog: async () => {
        if (HeroState.isInitializing || HeroState.isSwitching) return;
        const target = HeroState.currentCatalog === "movies" ? "anime" : "movies";
        HeroState.isSwitching = true;
        stopAutoRotate();
        try {
          const titles = await loadCatalog(target);
          if (!titles.length) {
            UI.showCatalogError();
            return;
          }
          HeroState.currentCatalog = target;
          HeroState.heroTitles = titles;
          HeroState.currentIndex = 0;
          UI.updateHeroContent(titles[0]);
          localStorage.setItem(CONFIG.CATALOG_PERSIST_KEY, target);
        } finally {
          HeroState.isSwitching = false;
          startAutoRotate();
        }
      },
    });

    // ==========================================
    // NAVIGATION & EVENTS
    // ==========================================

    function handleNavigation() {
      UI.updateResumeRail();
      if (!UI.shouldShowHero()) {
        if (UI.root) UI.removeHero();
        return;
      }
      UI.addHeroDiv();
    }

    // Single debounced handler for all state changes
    const debouncedNavigation = debounce(handleNavigation, 32);

    function setupHeroObserver() {
      UI.setupHeroObserver(() => {
        debouncedNavigation();
      });
    }

    function cleanupOnUnload() {
      console.log("[Hero Plugin] Cleanup...");
      stopAutoRotate();
      if (HeroState.backgroundRefreshInterval) {
        clearInterval(HeroState.backgroundRefreshInterval);
        HeroState.backgroundRefreshInterval = null;
      }
      UI.disconnectHeroObserver();
    }

    // ==========================================
    // INIT ENTRY & LISTENERS
    // ==========================================

    window.addEventListener("hero-request-init", initializeTitles);

    // Event Bindings
    window.addEventListener("hero-start-rotation", startAutoRotate);
    window.addEventListener("hero-stop-rotation", stopAutoRotate);
    window.addEventListener("hero-banner-created", startAutoRotate);

    // Navigation Events
    window.addEventListener("hashchange", debouncedNavigation);
    window.addEventListener("popstate", debouncedNavigation);
    window.addEventListener("focus", debouncedNavigation);

    // Visibility API
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        stopAutoRotate();
      } else {
        startAutoRotate();
        debouncedNavigation();
      }
    });

    window.addEventListener("beforeunload", cleanupOnUnload);
    window.addEventListener("pagehide", cleanupOnUnload);

    // Execute Init
    UI.disconnectHeroObserver();
    setupHeroObserver();

    // Initial check
    handleNavigation();
  },
};
