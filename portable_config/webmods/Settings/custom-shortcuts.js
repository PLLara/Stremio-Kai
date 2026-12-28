// Custom Shortcuts Plugin
// Replaces the default Player Shortcuts section with user-defined shortcuts
// v1.1.0 - Performance optimization: Added 50ms debounce to MutationObserver

(function () {
  "use strict";

  // Configuration
  const CONFIG = {
    TARGET_ROUTE: "#/settings",
    OBSERVER_TIMEOUT_MS: 10000,
  };

  // Define the custom shortcuts array
  // Entries with `type: "header"` render as visual section dividers.
  const customShortcuts = [
    // ─── KEYBOARD NAVIGATION ───────────────────────────────────────
    { type: "header", name: "Keyboard — Navigation", namePt: "Teclado — Navegação", icon: "keyboard" },
    {
      name: "Grid Navigation", namePt: "Navegar pelo catálogo",
      keys: ["↑", "/", "↓", "/", "←", "/", "→"],
    },
    {
      name: "Select", namePt: "Selecionar",
      keys: ["Enter"],
    },
    {
      name: "Layer Switch", namePt: "Alternar entre menu e catálogo",
      keys: ["Tab"],
      description:
        "Move between the navigation bar and the catalog.",
      descriptionPt: "Alterna entre a barra de navegação e o catálogo.",
    },
    {
      name: "Type to Search", namePt: "Digitar para buscar",
      keys: ["A–Z", "/", "Space"],
    },
    {
      name: "Toggle Hover Panel", namePt: "Mostrar ou ocultar prévias",
      keys: ["Caps Lock"],
      description: "Show or hide the metadata hover popup on catalog items.",
      descriptionPt: "Mostra ou oculta a ficha ao passar o ponteiro sobre um título.",
    },

    // ─── KEYBOARD PLAYER CONTROLS ──────────────────────────────────
    { type: "header", name: "Keyboard — Player Controls", namePt: "Teclado — Reprodução", icon: "keyboard" },
    {
      name: "Download torrent", namePt: "Baixar torrent",
      keys: ["Ctrl", "+", "D"],
      description: "Start, pause or resume a download in Videos / Stremio Kai.",
      descriptionPt: "Inicia, pausa ou retoma o download em Vídeos / Stremio Kai.",
    },
    {
      name: "Quick Exit", namePt: "Sair do app",
      keys: ["Q"],
      description: "Instantly closes the app while watching content.",
      descriptionPt: "Fecha o app durante a reprodução.",
    },
    {
      name: "Skip Intro", namePt: "Pular abertura",
      keys: ["Tab"],
      description: "Skips the current intro/outro when prompted.",
      descriptionPt: "Pula a abertura ou o encerramento quando o aviso aparece.",
    },
    {
      name: "Show Statistics", namePt: "Mostrar estatísticas",
      keys: ["T"],
      description: "Toggles the playback statistics overlay.",
      descriptionPt: "Mostra ou oculta os dados de reprodução.",
    },
    {
      name: "Cycle Audio Presets", namePt: "Alternar perfil de áudio",
      keys: ["`"],
      description: "Switch between Night Mode, Voice Clarity, and OFF modes.",
      descriptionPt: "Alterna entre modo noturno, voz clara e som sem processamento.",
    },
    { name: "Mute", namePt: "Silenciar", keys: ["M"] },
    {
      name: "Playback Speed Menu", namePt: "Velocidade de reprodução",
      keys: ["R"],
    },
    {
      name: "Subtitle Track Menu", namePt: "Menu de legendas",
      keys: ["S"],
    },
    {
      name: "Audio Track Menu", namePt: "Menu de áudio",
      keys: ["A"],
    },
    {
      name: "Episode List", namePt: "Lista de episódios",
      keys: ["I"],
    },
    {
      name: "Subtitle Delay", namePt: "Ajustar atraso da legenda",
      keys: ["Z", "/", "X"],
    },
    {
      name: "Show/Hide Subtitles", namePt: "Mostrar ou ocultar legendas",
      keys: ["V"],
    },
    {
      name: "Ultrawide Zoom In", namePt: "Zoom ultrawide",
      keys: ["U"],
      description: "Cycle between panscan 0.5, 1 and 0.",
      descriptionPt: "Alterna o ajuste de tela entre 0,5, 1 e 0.",
    },
    {
      name: "Anime4K: Optimized+", namePt: "Anime4K Optimized+",
      keys: ["F1"],
      description: "Efficient upscaling for lower-end hardware.",
      descriptionPt: "Aumenta a resolução em computadores menos potentes.",
    },
    {
      name: "Anime4K: Eye Candy (Fast)", namePt: "Anime4K Eye Candy (rápido)",
      keys: ["F2"],
      description: "Balanced upscaling for most systems.",
      descriptionPt: "Equilibra qualidade e desempenho.",
    },
    {
      name: "Anime4K: Eye Candy (HQ)", namePt: "Anime4K Eye Candy (alta qualidade)",
      keys: ["F3"],
      description: "High-quality upscaling for powerful GPUs.",
      descriptionPt: "Prioriza a qualidade em placas de vídeo potentes.",
    },
    {
      name: "Clear Anime4K", namePt: "Desativar Anime4K",
      keys: ["F4"],
      description: "Removes only Anime4K shaders.",
      descriptionPt: "Remove apenas os filtros do Anime4K.",
    },
    {
      name: "Reset All Shaders", namePt: "Desativar todos os filtros GLSL",
      keys: ["Ctrl", "+", "F4"],
      description: "Disables all active GLSL shaders.",
      descriptionPt: "Desliga todos os filtros GLSL ativos.",
    },
    {
      name: "Cycle Visual Profile", namePt: "Alternar modo de imagem",
      keys: ["F8"],
      description: "Switch between Kai (Cinematic), Vivid, and Original.",
      descriptionPt: "Alterna entre Kai, Vívido e Original.",
    },
    {
      name: "Toggle Auto ICC", namePt: "Alternar perfil ICC automático",
      keys: ["Ctrl", "+", "F8"],
      description: "Enables/disables automatic ICC profile correction.",
      descriptionPt: "Ativa ou desativa a correção automática de cor por ICC.",
    },
    {
      name: "Toggle Debanding", namePt: "Suavizar faixas de cor",
      keys: ["F6"],
      description: "Fixes color banding artifacts in gradients.",
      descriptionPt: "Suaviza as faixas visíveis em transições de cor.",
    },
    {
      name: "Adaptive Sharpen", namePt: "Nitidez adaptativa",
      keys: ["F11"],
      description: "Smart sharpening for softer content.",
      descriptionPt: "Realça detalhes em imagens pouco nítidas.",
    },
    {
      name: "Toggle Denoiser (Filter)", namePt: "Reduzir ruído com filtro",
      keys: ["F9"],
      description: "Hardware-based temporal+spatial denoising.",
      descriptionPt: "Usa o hardware para reduzir o ruído dentro e entre os quadros.",
    },
    {
      name: "Toggle Denoiser (Shader)", namePt: "Reduzir ruído com shader",
      keys: ["F10"],
      description: "Shader-based denoising (lighter).",
      descriptionPt: "Aplica uma redução de ruído mais leve.",
    },
    {
      name: "SVP Motion Smoothing", namePt: "Suavizar movimento com SVP",
      keys: ["F12"],
      description: "Enables high frame rate interpolation.",
      descriptionPt: "Cria quadros intermediários para suavizar o movimento.",
    },
    {
      name: "Deinterlace", namePt: "Desentrelaçar vídeo",
      keys: ["F7"],
      description: "Fixes combing artifacts in older content.",
      descriptionPt: "Corrige as linhas horizontais de vídeos entrelaçados.",
    },
    {
      name: "Deinterlace + SVP", namePt: "Desentrelaçar e usar SVP",
      keys: ["Ctrl", "+", "F12"],
      description: "Combined processing for interlaced content.",
      descriptionPt: "Combina desentrelaçamento e suavização de movimento.",
    },

    // ─── GAMEPAD NAVIGATION ────────────────────────────────────────
    { type: "header", name: "Gamepad — Navigation", namePt: "Controle — Navegação", icon: "gamepad" },
    {
      name: "Navigate the catalog and menus", namePt: "Navegar pelo catálogo e menus",
      keys: ["L-Stick", "/", "D-Pad"],
    },
    {
      name: "Select", namePt: "Selecionar",
      keys: ["A", "/", "✕"],
    },
    {
      name: "Back", namePt: "Voltar",
      keys: ["B", "/", "◯"],
    },
    {
      name: "Return to Board", namePt: "Voltar ao início",
      keys: ["Y", "/", "⃤"],
    },
    {
      name: "Layer Switch", namePt: "Alternar entre menu e catálogo",
      keys: ["X", "/", "☐"],
      description:
        "Move between the navigation bar and the catalog.",
      descriptionPt: "Alterna entre a barra de navegação e o catálogo.",
    },
    {
      name: "Cycle Pages", namePt: "Alternar páginas",
      keys: ["L1", "/", "R1"],
      description:
        "Cycle through the 6 main pages (Board → Discover → Library → …).",
      descriptionPt: "Percorre as seis páginas principais, como Painel, Descubra e Biblioteca.",
    },

    // ─── GAMEPAD PLAYER CONTROLS ───────────────────────────────────
    { type: "header", name: "Gamepad — Player Controls", namePt: "Controle — Reprodução", icon: "gamepad" },
    {
      name: "Seek / Volume", namePt: "Avançar, voltar ou ajustar o volume",
      keys: ["L-Stick", "/", "D-Pad"],
    },
    {
      name: "Play / Pause", namePt: "Reproduzir ou pausar",
      keys: ["A", "/", "✕"],
    },
    {
      name: "Skip Intro", namePt: "Pular abertura",
      keys: ["X", "/", "☐"],
    },
    {
      name: "Next Episode", namePt: "Próximo episódio",
      keys: ["Start"],
    },
    {
      name: "Subtitle Track Menu", namePt: "Menu de legendas",
      keys: ["L3"],
      description: "Press left stick.",
      descriptionPt: "Pressione o analógico esquerdo.",
    },
    {
      name: "Audio Track Menu", namePt: "Menu de áudio",
      keys: ["R3"],
      description: "Press right stick.",
      descriptionPt: "Pressione o analógico direito.",
    },
  ];

  // State
  let state = {
    shortcutsReplaced: false,
    observer: null,
    isInitialized: false,
  };

  const DOMManipulator = {
    replaceShortcuts() {
      if (state.shortcutsReplaced) return true;

      // The native "Atalhos" section is separate from "Player Shortcuts".
      const settings = document.querySelector(".settings-content-lLXmk");
      if (!settings) return false;
      if (settings.querySelector(".kai-shortcut-section")) return true;
      const shortcutNames = ["Player Shortcuts", "Atalhos do player", "Atalhos do reprodutor"];
      const sectionTitle = Array.from(settings.querySelectorAll(".section-title-Nt71Z"))
        .find((title) => shortcutNames.includes(title.firstChild?.textContent.trim()));
      const section = sectionTitle?.closest(".section-container-twzKQ");
      const language = Array.from(settings.querySelectorAll(".option-name-container-exGMI > .label-FFamJ"))
        .find((el) => ["UI Language", "Idioma da interface"].includes(el.textContent.trim()));
      if (!section) return false;
      const menuButton = Array.from(settings.querySelectorAll(".side-menu-button-vbkJ1"))
        .find((btn) => shortcutNames.includes(btn.textContent.trim()));
      const localized = [];
      function addText(element, english, portuguese) {
        const text = document.createTextNode("");
        element.appendChild(text);
        localized.push((pt) => { text.data = pt ? portuguese : english; });
      }

      // 4. Hide Original Link (Requested by user)
      const linkContainer = sectionTitle.querySelector(".link-container-ERYsD");
      if (linkContainer) {
        linkContainer.style.display = "none";
      }

      // 5. Clear Old Options
      const existingOptions = section.querySelectorAll(
        ".option-container-EGlcv:not(.link-container-ERYsD)",
      );
      existingOptions.forEach((option) => option.remove());

      // 6. Inject New Shortcuts
      // SVG icons indexed by shortcut category
      const ICONS = {
        keyboard: `<svg width="100%" height="100%" xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960" fill="currentColor"><path d="M160-200q-33 0-56.5-23.5T80-280v-400q0-33 23.5-56.5T160-760h640q33 0 56.5 23.5T880-680v400q0 33-23.5 56.5T800-200H160Zm0-80h640v-400H160v400Zm160-40h320v-80H320v80ZM200-440h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80ZM200-560h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80Zm120 0h80v-80h-80v80ZM160-280v-400 400Z"></path></svg>`,
        gamepad: `<div class="rounded-xl flex-1 bg-surface text-[#183254] border px-20 py-10 flex items-center justify-center"><div class="w-[160px] h-[160px] md:h-[300px] flex items-center"><svg width="100%" height="100%" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="10" y1="11" y2="11"></line><line x1="8" x2="8" y1="9" y2="13"></line><line x1="15" x2="15.01" y1="12" y2="12"></line><line x1="18" x2="18.01" y1="10" y2="10"></line><path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z"></path></svg></div></div>`,
      };

      customShortcuts.forEach((shortcut) => {
        // Section header entries — use the native section-category-container-EOuS0 structure
        if (shortcut.type === "header") {
          const headerDiv = document.createElement("div");
          headerDiv.className =
            "section-category-container-EOuS0 kai-shortcut-section";

          // SVG icon wrapper (matches native size/style)
          const iconContainer = document.createElement("span");
          iconContainer.className = "icon-REQkK";
          iconContainer.style.cssText = "viewBox:0 0 512 512;";
          if (shortcut.icon && ICONS[shortcut.icon]) {
            iconContainer.innerHTML = ICONS[shortcut.icon];
          }

          const headerLabel = document.createElement("div");
          headerLabel.className = "label-FFamJ";
          addText(headerLabel, shortcut.name, shortcut.namePt);

          headerDiv.appendChild(iconContainer);
          headerDiv.appendChild(headerLabel);
          section.appendChild(headerDiv);
          return;
        }

        const optionDiv = document.createElement("div");
        optionDiv.className = "option-container-EGlcv";

        // Name
        const nameContainer = document.createElement("div");
        nameContainer.className = "option-name-container-exGMI";

        const nameLabel = document.createElement("div");
        nameLabel.className = "label-FFamJ";
        addText(nameLabel, shortcut.name, shortcut.namePt);

        if (shortcut.description) {
          const descLabel = document.createElement("div");
          descLabel.className = "label-FFamJ";
          descLabel.style.color = "rgba(191, 191, 191, 0.5)";
          descLabel.style.display = "block";
          descLabel.style.whiteSpace = "normal";
          descLabel.style.wordWrap = "break-word";
          descLabel.style.lineHeight = "1.4";
          descLabel.style.marginTop = "0.25rem";
          addText(descLabel, shortcut.description, shortcut.descriptionPt);
          nameLabel.appendChild(descLabel);
        }

        nameContainer.appendChild(nameLabel);
        optionDiv.appendChild(nameContainer);

        // Keys
        const shortcutContainer = document.createElement("div");
        shortcutContainer.className =
          "option-input-container-NPgpT shortcut-container-ZSm5O";

        shortcut.keys.forEach((key) => {
          if (key === "+") {
            const plusDiv = document.createElement("div");
            plusDiv.className = "label-FFamJ";
            plusDiv.textContent = "+";
            shortcutContainer.appendChild(plusDiv);
          } else if (key === "/") {
            // Render as 'or' separator (alternative inputs, not a combo)
            const orDiv = document.createElement("div");
            orDiv.className = "label-FFamJ";
            addText(orDiv, "or", "ou");
            orDiv.style.opacity = "0.55";
            orDiv.style.fontSize = "0.8em";
            shortcutContainer.appendChild(orDiv);
          } else {
            const kbd = document.createElement("kbd");
            if (key === "Space") addText(kbd, key, "Espaço");
            else kbd.textContent = key;
            shortcutContainer.appendChild(kbd);
          }
        });

        optionDiv.appendChild(shortcutContainer);
        section.appendChild(optionDiv);
      });

      function updateLabels() {
        const pt = language?.textContent.trim() === "Idioma da interface";
        const label = pt ? "Atalhos do Kai" : "Kai Shortcuts";
        if (menuButton) menuButton.textContent = label;
        sectionTitle.firstChild.textContent = label;
        localized.forEach((update) => update(pt));
      }
      updateLabels();
      if (language) new MutationObserver(updateLabels).observe(language, {
        childList: true, characterData: true, subtree: true,
      });
      state.shortcutsReplaced = true;
      console.log("%c[Kai Shortcuts] Applied successfully", "color: #00ff00;");
      return true;
    },
  };

  const LifecycleManager = {
    init() {
      if (state.isInitialized) return;

      // Route Check
      if (!window.location.hash.startsWith(CONFIG.TARGET_ROUTE)) return;

      state.isInitialized = true;
      console.log("%c[Kai Shortcuts] Init (Settings Page)", "color: #00aaff;");

      // Try immediate replacement
      if (!DOMManipulator.replaceShortcuts()) {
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
          if (state.isInitialized && DOMManipulator.replaceShortcuts()) {
            this.stopObserver();
          }
        }, 50);
      });

      state.observer.observe(document.body, {
        childList: true,
        subtree: true,
      });

      // Safety timeout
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
      state.shortcutsReplaced = false;
      state.isInitialized = false;
      console.log(
        "%c[Kai Shortcuts] Cleanup (Left Settings)",
        "color: #ff9900;",
      );
    },
  };

  const GlobalLifecycle = {
    start() {
      this.checkRoute();
      window.addEventListener("hashchange", () => this.checkRoute());
    },

    checkRoute() {
      const isSettings = window.location.hash.startsWith(CONFIG.TARGET_ROUTE);

      if (isSettings) {
        // Small delay to allow DOM to clear/render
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
