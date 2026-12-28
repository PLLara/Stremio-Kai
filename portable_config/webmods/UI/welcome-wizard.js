/**
 * @name Stremio Kai Welcome Wizard
 * @description A premium multi-step onboarding flow for Stremio Kai.
 * @version 1.1.1
 * @author allecsc
 * @changelog v1.1.1 - Cleaned up code structure, moved large data arrays to bottom.
 */

(function () {
  "use strict";

  if (window.KaiWelcomeWizard?.initialized) return;
  window.KaiWelcomeWizard = {
    initialized: true,
    showDonationPrompt: null, // Will be assigned by WizardManager
  };

  const CONFIG = {
    FLAG_KEY: "stremio-kai-welcomed",
    LOGIN_URL: "#/intro?form=login",
    STORAGE_KEYS: {
      oled: "stremio-oled-theme-enabled",
      fullscreen: "stremio-auto-fullscreen",
      hdr: "kai-hdr-passthrough",
      anime4k: "kai-anime4k-preset",
      svp: "kai-svp-enabled",
      color: "kai-color-profile",
      icc: "kai-icc-profile",
      language: "kai-pref-language",
    },
    // Full ISO-639-1 list - Populated at bottom of file
    LANGUAGES: [],
  };

  let state = {
    currentStep: 0,
    totalSteps: 6,
    dom: {},
    heroBannerModified: false,
    cacheClearNeeded: false,
  };

  const WizardManager = {
    init() {
      if (localStorage.getItem(CONFIG.FLAG_KEY)) return;
      this.createUI();
      this.show();
    },

    /**
     * Shows a standalone donation prompt recycling the Wizard UI container.
     * @param {Object} callbacks - { onSupport, onSnooze, onDismiss }
     */
    showDonationPrompt(callbacks) {
      // Ensure UI container exists
      if (!state.dom.overlay) {
        this.createUI(true); // true = hidden initially
      }

      // Override content with Donation Card
      state.dom.overlay.innerHTML = `
            <div class="kai-wizard-card" style="max-width: 500px;">
                <div class="kai-wizard-header">
                     <div class="kai-wizard-title" id="kz-title" style="margin-top: 1rem;">Gostando do Kai?</div>
                </div>

                <div class="kai-wizard-content" style="min-height: auto; padding-bottom: 0;">
                    <div style="text-align: center; padding: 0 1rem; overflow: visible;">
                        <p style="color: var(--kai-wiz-text); font-size: 1.05rem; font-weight: 500; margin: 1rem 0 2rem; line-height: 1.5; text-wrap: balance;">
                          O projeto original é mantido de forma independente.<br><br>
                          Uma contribuição ajuda a manter o desenvolvimento.
                        </p>
                        
                        <button id="kz-donate-now" class="kai-wizard-btn" 
                            style="width: 100%; margin: 1.5rem 0 1rem; background: var(--kai-accent); font-weight: 700; transform: scale(1.02);">
                            Apoiar o projeto original
                        </button>

                        <div style="display: flex; justify-content: space-between; margin-top: 0.5rem; margin-bottom: 1.5rem;">
                             <button id="kz-snooze" style="background: none; border: none; color: rgba(255,255,255,0.7); cursor: pointer; font-size: 0.9rem; font-weight: 500;">
                                Lembrar depois
                             </button>
                             <button id="kz-dismiss" style="background: none; border: none; color: rgba(255,255,255,0.6); cursor: pointer; font-size: 0.9rem;">
                                Agora não
                             </button>
                        </div>
                    </div>
                </div>
            </div>
        `;

      // Bind Interactions
      // Implicit Actions (Click Outside / ESC) -> Snooze
      const triggerSnooze = () => {
        callbacks.onSnooze();
        this.hide();
      };

      const overlay = state.dom.overlay;

      // Click Outside
      state.clickHandler = (e) => {
        if (e.target === overlay) triggerSnooze();
      };
      overlay.addEventListener("click", state.clickHandler);

      // ESC Key
      state.escHandler = (e) => {
        if (e.key === "Escape") triggerSnooze();
      };
      document.addEventListener("keydown", state.escHandler);

      // Explicit Buttons
      overlay.querySelector("#kz-donate-now").onclick = () => {
        callbacks.onSupport();
        this.hide();
      };
      overlay.querySelector("#kz-snooze").onclick = () => {
        callbacks.onSnooze();
        this.hide();
      };
      overlay.querySelector("#kz-dismiss").onclick = () => {
        callbacks.onDismiss();
        this.hide();
      };

      // Show
      this.show();
    },

    createUI(hidden = false) {
      const overlay = document.createElement("div");
      overlay.className = "kai-wizard-overlay";
      overlay.id = "kai-wizard-overlay";
      overlay.setAttribute("role", "dialog");
      overlay.setAttribute("aria-modal", "true");
      overlay.setAttribute("aria-labelledby", "kz-title");
      overlay.addEventListener("keydown", (event) => {
        if (event.key !== "Tab") return;
        const controls = [...overlay.querySelectorAll("button, input, select, a[href]")]
          .filter((el) => !el.disabled && el.getClientRects().length && getComputedStyle(el).visibility === "visible");
        const first = controls[0], last = controls.at(-1);
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      });

      overlay.innerHTML = `
                <div class="kai-wizard-card">
                    <div class="kai-wizard-header">
                        <span class="kai-wizard-logo" aria-hidden="true" style="display:inline-block;content:var(--kai-mark)"></span>
                        <div class="kai-wizard-title" id="kz-title" aria-live="polite">Boas-vindas ao Kai</div>
                        <div class="kai-wizard-subtitle" id="kz-sub">Seu cinema em casa.</div>
                        <div class="kai-wizard-opt-desc" id="kz-desc" style="display: none; margin-top: 0.25rem; font-size: 0.9em; opacity: 0.7; text-align: center;">(Opcional)</div>
                    </div>

                    <div class="kai-wizard-content">
                        <!-- Step 1: Welcome -->
                        <div class="kai-wizard-step active" data-step="0">
                            <p style="text-align:center; color:var(--kai-wiz-text); line-height:1.55; max-width:38ch; margin:1.5rem auto">
                                Escolha um filme para assistir agora ou use <strong>Baixar</strong> no player de torrents para ver depois.
                            </p>
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Stremio em português do Brasil</div>
                                    <div class="kai-wizard-opt-desc">Deixe desligado para manter o idioma atual.</div>
                                </div>
                                <button type="button" id="kz-locale" role="switch" class="kai-wizard-toggle" aria-checked="false"></button>
                            </div>
                        </div>

                        <!-- Step 2: UI & Theme -->
                        <div class="kai-wizard-step" data-step="1">
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Tela cheia</div>
                                    <div class="kai-wizard-opt-desc">Abrir em tela cheia ao iniciar.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle" data-key="fullscreen"></button>
                            </div>
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Destaques</div>
                                    <div class="kai-wizard-opt-desc">Mostrar filmes e séries em destaque no início.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle" data-key="herobanner"></button>
                            </div>
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Tema OLED</div>
                                    <div class="kai-wizard-opt-desc">Usar fundo preto em telas OLED.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle" data-key="oled"></button>
                            </div>                            
                        </div>

                        <!-- Step 3: Visual Setup -->
                        <div class="kai-wizard-step" data-step="2">
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Modo de imagem</div>
                                    <div class="kai-wizard-opt-desc">Escolha o perfil de cor da imagem.</div>
                                </div>
                                <select class="kai-wizard-select" data-key="color">
                                    <option value="original">Original (Neutro)</option>
                                    <option value="kai" selected>Kai (Padrão)</option>
                                    <option value="vivid">Vívido (Alto contraste)</option>
                                </select>
                            </div>

                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Perfil de cor do monitor</div>
                                    <div class="kai-wizard-opt-desc">Use a calibração de cores instalada para este monitor.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle" data-key="icc"></button>
                            </div>

                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">HDR Passthrough</div>
                                    <div class="kai-wizard-opt-desc">Enviar o sinal HDR diretamente para a tela.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle" data-key="hdr"></button>
                            </div>
                            <div class="kai-wizard-note">
                                <svg viewBox="0 0 24 24" fill="none" style="width: 1.25rem; height: 1.25rem; stroke: currentColor; flex-shrink: 0;"><path d="M12 15H12.01M12 12V9M4.98207 19H19.0179C20.5615 19 21.5233 17.3256 20.7455 15.9923L13.7276 3.96153C12.9558 2.63852 11.0442 2.63852 10.2724 3.96153L3.25452 15.9923C2.47675 17.3256 3.43849 19 4.98207 19Z" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>
                                <span>Ative apenas se a tela for compatível com HDR.</span>
                            </div>
                        </div>

                        <!-- Step 4: Anime Enhancements -->
                        <div class="kai-wizard-step" data-step="3">
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Ampliação Anime4K</div>
                                    <div class="kai-wizard-opt-desc">Aprimorar a resolução durante a reprodução.</div>
                                </div>
                                <select class="kai-wizard-select" data-key="anime4k">
                                    <option value="none">Desativado</option>
                                    <option value="optimized" selected>Optimized+ (Padrão)</option>
                                    <option value="fast">Eye Candy (Fast)</option>
                                    <option value="hq">Eye Candy (HQ)</option>
                                </select>
                            </div>
                            <div class="kai-wizard-option">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Interpolação de quadros</div>
                                    <div class="kai-wizard-opt-desc">Gerar quadros extras com o SVP para suavizar o movimento.</div>
                                </div>
                                <button type="button" role="switch" class="kai-wizard-toggle active" data-key="svp"></button>
                            </div>
                        </div>

                         <!-- Step 5: Enhanced Metadata (Optional) -->
                        <div class="kai-wizard-step" data-step="4">
                             <!-- Language Selector -->
                             <div class="kai-wizard-option" style="margin-bottom: 2rem;">
                                <div class="kai-wizard-opt-info">
                                    <div class="kai-wizard-opt-title">Idioma do catálogo</div>
                                    <div class="kai-wizard-opt-desc">Idioma das sinopses e dos logotipos.</div>
                                </div>
                                <select class="kai-wizard-select" data-key="language" id="kai-language-select">
                                    <!-- Populated by JS -->
                                </select>
                            </div>

                             <!-- TMDB -->
                             <div class="kai-wizard-input-group">
                                <div class="kai-wizard-input-label">
                                    Chave de API do TMDB
                                </div>
                                <div class="kai-wizard-input-wrapper">
                                    <input type="password" class="kai-wizard-input" data-provider="tmdb" placeholder="Chave do TMDB">
                                    <div class="kai-wizard-status"></div>
                                </div>
                                <div class="kai-wizard-hint">
                                    Obtenha sua chave em <a href="https://www.themoviedb.org/settings/api" target="_blank">themoviedb.org</a>
                                </div>
                             </div>

                             <!-- MDBList -->
                             <div class="kai-wizard-input-group">
                                <div class="kai-wizard-input-label">
                                    Chave de API do MDBList
                                </div>
                                <div class="kai-wizard-input-wrapper">
                                    <input type="password" class="kai-wizard-input" data-provider="mdblist" placeholder="Chave do MDBList">
                                    <div class="kai-wizard-status"></div>
                                </div>
                                <div class="kai-wizard-hint">
                                    Obtenha sua chave em <a href="https://mdblist.com/preferences/" target="_blank">mdblist.com</a>
                                </div>
                             </div>
                        </div>

                        <!-- Step 6: Finish -->
                        <div class="kai-wizard-step" data-step="5">
                            <div style="text-align: center;">
                                <p style="color:var(--kai-wiz-subtext); line-height:1.55;">Para concluir um download, mantenha o Kai aberto. Encontre seus filmes no botão <strong>Assistir offline</strong> da barra superior ou no atalho de mesmo nome na pasta do Kai.</p>
                                <div style="display: flex; justify-content: center; align-items: center; margin-top: 1rem;">
                                    <a href="#" class="kai-wizard-donation" id="kz-donate" style="margin: 0; display: inline-flex; align-items: center; padding-bottom: 0;">
                                        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" class="kai-wizard-icon kai-wizard-icon-heart" style="width: 18px; height: 18px; margin: 0 6px;">
                                            <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78L12 21.23l8.84-8.84a5.5 5.5 0 0 0 0-7.78z"/>
                                        </svg>
                                        Apoiar o projeto original
                                    </a>
                                    <span style="margin: 0 0.8rem; color: var(--kai-wiz-subtext); line-height: 1;">•</span>
                                    <a href="https://github.com/allecsc/Stremio-Kai" target="_blank" class="kai-wizard-donation" style="margin: 0; display: inline-flex; align-items: center; padding-bottom: 0;">
                                        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" class="kai-wizard-icon kai-wizard-icon-star" style="width: 18px; height: 18px; margin-right: 6px;">
                                            <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>
                                        </svg>
                                        Projeto original no GitHub
                                    </a>
                                </div>
                            </div>
                        </div>
                    </div>

                    <div class="kai-wizard-footer">
                        <div class="kai-wizard-dots">
                            <div class="kai-wizard-dot active"></div>
                            <div class="kai-wizard-dot"></div>
                            <div class="kai-wizard-dot"></div>
                            <div class="kai-wizard-dot"></div>
                            <div class="kai-wizard-dot"></div>
                            <div class="kai-wizard-dot"></div>
                        </div>
                        <div class="kai-wizard-btns">
                            <button class="kai-wizard-btn kai-wizard-btn-back" id="kz-defaults">Explorar agora</button>
                            <button class="kai-wizard-btn kai-wizard-btn-back" id="kz-back" style="display:none">Voltar</button>
                            <button class="kai-wizard-btn kai-wizard-btn-next" id="kz-next">Personalizar</button>
                        </div>
                    </div>
                </div>
            `;

      document.body.appendChild(overlay);
      state.dom.overlay = overlay;
      state.dom.steps = overlay.querySelectorAll(".kai-wizard-step");
      state.dom.dots = overlay.querySelectorAll(".kai-wizard-dot");
      state.dom.btnNext = overlay.querySelector("#kz-next");
      state.dom.btnBack = overlay.querySelector("#kz-back");
      state.dom.title = overlay.querySelector("#kz-title");
      state.dom.subtitle = overlay.querySelector("#kz-sub");

      this.bindEvents();
      this.updateStep();
    },

    bindEvents() {
      state.dom.overlay.querySelector("#kz-defaults").onclick = () => this.finish("#/");
      for (const field of state.dom.overlay.querySelectorAll("button[role=switch], select, input")) {
        const label = field.closest(".kai-wizard-option, .kai-wizard-input-group")
          ?.querySelector(".kai-wizard-opt-title, .kai-wizard-input-label");
        if (label) field.setAttribute("aria-label", label.textContent.trim());
      }
      state.dom.btnNext.onclick = () => this.nextStep();
      state.dom.btnBack.onclick = () => this.prevStep();

      const donateLink = state.dom.overlay.querySelector("#kz-donate");
      if (donateLink) {
        donateLink.onclick = (e) => {
          e.preventDefault();
          window.open("https://revolut.me/altcelalalt", "_blank");
        };
      }

      // Toggle handlers
      state.dom.overlay
        .querySelectorAll(".kai-wizard-toggle")
        .forEach((toggle) => {
          const keyName = toggle.dataset.key;

          if (toggle.id === "kz-locale") {
            toggle.onclick = () => {
              toggle.setAttribute("aria-checked", String(toggle.classList.toggle("active")));
            };
            return;
          }
          // Special handling for Hero Banner
          if (keyName === "herobanner") {
            const mIdx = localStorage.getItem("hero-movie-source-index");
            const sIdx = localStorage.getItem("hero-series-source-index");
            // Enabled if either is not explicitly disabled (0)
            const isEnabled = mIdx !== "0" || sIdx !== "0";

            toggle.classList.toggle("active", isEnabled);
            toggle.setAttribute("aria-checked", String(isEnabled));

            toggle.onclick = () => {
              const active = toggle.classList.toggle("active");
              toggle.setAttribute("aria-checked", String(active));
              // Set both to 1 (default) or 0 (disabled)
              const val = active ? "1" : "0";
              localStorage.setItem("hero-movie-source-index", val);
              localStorage.setItem("hero-series-source-index", val);
              state.heroBannerModified = true;
            };
            return;
          }

          const storageKey = CONFIG.STORAGE_KEYS[keyName];

          const saved = localStorage.getItem(storageKey);
          const isEnabled = saved === null ? toggle.classList.contains("active") : saved === "true";
          toggle.classList.toggle("active", isEnabled);
          toggle.setAttribute("aria-checked", String(isEnabled));

          toggle.onclick = () => {
            const active = toggle.classList.toggle("active");
            toggle.setAttribute("aria-checked", String(active));
            localStorage.setItem(storageKey, active.toString());
            this.notifyStorage(storageKey, active.toString());
          };
        });

      // Select handlers (Restored)
      state.dom.overlay
        .querySelectorAll(".kai-wizard-select")
        .forEach((select) => {
          const keyName = select.dataset.key;
          const storageKey = CONFIG.STORAGE_KEYS[keyName];

          // Populate Language Dropdown if handling language
          if (keyName === "language") {
            CONFIG.LANGUAGES.forEach((lang) => {
              const opt = document.createElement("option");
              opt.value = lang.code;
              opt.textContent = lang.label;
              if (lang.code === "en") opt.selected = true;
              select.appendChild(opt);
            });
          }

          // Init value (Handle quoted JSON string for language)
          const savedRaw = localStorage.getItem(storageKey);
          if (savedRaw) {
            let val = savedRaw;
            if (keyName === "language") {
              // Remove quotes if present
              val = savedRaw.replace(/^"|"$/g, "");
            }
            select.value = val;
          }

          select.onchange = () => {
            let val = select.value;
            // Language needs to be JSON stringified to match preferences.js format
            if (keyName === "language") {
              val = JSON.stringify(val);
              state.cacheClearNeeded = true;
            }

            localStorage.setItem(storageKey, val);
            this.notifyStorage(storageKey, val);
          };
        });

      // Mark cache clear if API keys change
      state.dom.overlay
        .querySelectorAll(".kai-wizard-input")
        .forEach((input) => {
          input.addEventListener("change", () => {
            state.cacheClearNeeded = true;
          });
        });

      // API Key Validation Logic
      state.dom.overlay
        .querySelectorAll(".kai-wizard-input")
        .forEach((input) => {
          const provider = input.dataset.provider;
          const statusEl = input.nextElementSibling; // .kai-wizard-status
          let timeout;

          // Init value check
          if (window.MetadataModules?.apiKeys) {
            const key = window.MetadataModules.apiKeys.getKey(provider);
            if (key) {
              input.value = key;
              statusEl.innerHTML =
                '<span class="kai-wizard-status-icon status-valid">✓</span>';
            }
          }

          input.addEventListener("input", () => {
            const val = input.value.trim();
            statusEl.innerHTML = ""; // Clear status

            if (timeout) clearTimeout(timeout);

            if (!val) {
              // Cleared
              if (window.MetadataModules?.apiKeys) {
                window.MetadataModules.apiKeys.clearKey(provider);
              }
              return;
            }

            statusEl.innerHTML =
              '<span class="kai-wizard-status-icon status-loading">⏳</span>';

            timeout = setTimeout(async () => {
              if (!window.MetadataModules?.apiKeys) {
                statusEl.innerHTML =
                  '<span class="kai-wizard-status-icon status-invalid">?</span>';
                return;
              }

              const result = await window.MetadataModules.apiKeys.validateKey(
                provider,
                val,
              );

              if (input.value.trim() !== val || !input.isConnected) return;
              if (result.valid) {
                window.MetadataModules.apiKeys.setKey(provider, val);
                statusEl.innerHTML =
                  '<span class="kai-wizard-status-icon status-valid">✓</span>';
              } else {
                statusEl.innerHTML =
                  '<span class="kai-wizard-status-icon status-invalid">✗</span>';
                // Optional: Show error tooltip?
              }
            }, 800);
          });
        });
    },

    notifyStorage(key, value) {
      window.dispatchEvent(
        new StorageEvent("storage", {
          key: key,
          newValue: value,
        }),
      );
    },

    show() {
      state.previousFocus = document.activeElement;
      const overlay = state.dom.overlay;
      if (!overlay.isConnected) document.body.appendChild(overlay);
      requestAnimationFrame(() => {
        overlay.classList.add("visible");
        overlay.querySelector("#kz-defaults, #kz-snooze")?.focus();
      });
    },

    hide() {
      state.dom.overlay.classList.remove("visible");

      // Cleanup Event Listeners if attached (Donation Mode)
      if (state.clickHandler) {
        state.dom.overlay.removeEventListener("click", state.clickHandler);
        state.clickHandler = null;
      }
      if (state.escHandler) {
        document.removeEventListener("keydown", state.escHandler);
        state.escHandler = null;
      }

      localStorage.setItem(CONFIG.FLAG_KEY, "true");
      const overlay = state.dom.overlay;
      overlay.inert = true;
      state.previousFocus?.focus();
      setTimeout(() => overlay.remove(), 250);
      state.dom.overlay = null;
    },

    updateStep() {
      state.dom.steps.forEach((s, idx) =>
        s.classList.toggle("active", idx === state.currentStep),
      );
      state.dom.dots.forEach((d, idx) =>
        d.classList.toggle("active", idx === state.currentStep),
      );

      state.dom.btnBack.style.display = state.currentStep === 0 ? "none" : "";
      state.dom.overlay.querySelector("#kz-defaults").style.display = state.currentStep === 0 ? "" : "none";
      if (state.dom.overlay.classList.contains("visible")) {
        const step = state.dom.steps[state.currentStep];
        (step.querySelector("button, select, input") || state.dom.btnNext).focus();
      }

      if (state.currentStep === 0) {
        state.dom.title.textContent = "Boas-vindas ao Kai";
        state.dom.subtitle.textContent =
          "Seu cinema em casa.";
        state.dom.btnNext.textContent = "Personalizar";
      } else if (state.currentStep === state.totalSteps - 1) {
        state.dom.title.textContent = "Tudo pronto";
        state.dom.subtitle.textContent = "Entre na sua conta para acessar a biblioteca.";
        state.dom.btnNext.textContent = "Entrar no Stremio";
      } else {
        state.dom.title.textContent = this.getStepTitle(state.currentStep);
        state.dom.subtitle.textContent = this.getStepSubtitle(
          state.currentStep,
        );
        state.dom.btnNext.textContent = "Avançar";
      }

      // Optional flag logic
      const descEl = state.dom.overlay.querySelector("#kz-desc");
      if (descEl) {
        descEl.style.display = state.currentStep === 4 ? "block" : "none";
      }
    },

    getStepTitle(step) {
      switch (step) {
        case 1:
          return "Tela inicial";
        case 2:
          return "Imagem";
        case 3:
          return "Anime";
        case 4:
          return "Informações do catálogo";
        default:
          return "Onboarding";
      }
    },

    getStepSubtitle(step) {
      switch (step) {
        case 1:
          return "Escolha como o Kai deve abrir.";
        case 2:
          return "Ajuste as cores e o HDR para sua tela.";
        case 3:
          return "Escolha como reproduzir animações.";
        case 4:
          return "As chaves são opcionais e habilitam fontes extras de avaliações.";
        default:
          return "The ultimate Stremio experience.";
      }
    },

    nextStep() {
      if (state.currentStep < state.totalSteps - 1) {
        state.currentStep++;
        this.updateStep();
      } else {
        this.finish();
      }
    },

    async finish(destination = CONFIG.LOGIN_URL) {
      const { overlay } = state.dom;
      if (!overlay || overlay.ariaBusy === "true") return;
      const locale = overlay.querySelector("#kz-locale");
      if (locale.getAttribute("aria-checked") === "true") {
        overlay.ariaBusy = "true";
        let timer;
        try {
          // Use the same update as Stremio's language picker, only on explicit opt-in.
          const transport = window.services?.core?.transport;
          const ctx = await Promise.race([
            transport?.getState("ctx"),
            new Promise(resolve => { timer = setTimeout(resolve, 2500); }),
          ]);
          const settings = ctx?.profile?.settings;
          if (!settings?.interfaceLanguage) throw new Error("Stremio still loading");
          if (settings.interfaceLanguage !== "pt-BR") {
            await transport.dispatch({
              action: "Ctx",
              args: { action: "UpdateSettings", args: { ...settings, interfaceLanguage: "pt-BR" } },
            });
          }
        } catch {
          state.currentStep = 0;
          this.updateStep();
          state.dom.subtitle.textContent =
            "O idioma não mudou. Tente de novo ou desative a opção para continuar.";
          locale.focus();
          return;
        } finally {
          clearTimeout(timer);
          overlay.ariaBusy = "false";
        }
      }
      window.location.hash = destination;

      // Finalize: Clear Caches and Reload if needed
      if (state.heroBannerModified || state.cacheClearNeeded) {
        localStorage.setItem(CONFIG.FLAG_KEY, "true");

        // Smart Cache Clearing
        try {
          console.log("[Wizard] Clearing caches for fresh start...");

          // 1. Clear IndexedDB
          const dbReq = indexedDB.deleteDatabase("MetadataDB");
          dbReq.onsuccess = () => console.log("[Wizard] MetadataDB deleted");
          dbReq.onerror = () =>
            console.warn("[Wizard] Failed to delete MetadataDB");

          // 2. Clear Hero Banner Cache
          const keys = [
            "heroMovieTitlesCache",
            "heroAnimeTitlesCache",
            "heroGlobalTimestamp",
          ];
          keys.forEach((k) => localStorage.removeItem(k));
        } catch (e) {
          console.warn("[Wizard] Cache clear error:", e);
        }

        setTimeout(() => location.reload(), 200);
      } else {
        this.hide();
      }
    },

    prevStep() {
      if (state.currentStep > 0) {
        state.currentStep--;
        this.updateStep();
      }
    },
  };

  // Expose Public API
  window.KaiWelcomeWizard.showDonationPrompt = (cb) =>
    WizardManager.showDonationPrompt(cb);

  // Languages Data (Moved to bottom)
  const LANGUAGES_DATA = [
    { code: "en", label: "English" },
    { code: "aa", label: "Afar" },
    { code: "ab", label: "Abkhazian" },
    { code: "af", label: "Afrikaans" },
    { code: "ak", label: "Akan" },
    { code: "sq", label: "Albanian" },
    { code: "am", label: "Amharic" },
    { code: "ar", label: "Arabic" },
    { code: "an", label: "Aragonese" },
    { code: "hy", label: "Armenian" },
    { code: "as", label: "Assamese" },
    { code: "av", label: "Avaric" },
    { code: "ae", label: "Avestan" },
    { code: "ay", label: "Aymara" },
    { code: "az", label: "Azerbaijani" },
    { code: "bm", label: "Bambara" },
    { code: "ba", label: "Bashkir" },
    { code: "eu", label: "Basque" },
    { code: "be", label: "Belarusian" },
    { code: "bn", label: "Bengali" },
    { code: "bh", label: "Bihari" },
    { code: "bi", label: "Bislama" },
    { code: "bs", label: "Bosnian" },
    { code: "br", label: "Breton" },
    { code: "bg", label: "Bulgarian" },
    { code: "my", label: "Burmese" },
    { code: "ca", label: "Catalan" },
    { code: "ch", label: "Chamorro" },
    { code: "ce", label: "Chechen" },
    { code: "ny", label: "Chichewa" },
    { code: "zh", label: "Chinese" },
    { code: "cu", label: "Church Slavic" },
    { code: "cv", label: "Chuvash" },
    { code: "kw", label: "Cornish" },
    { code: "co", label: "Corsican" },
    { code: "cr", label: "Cree" },
    { code: "hr", label: "Croatian" },
    { code: "cs", label: "Czech" },
    { code: "da", label: "Danish" },
    { code: "dv", label: "Divehi" },
    { code: "nl", label: "Dutch" },
    { code: "dz", label: "Dzongkha" },
    { code: "eo", label: "Esperanto" },
    { code: "et", label: "Estonian" },
    { code: "ee", label: "Ewe" },
    { code: "fo", label: "Faroese" },
    { code: "fj", label: "Fijian" },
    { code: "fi", label: "Finnish" },
    { code: "fr", label: "French" },
    { code: "ff", label: "Fulah" },
    { code: "gd", label: "Gaelic" },
    { code: "gl", label: "Galician" },
    { code: "lg", label: "Ganda" },
    { code: "ka", label: "Georgian" },
    { code: "de", label: "German" },
    { code: "el", label: "Greek" },
    { code: "kl", label: "Greenlandic" },
    { code: "gn", label: "Guarani" },
    { code: "gu", label: "Gujarati" },
    { code: "ht", label: "Haitian" },
    { code: "ha", label: "Hausa" },
    { code: "he", label: "Hebrew" },
    { code: "hz", label: "Herero" },
    { code: "hi", label: "Hindi" },
    { code: "ho", label: "Hiri Motu" },
    { code: "hu", label: "Hungarian" },
    { code: "is", label: "Icelandic" },
    { code: "io", label: "Ido" },
    { code: "ig", label: "Igbo" },
    { code: "id", label: "Indonesian" },
    { code: "ia", label: "Interlingua" },
    { code: "ie", label: "Interlingue" },
    { code: "iu", label: "Inuktitut" },
    { code: "ik", label: "Inupiaq" },
    { code: "ga", label: "Irish" },
    { code: "it", label: "Italian" },
    { code: "ja", label: "Japanese" },
    { code: "jv", label: "Javanese" },
    { code: "kn", label: "Kannada" },
    { code: "kr", label: "Kanuri" },
    { code: "ks", label: "Kashmiri" },
    { code: "kk", label: "Kazakh" },
    { code: "km", label: "Khmer" },
    { code: "ki", label: "Kikuyu" },
    { code: "rw", label: "Kinyarwanda" },
    { code: "ky", label: "Kyrgyz" },
    { code: "kv", label: "Kurdish" },
    { code: "lo", label: "Lao" },
    { code: "la", label: "Latin" },
    { code: "lv", label: "Latvian" },
    { code: "li", label: "Limburgish" },
    { code: "ln", label: "Lingala" },
    { code: "lt", label: "Lithuanian" },
    { code: "lb", label: "Luxembourgish" },
    { code: "lu", label: "Luba-Katanga" },
    { code: "mk", label: "Macedonian" },
    { code: "mg", label: "Malagasy" },
    { code: "ms", label: "Malay" },
    { code: "ml", label: "Malayalam" },
    { code: "mt", label: "Maltese" },
    { code: "gv", label: "Manx" },
    { code: "mi", label: "Maori" },
    { code: "mr", label: "Marathi" },
    { code: "mh", label: "Marshallese" },
    { code: "mn", label: "Mongolian" },
    { code: "na", label: "Nauru" },
    { code: "nv", label: "Navajo" },
    { code: "ng", label: "Ndonga" },
    { code: "ne", label: "Nepali" },
    { code: "nd", label: "North Ndebele" },
    { code: "se", label: "Northern Sami" },
    { code: "no", label: "Norwegian" },
    { code: "nb", label: "Norwegian Bokmål" },
    { code: "nn", label: "Norwegian Nynorsk" },
    { code: "oc", label: "Occitan" },
    { code: "oj", label: "Ojibwa" },
    { code: "or", label: "Oriya" },
    { code: "om", label: "Oromo" },
    { code: "os", label: "Ossetian" },
    { code: "pi", label: "Pali" },
    { code: "ps", label: "Pashto" },
    { code: "fa", label: "Persian" },
    { code: "pl", label: "Polish" },
    { code: "pt", label: "Portuguese" },
    { code: "pa", label: "Punjabi" },
    { code: "qu", label: "Quechua" },
    { code: "ro", label: "Romanian" },
    { code: "rm", label: "Romansh" },
    { code: "rn", label: "Rundi" },
    { code: "ru", label: "Russian" },
    { code: "sm", label: "Samoan" },
    { code: "sg", label: "Sango" },
    { code: "sa", label: "Sanskrit" },
    { code: "sc", label: "Sardinian" },
    { code: "sr", label: "Serbian" },
    { code: "sn", label: "Shona" },
    { code: "ii", label: "Sichuan Yi" },
    { code: "sd", label: "Sindhi" },
    { code: "si", label: "Sinhala" },
    { code: "sk", label: "Slovak" },
    { code: "sl", label: "Slovenian" },
    { code: "so", label: "Somali" },
    { code: "st", label: "Southern Sotho" },
    { code: "nr", label: "South Ndebele" },
    { code: "es", label: "Spanish" },
    { code: "su", label: "Sundanese" },
    { code: "sw", label: "Swahili" },
    { code: "ss", label: "Swati" },
    { code: "sv", label: "Swedish" },
    { code: "tl", label: "Tagalog" },
    { code: "ty", label: "Tahitian" },
    { code: "tg", label: "Tajik" },
    { code: "ta", label: "Tamil" },
    { code: "tt", label: "Tatar" },
    { code: "te", label: "Telugu" },
    { code: "th", label: "Thai" },
    { code: "bo", label: "Tibetan" },
    { code: "ti", label: "Tigrinya" },
    { code: "to", label: "Tonga" },
    { code: "ts", label: "Tsonga" },
    { code: "tn", label: "Tswana" },
    { code: "tr", label: "Turkish" },
    { code: "tk", label: "Turkmen" },
    { code: "tw", label: "Twi" },
    { code: "ug", label: "Uyghur" },
    { code: "uk", label: "Ukrainian" },
    { code: "ur", label: "Urdu" },
    { code: "uz", label: "Uzbek" },
    { code: "ve", label: "Venda" },
    { code: "vi", label: "Vietnamese" },
    { code: "vo", label: "Volapük" },
    { code: "wa", label: "Walloon" },
    { code: "cy", label: "Welsh" },
    { code: "fy", label: "Western Frisian" },
    { code: "wo", label: "Wolof" },
    { code: "xh", label: "Xhosa" },
    { code: "yi", label: "Yiddish" },
    { code: "yo", label: "Yoruba" },
    { code: "za", label: "Zhuang" },
    { code: "zu", label: "Zulu" },
  ];

  CONFIG.LANGUAGES.push(...LANGUAGES_DATA);

  // Boot
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => WizardManager.init());
  } else {
    WizardManager.init();
  }
})();
