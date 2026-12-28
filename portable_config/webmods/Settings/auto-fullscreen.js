/**
 * @name Auto Fullscreen
 * @description Automatically enter fullscreen on startup if enabled
 * @version 1.1.0
 * @author allecsc
 * @changelog v1.1.0 - Performance optimization: Added 50ms debounce to MutationObserver.
 */

(function () {
  "use strict";

  const CONFIG = {
    STORAGE_KEY: "stremio-auto-fullscreen",
    TARGET_ROUTE: "#/settings",
    OBSERVER_TIMEOUT_MS: 10000,
  };

  let state = {
    isEnabled: localStorage.getItem(CONFIG.STORAGE_KEY) === "true",
    observer: null,
    isInitialized: false,
    toggleContainer: null,
  };

  const FullscreenManager = {
    toggle() {
      state.isEnabled = !state.isEnabled;
      localStorage.setItem(CONFIG.STORAGE_KEY, state.isEnabled.toString());
      UIManager.updateVisualState();

      if (state.isEnabled) {
        this.enter();
      }
    },

    enter() {
      if (!document.fullscreenElement) {
        document.documentElement.requestFullscreen().catch((err) => {
          // Fallback for missing user gesture
          this.addFallbackListener();
        });
      }
    },

    addFallbackListener() {
      const onInteract = () => {
        if (state.isEnabled && !document.fullscreenElement) {
          document.documentElement.requestFullscreen().catch(() => {});
        }
        window.removeEventListener("click", onInteract);
        window.removeEventListener("keydown", onInteract);
      };
      window.addEventListener("click", onInteract);
      window.addEventListener("keydown", onInteract);
    },
  };

  const UIManager = {
    findLanguageLabel() {
      const labels = document.querySelectorAll(
        ".settings-content-lLXmk .option-name-container-exGMI > .label-FFamJ",
      );
      return Array.from(labels).find((el) =>
        ["UI Language", "Idioma da interface"].includes(el.textContent.trim()),
      );
    },

    createToggleOption(label, isChecked, onChange) {
      const container = document.createElement("div");
      container.className = "option-container-EGlcv auto-fullscreen-option";

      const nameContainer = document.createElement("div");
      nameContainer.className = "option-name-container-exGMI";

      const labelEl = document.createElement("div");
      labelEl.className = "label-FFamJ";
      labelEl.textContent = label;

      nameContainer.appendChild(labelEl);

      const toggleContainer = document.createElement("button");
      toggleContainer.type = "button";
      toggleContainer.setAttribute("role", "switch");
      toggleContainer.setAttribute("aria-label", label);
      toggleContainer.setAttribute("aria-checked", String(isChecked));
      toggleContainer.className = `option-input-container-NPgpT toggle-container-lZfHP button-container-zVLH6${
        isChecked ? " checked" : ""
      }`;

      const toggle = document.createElement("span");
      toggle.className = "toggle-toOWM";
      toggleContainer.appendChild(toggle);

      toggleContainer.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        onChange();
      });

      container.appendChild(nameContainer);
      container.appendChild(toggleContainer);
      return container;
    },

    updateVisualState() {
      if (!state.toggleContainer) return;

      const inputContainer = state.toggleContainer.querySelector(
        ".toggle-container-lZfHP",
      );
      if (inputContainer) {
        inputContainer.classList.toggle("checked", state.isEnabled);
        inputContainer.setAttribute("aria-checked", String(state.isEnabled));
      }
    },

    inject() {
      const language = this.findLanguageLabel();
      const uiLanguageOption = language?.closest(".option-container-EGlcv");
      if (!uiLanguageOption) return false;
      const group = uiLanguageOption.parentNode;
      const existing = group.querySelector(".auto-fullscreen-option");
      if (existing) {
        state.toggleContainer = existing;
        this.updateVisualState();
        return true;
      }

      const label = () => language.textContent.trim() === "Idioma da interface"
        ? "Iniciar em tela cheia"
        : "Auto Fullscreen";
      const newOption = this.createToggleOption(
        label(),
        state.isEnabled,
        () => FullscreenManager.toggle(),
      );

      state.toggleContainer = newOption;
      // The native app can translate the page in place.
      new MutationObserver(() => {
        newOption.querySelector(".label-FFamJ").textContent = label();
        newOption.querySelector("button").setAttribute("aria-label", label());
      }).observe(language, { childList: true, characterData: true, subtree: true });

      // Insert after UI Language (and potentially after OLED option)
      const oledOption = group.querySelector(".oled-theme-option");
      const target = oledOption || uiLanguageOption;

      target.parentNode.insertBefore(newOption, target.nextSibling);

      return true;
    },
  };

  const LifecycleManager = {
    init() {
      if (state.isInitialized) return;

      if (!window.location.hash.startsWith(CONFIG.TARGET_ROUTE)) return;

      state.isInitialized = true;

      if (!UIManager.inject()) {
        this.startObserver();
      }
    },

    startObserver() {
      if (state.observer) return;

      let debounceTimer = null;
      state.observer = new MutationObserver((mutations) => {
        if (debounceTimer) return;

        debounceTimer = setTimeout(() => {
          debounceTimer = null;
          if (state.isInitialized && UIManager.inject()) {
            this.stopObserver();
          }
        }, 50);
      });

      state.observer.observe(document.body, {
        childList: true,
        subtree: true,
      });

      setTimeout(() => this.stopObserver(), CONFIG.OBSERVER_TIMEOUT_MS);
    },

    stopObserver() {
      if (state.observer) {
        state.observer.disconnect();
        state.observer = null;
      }
    },

    cleanup() {
      this.stopObserver();
      state.isInitialized = false;
      state.toggleContainer = null;
    },
  };

  const GlobalLifecycle = {
    start() {
      if (state.isEnabled) {
        FullscreenManager.enter();
      }

      this.checkRoute();
      window.addEventListener("hashchange", () => this.checkRoute());

      // Storage listener for live reactivity (Wizard Support)
      window.addEventListener("storage", (e) => {
        if (e.key === CONFIG.STORAGE_KEY) {
          const newValue = e.newValue === "true";
          if (state.isEnabled !== newValue) {
            state.isEnabled = newValue;
            UIManager.updateVisualState();
            if (state.isEnabled) FullscreenManager.enter();
            console.log(
              "%c[Auto FS] Synced from storage change",
              "color: #00aaff;",
            );
          }
        }
      });
    },

    checkRoute() {
      const isSettings = window.location.hash.startsWith(CONFIG.TARGET_ROUTE);

      if (isSettings) {
        setTimeout(() => LifecycleManager.init(), 100);
      } else {
        if (state.isInitialized) {
          LifecycleManager.cleanup();
        }
      }
    },
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () =>
      GlobalLifecycle.start(),
    );
  } else {
    GlobalLifecycle.start();
  }
})();
