/**
 * @name Metadata Hover Popup Module
 * @description Interactive hover pop-up displaying detailed metadata for Stremio catalog items
 */

// Configuration constants - no magic numbers
const POPUP_CONFIG = {
  popupClass: "metadata-hover-popup",
  popupContentClass: "metadata-hover-popup-content",
  maxWidth: 420,
  minSideWidth: 260,
  offset: 10, // Gap from the poster and viewport edges
  showDelay: 800, // Delay before showing popup (ms)
  hideDelay: 200, // Delay before hiding popup (ms)
  verboseLogging: false, // Enable detailed logging
  defaultAvatarUrl:
    "https://icons.veryicon.com/png/128/clothes-accessories/through-item/avatar-10.png",
  containerSelector: ".poster-container-qkw48", // Selector for poster containers
};

// Template functions for generating popup HTML content
class PopupTemplates {
  static createTitleSection(metadata) {
    const yearStatus =
      metadata.year && metadata.year.length < 6 && metadata.status === "Ongoing"
        ? `${metadata.year} · Em exibição`
        : metadata.year || "";

    // Calculate max characters based on Oscar presence
    // Base limit: 43 chars. Oscar penalty: ~4 chars.
    const maxChars = metadata.awards ? 39 : 43;
    const titleParts = this.splitTitle(
      metadata.title || "Título indisponível",
      maxChars,
    );
    const titleClass = metadata.awards
      ? "metadata-popup-title-main has-oscar"
      : "metadata-popup-title-main";

    // Generate length info: for series show seasons • episodes • runtime, for movies just runtime
    let lengthInfo = "";
    if (metadata.seasons && metadata.seasons > 0) {
      // Series: build "X Season(s) • Y Episode(s) • runtime"
      lengthInfo += `${metadata.seasons} temporada${
        metadata.seasons > 1 ? "s" : ""
      }`;
      if (metadata.episodes && metadata.episodes > 0) {
        lengthInfo += ` • ${metadata.episodes} episódio${
          metadata.episodes > 1 ? "s" : ""
        }`;
      }
      if (metadata.runtime) {
        lengthInfo += ` • ${metadata.runtime}`;
      }
    } else if (metadata.runtime) {
      // Movies: just runtime
      lengthInfo = metadata.runtime;
    }

    // Network/Studio Badge logic
    let badgeEntity = metadata.network;
    let isStudio = false;

    // Prioritize Studio for Anime
    if (metadata.isAnime && metadata.studio) {
      badgeEntity = metadata.studio;
      isStudio = true;
    }

    const networkBadge = badgeEntity
      ? `<div class="metadata-network-badge ${isStudio ? "is-studio" : ""}" title="${badgeEntity.name}">
           ${
             badgeEntity.logo
               ? `<img src="${badgeEntity.logo}" 
                       alt="${badgeEntity.name}" 
                       loading="lazy" 
                       class="${
                         !isStudio && PopupUtils.isDarkNetwork(badgeEntity.name)
                           ? "auto-invert"
                           : ""
                       }">`
               : `<span>${badgeEntity.name}</span>`
           }
         </div>`
      : "";

    return `
            <div class="metadata-popup-title">
                <div class="metadata-popup-header">
                    <div class="metadata-title-block">
                        <div class="${titleClass}" title="${
                          // Smart tooltip: show English if localized displayed, else original
                          metadata.englishTitle &&
                          metadata.title !== metadata.englishTitle
                            ? metadata.englishTitle
                            : metadata.originalTitle || ""
                        }">
                            ${
                              titleParts.length > 1
                                ? `<span class="metadata-popup-title-primary">${titleParts[0]}</span><br><span class="metadata-popup-title-secondary">${titleParts[1]}</span>`
                                : metadata.title || "Título indisponível"
                            }
                        </div>
                    </div>
                    ${networkBadge}
                </div>

                ${
                  metadata.tagline
                    ? `<div class="metadata-popup-tagline">${metadata.tagline}</div>`
                    : ""
                }
                <div class="metadata-popup-title-meta">
                    <span class="metadata-popup-title-year">${yearStatus}</span>
                    ${
                      lengthInfo
                        ? `<span class="metadata-popup-title-runtime">${lengthInfo}</span>`
                        : ""
                    }
                </div>
            </div>
        `;
  }

  static splitTitle(title, maxChars) {
    if (!title) return [title];
    title = title.trim();

    // Only split if title is longer than maxChars
    if (title.length <= maxChars) return [title];

    // Priority 1: Hyphen Split (e.g. "Star Wars: Episode V - The Empire Strikes Back")
    // Split at " - " and remove the hyphen
    const hyphenRegex = /\s[-–—]\s/;
    const hyphenMatch = title.match(hyphenRegex);
    if (hyphenMatch) {
      const hyphenIndex = hyphenMatch.index;
      const part1 = title.substring(0, hyphenIndex).trim();
      const part2 = title.substring(hyphenIndex + hyphenMatch[0].length).trim();

      if (part1 && part2) {
        return [part1, part2];
      }
    }

    // Priority 2: Colon Split (e.g. "The Lord of the Rings: The Fellowship...")
    // Split AFTER the colon
    const colonIndex = title.indexOf(": ");
    if (colonIndex !== -1) {
      const part1 = title.substring(0, colonIndex + 1).trim();
      const part2 = title.substring(colonIndex + 1).trim();

      if (part1 && part2) {
        return [part1, part2];
      }
    }

    // Fallback: Return single string and let CSS `text-wrap: balance` handle it
    return [title];
  }

  /**
   * Check if an image is predominantly dark/black and needs inversion
   * @param {HTMLImageElement} img
   */

  static createRatingsSection(metadata) {
    // Use shared RatingsUtils if available, fallback to basic display
    const ratingsUtils = window.MetadataModules?.ratingsUtils;
    if (ratingsUtils) {
      return ratingsUtils.createRatingsHTML(metadata, {
        prefix: "metadata-popup-rating",
        containerClass: "metadata-popup-ratings",
      });
    }

    // Fallback: Basic IMDb only if shared util not loaded (no legacy field fallback)
    const imdbRating = metadata.ratings?.imdb?.score;
    if (!imdbRating || !metadata.imdb) return "";

    return `
      <div class="metadata-popup-ratings">
        <button class="metadata-popup-rating-item" onclick="event.stopPropagation(); window.open('https://www.imdb.com/title/${
          metadata.imdb
        }/', '_blank')" title="IMDb">
          <img src="https://upload.wikimedia.org/wikipedia/commons/5/57/IMDb_Logo_Rectangle.svg" class="metadata-popup-rating-logo" alt="IMDb" decoding="async">
          <span class="metadata-popup-rating-imdb">★ ${Number(
            imdbRating,
          ).toFixed(1)}</span>
        </button>
      </div>`;
  }

  static createOscarStatuette(metadata) {
    if (!metadata.awards) return "";

    return `
            <div class="oscar-container" title="Academy Award Winner">
                <img src="https://upload.wikimedia.org/wikipedia/commons/f/f8/Oscar_gold_silhouette.svg"
                     class="oscar-icon"
                     alt="Academy Award"
                     decoding="async">
            </div>
        `;
  }

  static createGenresSection(metadata) {
    if (
      (!metadata.genres || metadata.genres.length === 0) &&
      (!metadata.interests || metadata.interests.length === 0) &&
      (!metadata.demographics || metadata.demographics.length === 0)
    )
      return "";

    // Combine demographics, genres, and interests
    const allTags = [];
    const seenTags = new Set();

    // 1. Demographics (Always first and distinct)
    if (metadata.demographics) {
      // Handle both array and single string cases
      const demos = Array.isArray(metadata.demographics)
        ? metadata.demographics
        : [metadata.demographics];
      demos.forEach((demo) => {
        if (demo) {
          allTags.push({ type: "demographic", value: demo });
          seenTags.add(demo.toLowerCase());
        }
      });
    }

    // Anime Highlights List
    const ANIME_SUBGENRES = new Set([
      "ecchi",
      "mecha",
      "harem",
      "slice of life",
      "isekai",
      "iyashikei",
      "sports",
    ]);

    // Prioritize tags: Anime Highlights > Standard Genres
    const animeHighlights = [];
    const standardGenres = [];

    // Process Genres
    if (metadata.genres && metadata.genres.length > 0) {
      metadata.genres.forEach((genre) => {
        if (genre && !seenTags.has(genre.toLowerCase())) {
          const isHighlight = ANIME_SUBGENRES.has(genre.toLowerCase());
          const tagObj = { type: "genre", value: genre, isHighlight };

          if (isHighlight) {
            animeHighlights.push(tagObj);
          } else {
            standardGenres.push(tagObj);
          }
          seenTags.add(genre.toLowerCase());
        }
      });
    }

    // Process Interests (Treat as genres but lower priority)
    if (metadata.interests && metadata.interests.length > 0) {
      metadata.interests.forEach((interest) => {
        if (interest && !seenTags.has(interest.toLowerCase())) {
          const isHighlight = ANIME_SUBGENRES.has(interest.toLowerCase());
          const tagObj = { type: "genre", value: interest, isHighlight };

          if (isHighlight) {
            animeHighlights.push(tagObj);
          } else {
            standardGenres.push(tagObj);
          }
          seenTags.add(interest.toLowerCase());
        }
      });
    }

    // Final Order: Demographics > Anime Highlights > Standard Genres
    allTags.push(...animeHighlights);
    allTags.push(...standardGenres);

    // Certification badge HTML (first in tags row)
    const certificationDef =
      window.MetadataModules?.ratingsUtils?.getContentRatingDefinition(
        metadata.contentRating,
      );
    const certificationBadge = metadata.contentRating
      ? `<span class="metadata-popup-certification" title="${
          certificationDef || ""
        }">${metadata.contentRating}</span>`
      : "";

    return `
            <div class="metadata-popup-genres">
                <div class="metadata-popup-genres-label">Tags</div>
                <div class="metadata-popup-genres-list-scroll">
                    <div class="metadata-popup-genres-track">
                        ${certificationBadge}${allTags
                          .map((tag) => {
                            const highlightClass = tag.isHighlight
                              ? "anime-highlight"
                              : "";

                            return tag.type === "genre"
                              ? `<span class="metadata-popup-${tag.type}-badge ${highlightClass}" data-type="${metadata.type}" data-genre="${tag.value}">${tag.value}</span>`
                              : `<span class="metadata-popup-${tag.type}-badge">${tag.value}</span>`;
                          })
                          .join("")}
                    </div>
                </div>
            </div>
        `;
  }

  static createPlotSection(metadata) {
    if (!metadata.plot) return "";

    return `
            <div class="metadata-popup-plot">
                <div class="metadata-popup-plot-label">Plot</div>
                <div class="metadata-popup-plot-text">
                    ${metadata.plot}
                </div>
            </div>
        `;
  }

  static createPersonItem(person, role, options = {}) {
    return `
            <div class="metadata-popup-person-item" data-person-name="${
              person.name
            }" data-person-role="${role}">
                <img src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" data-src="${
                  person.image || POPUP_CONFIG.defaultAvatarUrl
                }" class="metadata-popup-person-image lazy" alt="${
                  person.name
                }" decoding="async" loading="lazy">
                <div class="metadata-popup-person-info">
                    <span class="metadata-popup-person-name">${
                      person.name
                    }</span>
                    ${
                      options.showCharacter && person.character
                        ? `<span class="metadata-popup-person-character">${person.character}</span>`
                        : ""
                    }
                </div>
            </div>
        `;
  }

  static createPersonSection(people, role, maxCount = 4, options = {}) {
    if (!people || people.length === 0) return "";

    // Prioritize people with photos
    const peopleWithPhotos = people.filter(
      (person) =>
        person.image && person.image !== POPUP_CONFIG.defaultAvatarUrl,
    );
    const peopleWithoutPhotos = people.filter(
      (person) =>
        !person.image || person.image === POPUP_CONFIG.defaultAvatarUrl,
    );

    // Combine arrays: photos first, then no photos, then slice to maxCount
    const prioritizedPeople = [
      ...peopleWithPhotos,
      ...peopleWithoutPhotos,
    ].slice(0, maxCount);

    const sectionTitle =
      role === "director" ? "Direção" : "Elenco";
    const sectionClass =
      role === "director" ? "metadata-popup-directors" : "metadata-popup-cast";

    return `
            <div class="${sectionClass}">
                <div class="metadata-popup-persons-label">${sectionTitle}</div>
                <div class="metadata-popup-persons-grid">
                    ${prioritizedPeople
                      .map((person) =>
                        this.createPersonItem(person, role, options),
                      )
                      .join("")}
                </div>
            </div>
        `;
  }

  static createNoDataState(title) {
    // Minimal metadata object for title generation
    const metadata = { title: title || "Título indisponível" };

    return `
            ${this.createTitleSection(metadata)}
            <div class="metadata-popup-no-data-container">
                <div class="metadata-popup-no-data-icon">
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M9.879 7.519c1.171-1.025 3.071-1.025 4.242 0 1.172 1.025 1.172 2.687 0 3.712-.203.179-.43.326-.67.442-.745.361-1.45.999-1.45 1.827v.75M21 12a9 9 0 11-18 0 9 9 0 0118 0zm-9 5.25h.008v.008H12v-.008z" />
                    </svg>
                </div>
                <div class="metadata-popup-no-data-text">Detalhes indisponíveis</div>
            </div>
        `;
  }
}

// Memoization cache for expensive operations
class MemoizationCache {
  constructor(maxSize = 100) {
    this.cache = new Map();
    this.maxSize = maxSize;
  }

  // Generate cache key from multiple parameters
  static generateKey(...args) {
    return args
      .map((arg) => {
        if (typeof arg === "object") {
          // For objects, create a stable string representation
          return JSON.stringify(arg, Object.keys(arg).sort());
        }
        return String(arg);
      })
      .join("|");
  }

  get(key) {
    return this.cache.get(key);
  }

  set(key, value) {
    // Implement LRU-style cache eviction
    if (this.cache.size >= this.maxSize) {
      const firstKey = this.cache.keys().next().value;
      this.cache.delete(firstKey);
    }
    this.cache.set(key, value);
    return value;
  }

  clear() {
    this.cache.clear();
  }
}

const contentCache = new MemoizationCache(200); // HTML content generation

// IMDb rating color calculation - uses shared utility from ratingsUtils
const IMDbColorCalculator = {
  calculateColor: (rating) => {
    const ratingsUtils = window.MetadataModules?.ratingsUtils;
    if (ratingsUtils) {
      return ratingsUtils.getIMDbColor(rating);
    }
    // Fallback if shared util not loaded
    return "rgb(245, 197, 24)"; // Default gold
  },
};

// Utility functions for DOM manipulation and positioning
class PopupUtils {
  static getMetacriticColorClass(score) {
    if (score >= 60) return "metacritic-high";
    if (score >= 40) return "metacritic-medium";
    return "metacritic-low";
  }
  static log(level, message, data = null) {
    if (!POPUP_CONFIG.verboseLogging && level === "debug") return;

    const prefix = `[METADATA][HOVER-POPUP]`;
    const fullMessage = data ? `${prefix} ${message}:` : `${prefix} ${message}`;

    switch (level) {
      case "error":
        console.error(fullMessage, data);
        break;
      case "warn":
        console.warn(fullMessage, data);
        break;
      case "info":
        console.info(fullMessage, data);
        break;
      case "debug":
        console.debug(fullMessage, data);
        break;
      default:
        console.log(fullMessage, data);
    }
  }

  static createPopupElement() {
    PopupUtils.log("debug", "Creating popup element");

    const popup = document.createElement("div");
    popup.className = POPUP_CONFIG.popupClass;

    const content = document.createElement("div");
    content.className = POPUP_CONFIG.popupContentClass;
    content.innerHTML =
      '<div class="metadata-popup-loading">Carregando detalhes…</div>'; // Placeholder content with loading animation

    popup.appendChild(content);
    return popup;
  }

  // Both getBoundingClientRect and the fixed panel use viewport coordinates.
  // Prefer the side with enough room for the panel beside the hovered poster.
  static positionPopup(poster, popup) {
    const { offset: gap, maxWidth, minSideWidth } = POPUP_CONFIG;
    const width = document.documentElement.clientWidth;
    const height = document.documentElement.clientHeight || window.innerHeight;
    const leftSpace = poster.left - 2 * gap;
    const rightSpace = width - poster.right - 2 * gap;
    const usableWidth = Math.max(0, width - 2 * gap);
    const usableHeight = Math.max(0, height - 2 * gap);
    const clamp = (n, low, high) => Math.max(low, Math.min(n, high));
    let panelWidth = Math.min(maxWidth, usableWidth);
    let verticalSpace = usableHeight;
    let left, top, anchor; // Anchor at the top (0), middle (0.5), or bottom (1).
    const middle = poster.top + poster.height / 2;

    if (Math.max(leftSpace, rightSpace) >= minSideWidth) {
      const right = rightSpace >= panelWidth || rightSpace >= leftSpace;
      panelWidth = Math.min(panelWidth, right ? rightSpace : leftSpace);
      left = right ? poster.right + gap : poster.left - gap - panelWidth;
      anchor = 0.5;
      top = middle;
    } else {
      // Narrow window. Open vertically, leaving the poster centre clickable.
      const above = middle > height / 2;
      const available = above ? poster.top : height - poster.bottom;
      // For especially short windows preserve at least a header and a line
      // of text, while always keeping the poster centre available to click.
      verticalSpace = clamp(available - 2 * gap, Math.min(96, usableHeight / 2), usableHeight);
      left = (poster.left + poster.right - panelWidth) / 2;
      anchor = above ? 1 : 0;
      top = above ? poster.top - gap : poster.bottom + gap;
    }

    const limit = Math.min(620, height * 0.78, verticalSpace);
    const start = limit * anchor;
    popup.style.width = panelWidth + "px";
    popup.style.setProperty("--popup-height", limit + "px");
    popup.style.left = clamp(left, gap, width - gap - panelWidth) + "px";
    popup.style.top = clamp(top, gap + start, height - gap - limit + start) + "px";
    popup.style.translate = "0 " + (-100 * anchor) + "%";
    popup.classList.toggle("popup-above", middle > height / 2);
  }

  // Networks known to use black/dark logos that need inversion
  static isDarkNetwork(name) {
    if (!name) return false;
    const darkNetworks = [
      "hbo",
      "hbo max",
      "apple tv",
      "a&e",
      "cinemax",
      "nbc",
      "warner bros.",
      "fox",
      "amazon prime video",
      "disney+", // Sometimes dark blue/black
      "comedy central",
      "cartoon network",
      "adult swim",
      "history",
      "discovery",
      "amc",
      "fx",
      "tnt",
      "tbs",
      "usa network",
      "syfy",
      "bbc",
      "peacock",
      "cbs",
      "paramount network",
      "curiositystream",
      "kan 11",
      "bbc america",
      "upn",
      "nippon tv",
    ];
    return darkNetworks.includes(name.toLowerCase());
  }
}

// Main hover popup service
class MetadataHoverPopupService {
  constructor(domProcessor, metadataStorage, idLookup) {
    this.domProcessor = domProcessor;
    this.metadataStorage = metadataStorage;
    this.idLookup = idLookup;

    this.popup = null;
    this.activeRequest = null; // A new identity for each visit, even A -> B -> A.
    this.pendingContainer = null; // Next container to show (handles race conditions)
    this.hideTimeout = null; // Single hide timeout
    this.showTimeout = null; // Single show timeout
    this.isInteractingWithPopup = false; // Lock flag to prevent repositioning during interaction
    this.imageObserver = null;
    this.ENRICHMENT_DEBOUNCE_MS = 350; // Debounce delay

    // Bind event handlers for proper removal
    this.boundResize = () => {
      if (this.isCurrent(this.activeRequest)) {
        PopupUtils.positionPopup(this.activeContainer.getBoundingClientRect(), this.popup);
      }
    };
    this.boundMouseOver = this.handleDelegatedMouseOver.bind(this);
    this.boundMouseOut = this.handleDelegatedMouseOut.bind(this);

    this.init();
  }

  async init() {
    PopupUtils.log("info", "Initializing metadata hover popup service");

    // Create lazy loading observer for images
    this.imageObserver = new IntersectionObserver(
      (entries) => {
        const request = this.activeRequest;
        if (!this.isCurrent(request)) return;
        for (const { target: img, isIntersecting } of entries) {
          if (!isIntersecting || !this.popup.contains(img)) continue;
          this.imageObserver.unobserve(img);
          const src = img.dataset.src;
          if (src !== POPUP_CONFIG.defaultAvatarUrl) {
            img.addEventListener("error", () => {
              if (this.isCurrent(request) && this.popup.contains(img)) {
                img.src = POPUP_CONFIG.defaultAvatarUrl;
              }
            }, { once: true });
          }
          img.src = src;
          img.classList.remove("lazy");
        }
      },
      { rootMargin: "50px" },
    );

    // Create single reusable popup element
    this.popup = PopupUtils.createPopupElement();
    document.body.appendChild(this.popup);

    // Attach event handlers once to the single popup
    this.attachPopupEventHandlers();

    // Start immediately
    this.start();
  }

  start() {
    PopupUtils.log("info", "Starting hover popup service");

    // Setup delegated event listeners (The "One Eye" Refactor Phase 2)
    this.setupDelegatedListeners();

    PopupUtils.log("info", "Hover popup service started successfully");
  }

  get activeContainer() {
    return this.activeRequest?.container;
  }

  isCurrent(request) {
    return (
      request && this.activeRequest === request &&
      request.container.isConnected && this.popup?.isConnected
    );
  }

  closePopup() {
    clearTimeout(this.activeRequest?.timer);
    this.activeRequest = null;
    this.isInteractingWithPopup = false;
    this.imageObserver?.disconnect();
    this.popup?.classList.remove("visible", "content-loaded", "ready");
    this.popup?.firstElementChild?.replaceChildren();
  }

  // Attach event handlers once to the single popup element
  attachPopupEventHandlers() {
    PopupUtils.log("debug", "Attaching event handlers to single popup element");

    // Mouse enter on popup
    this.popup.addEventListener("mouseenter", () => {
      PopupUtils.log("debug", "Mouse entered popup - locking interaction");
      this.isInteractingWithPopup = true; // Lock popup from changes during interaction
      // Cancel show timeout
      if (this.showTimeout) {
        clearTimeout(this.showTimeout);
        this.showTimeout = null;
      }
      // Cancel hide timeout
      if (this.hideTimeout) {
        clearTimeout(this.hideTimeout);
        this.hideTimeout = null;
      }
    });

    // Mouse leave on popup
    this.popup.addEventListener("mouseleave", (event) => {
      PopupUtils.log("debug", "Mouse left popup - unlocking interaction");
      this.isInteractingWithPopup = false; // Unlock popup after interaction ends

      // Check if mouse is moving back to active container
      if (
        this.activeContainer &&
        this.activeContainer.contains(event.relatedTarget)
      ) {
        PopupUtils.log(
          "debug",
          "Mouse moving from popup back to active container",
        );
        return; // Keep visible
      }
      this.closePopup();
      PopupUtils.log("debug", "Popup hidden from popup mouseleave");
    });

    // Event delegation for person and genre clicks
    this.popup.addEventListener("click", (event) => {
      const personItem = event.target.closest(".metadata-popup-person-item");
      if (personItem) {
        this.handlePersonClick(event);
        return;
      }

      const genreBadge = event.target.closest(".metadata-popup-genre-badge");
      if (genreBadge) {
        this.handleGenreClick(event);
      }
    });

    // Horizontal scrolling for genres with mouse wheel
    this.popup.addEventListener(
      "wheel",
      (event) => {
        // Check for genres track
        const genresTrack =
          event.target.closest(".metadata-popup-genres-track") ||
          event.target
            .closest(".metadata-popup-genres-list-scroll")
            ?.querySelector(".metadata-popup-genres-track");

        if (genresTrack) {
          event.preventDefault();
          genresTrack.scrollLeft += event.deltaY;
          return;
        }

        // Check for ratings container
        const ratingsContainer = event.target.closest(
          ".metadata-popup-ratings",
        );
        if (ratingsContainer) {
          event.preventDefault();
          ratingsContainer.scrollLeft += event.deltaY;
        }
      },
      { passive: false },
    );
  }

  setupDelegatedListeners() {
    PopupUtils.log(
      "info",
      "Setting up delegated event listeners on document body",
    );

    window.addEventListener("resize", this.boundResize);

    // 1. Delegated MouseOver (Enter)
    document.body.addEventListener("mouseover", this.boundMouseOver);

    // 2. Delegated MouseOut (Leave)
    document.body.addEventListener("mouseout", this.boundMouseOut);

    // 3. Delegated Focus (Keyboard Navigation)
    this.boundFocusIn = this.handleDelegatedFocus.bind(this);
    this.boundFocusOut = this.handleDelegatedFocusOut.bind(this); // Optional: usually focusin on new element handles switch

    document.body.addEventListener("focusin", this.boundFocusIn);
    document.body.addEventListener("focusout", this.boundFocusOut);

    PopupUtils.log("debug", "Delegated listeners attached (Mouse + Keyboard)");
  }

  teardownDelegatedListeners() {
    PopupUtils.log(
      "info",
      "Removing delegated event listeners from document body",
    );
    window.removeEventListener("resize", this.boundResize);
    document.body.removeEventListener("mouseover", this.boundMouseOver);
    document.body.removeEventListener("mouseout", this.boundMouseOut);
    document.body.removeEventListener("focusin", this.boundFocusIn);
    document.body.removeEventListener("focusout", this.boundFocusOut);
  }

  handleDelegatedMouseOver(event) {
    const container = event.target.closest(POPUP_CONFIG.containerSelector);

    // If not a poster container, or if we are moving internally within the same container
    if (!container || container.contains(event.relatedTarget)) {
      return;
    }

    // Store the catalog item reference if not already there (lazy extraction)
    if (!container._catalogItem) {
      const catalogItem = container.closest("a, div[tabindex]");
      if (catalogItem) {
        container._catalogItem = catalogItem;
      }
    }

    this.triggerShowPopup(container);
  }

  handleDelegatedMouseOut(event) {
    const container = event.target.closest(POPUP_CONFIG.containerSelector);

    // If not a poster container, or if we are moving internally within the same container
    if (!container || container.contains(event.relatedTarget)) {
      return;
    }

    // Check if moving to the popup itself
    if (this.popup && this.popup.contains(event.relatedTarget)) {
      PopupUtils.log(
        "debug",
        "Mouse moving from poster to popup, keeping popup visible",
      );
      return;
    }

    this.triggerHidePopup();
  }

  handleDelegatedFocus(event) {
    // Focus event targets the generic container (e.g. <a> tag), so we look INSIDE it for the poster container
    const focusedElement = event.target;

    // Safety: Ignore focus on the popup itself (if we ever make it focusable)
    if (this.popup && this.popup.contains(focusedElement)) return;

    // 1. Check if the focused element IS a container (unlikely, but possible)
    // 2. Check if it WRAPS a container (common: <a href>...<div poster-container>...</a>)
    let container = focusedElement.closest(POPUP_CONFIG.containerSelector);

    if (!container) {
      container = focusedElement.querySelector(POPUP_CONFIG.containerSelector);
    }

    if (container) {
      PopupUtils.log(
        "debug",
        "Keyboard focus detected on container",
        container,
      );

      // Store catalog item (the focused element itself usually)
      if (!container._catalogItem) {
        container._catalogItem =
          focusedElement.closest("a, div[tabindex]") || focusedElement;
      }

      // Keyboard navigation takes priority over a stationary mouse.
      if (this.activeContainer !== container) this.isInteractingWithPopup = false;
      this.triggerShowPopup(container);
    }
  }

  handleDelegatedFocusOut(event) {
    // If moving focus to the popup (unlikely) or another valid container, don't hide immediately
    if (
      event.relatedTarget &&
      ((this.popup && this.popup.contains(event.relatedTarget)) ||
        event.relatedTarget.closest(POPUP_CONFIG.containerSelector) ||
        event.relatedTarget.querySelector(POPUP_CONFIG.containerSelector))
    ) {
      return;
    }

    this.triggerHidePopup();
  }

  triggerShowPopup(container) {
    clearTimeout(this.hideTimeout);
    this.hideTimeout = null;
    if (this.activeContainer === container) return;

    // If user is currently interacting with popup, don't switch content or reposition
    if (this.isInteractingWithPopup) {
      PopupUtils.log(
        "debug",
        "User is interacting with popup, ignoring hover on new container",
      );
      return;
    }

    PopupUtils.log("debug", "Mouse entered poster container", container);

    this.closePopup();
    this.pendingContainer = container;
    clearTimeout(this.showTimeout);
    this.showTimeout = setTimeout(() => {
      if (this.pendingContainer !== container || this.isInteractingWithPopup) return;
      this.showTimeout = null;
      this.pendingContainer = null;
      if (!container.isConnected || !this.popup) return;

      const request = { container };
      this.activeRequest = request;
      this.boundResize();
      this.popup.classList.add("visible");
      this.loadMetadataForPopup(request);
    }, POPUP_CONFIG.showDelay);
  }

  triggerHidePopup() {
    clearTimeout(this.showTimeout);
    clearTimeout(this.hideTimeout);
    this.showTimeout = null;
    this.pendingContainer = null;
    const request = this.activeRequest;
    this.hideTimeout = setTimeout(() => {
      if (this.activeRequest === request) this.closePopup();
      this.hideTimeout = null;
    }, POPUP_CONFIG.hideDelay);
  }

  updatePopupContent(request, content) {
    requestAnimationFrame(() => {
      if (!this.isCurrent(request)) return;
      const contentElement = this.popup.querySelector("." + POPUP_CONFIG.popupContentClass);
      this._applyContent(request, contentElement, content);
    });
  }

  // Helper to apply content and attach scroll utilities
  _applyContent(request, contentElement, content) {
    this.imageObserver.disconnect();
    contentElement.scrollTop = 0;
    contentElement.innerHTML = content;

    // Attach Momentum Scroll (Shared Utility)
    if (window.MetadataModules?.scrollUtils?.ScrollUtils) {
      const ScrollUtils = window.MetadataModules.scrollUtils.ScrollUtils;

      // 1. Genres (Horizontal)
      const genreTrack = contentElement.querySelector(
        ".metadata-popup-genres-track",
      );
      if (genreTrack) {
        ScrollUtils.attachMomentumScroll(genreTrack);
      }

      // 2. Ratings (Horizontal)
      const ratingsContainer = contentElement.querySelector(
        ".metadata-popup-ratings",
      );
      if (ratingsContainer) {
        ScrollUtils.attachMomentumScroll(ratingsContainer);
      }
    }

    this.popup.classList.add("content-loaded"); // CSS handles smooth expansion

    // Setup lazy loading for images
    const lazyImages = contentElement.querySelectorAll("img.lazy");
    lazyImages.forEach((img) => this.imageObserver.observe(img));

    // Reduced motion, instant loads and interrupted transitions may never fire
    // transitionend. Resolve just this popup's own transition before revealing it.
    const popup = this.popup;
    const expansion = popup.getAnimations().filter((a) => a.transitionProperty === "transform");
    Promise.allSettled(expansion.map((a) => a.finished)).then(() => {
      if (!this.isCurrent(request)) return;
      popup.classList.add("ready");
      if (request.pending) this.scheduleEnrichment(request);
    });
  }

  queueEnrichmentUpdate(request, metadata) {
    if (!this.isCurrent(request) || !metadata) return;
    request.pending = { ...request.pending, ...metadata };
    if (this.popup.classList.contains("ready")) this.scheduleEnrichment(request);
  }

  scheduleEnrichment(request) {
    clearTimeout(request.timer);
    request.timer = setTimeout(() => {
      if (!this.isCurrent(request)) return;
      this.applySurgicalUpdate(request, request.pending);
      request.pending = null;
    }, this.ENRICHMENT_DEBOUNCE_MS);
  }

  /**
   * Apply surgical DOM updates instead of full innerHTML replacement
   * Preserves existing elements (like loaded photos) and only updates changed sections
   */
  applySurgicalUpdate(request, metadata) {
    const contentElement = this.popup.querySelector(
      `.${POPUP_CONFIG.popupContentClass}`,
    );
    if (!contentElement) return;

    // Generate fresh content HTML
    const freshContent = this.generatePopupContent(metadata);

    // Create a temporary container to parse the new content
    const tempDiv = document.createElement("div");
    tempDiv.innerHTML = freshContent;

    // Define sections to update surgically
    // insertBefore: insert before this element (takes priority)
    // insertAfter: insert after this element (fallback)
    const sections = [
      {
        selector: ".metadata-popup-tagline",
        insertBefore: ".metadata-popup-title-meta", // Insert before meta row (year/runtime)
        insertAfter: ".metadata-popup-title", // Fallback: after title
      },
      {
        selector: ".metadata-popup-ratings",
        insertAfter: ".metadata-popup-tagline",
      },
      { selector: ".metadata-popup-header", replace: true }, // Update Title/Network Badge
      { selector: ".metadata-popup-cast", replace: true },
      { selector: ".metadata-popup-directors", replace: true },
    ];

    requestAnimationFrame(() => {
      if (!this.isCurrent(request)) return;
      sections.forEach(({ selector, insertAfter, insertBefore, replace }) => {
        const newSection = tempDiv.querySelector(selector);
        const existingSection = contentElement.querySelector(selector);

        if (newSection && !existingSection) {
          // Try insertBefore first (for tagline before ratings), then fallback to insertAfter
          let insertionNode = null;

          if (insertBefore) {
            insertionNode = contentElement.querySelector(insertBefore);
          }
          if (!insertionNode && insertAfter) {
            const afterNode = contentElement.querySelector(insertAfter);
            if (afterNode) {
              insertionNode = afterNode.nextSibling;
            }
          }

          if (insertionNode) {
            insertionNode.parentNode.insertBefore(newSection, insertionNode);
            PopupUtils.log("debug", `Inserted new section: ${selector}`);
          }
        } else if (newSection && existingSection && replace) {
          // Section exists and should be replaced - UPDATE in-place
          // For cast/directors, only update if content actually changed

          let hasChanged = false;

          // SPECIAL HANDLING: For cast/directors, use robust DOM signature comparison
          // This avoids issues with HTML serialization differences (lazy classes, attribute order, quotes)
          if (selector.includes("cast") || selector.includes("directors")) {
            const getSignature = (el) => {
              const items = Array.from(
                el.querySelectorAll(".metadata-popup-person-item"),
              );
              return items
                .map((item) => {
                  const img = item.querySelector("img");
                  return [
                    item.getAttribute("data-person-name") || "",
                    item.getAttribute("data-person-role") || "",
                    img ? img.getAttribute("data-src") || "" : "",
                  ].join(":");
                })
                .join("|");
            };

            const existingSig = getSignature(existingSection);
            const newSig = getSignature(newSection);

            if (existingSig !== newSig) {
              hasChanged = true;
              PopupUtils.log("debug", `Section ${selector} changed signature`);
            }
          } else {
            // Standard string comparison for other sections
            // Normalize slightly to be safe
            const normalize = (s) => (s || "").replace(/\s+/g, " ").trim();
            if (
              normalize(existingSection.innerHTML) !==
              normalize(newSection.innerHTML)
            ) {
              hasChanged = true;
            }
          }

          if (hasChanged) {
            existingSection.innerHTML = newSection.innerHTML;
            // Re-observe lazy images in updated section
            const lazyImages = existingSection.querySelectorAll("img.lazy");
            lazyImages.forEach((img) => this.imageObserver.observe(img));
            PopupUtils.log("debug", `Updated section: ${selector}`);
          }
        } else if (newSection && existingSection && !replace) {
          // Section exists - only update if content changed significantly
          const existingText = existingSection.textContent?.trim();
          const newText = newSection.textContent?.trim();
          if (existingText !== newText) {
            existingSection.innerHTML = newSection.innerHTML;
            PopupUtils.log("debug", `Updated section content: ${selector}`);
          }
        }
      });

      // Attach momentum scroll to any new scrollable sections
      if (window.MetadataModules?.scrollUtils?.ScrollUtils) {
        const ScrollUtils = window.MetadataModules.scrollUtils.ScrollUtils;
        const ratingsContainer = contentElement.querySelector(
          ".metadata-popup-ratings",
        );
        if (ratingsContainer && !ratingsContainer._momentumAttached) {
          ScrollUtils.attachMomentumScroll(ratingsContainer);
          ratingsContainer._momentumAttached = true;
        }
      }
    });
  }

  // Load metadata for popup content
  async loadMetadataForPopup(request) {
    const catalogItem = request.container._catalogItem;
    try {
      const mediaInfo = catalogItem && this.domProcessor.extractMediaInfo("", catalogItem);
      if (!mediaInfo) {
        this.updatePopupContent(request, PopupTemplates.createNoDataState("Título indisponível"));
        return;
      }

      const { imdb, tmdb, tvdb, mal, anilist, kitsu, title, type } = mediaInfo;
      let metadata = await this.idLookup.findExistingTitle(
        { imdb, tmdb, tvdb, mal, anilist, kitsu }, title, type,
      );
      if (!this.isCurrent(request)) return;

      const isNew = !metadata;
      if (isNew || metadata.metaSource === "dom") {
        this.updatePopupContent(request, this.generateBasicPopupContent(mediaInfo));
        metadata = await this.priorityProcessElement(catalogItem);
        if (!this.isCurrent(request)) return;
        if (!metadata || metadata.metaSource === "dom") {
          this.updatePopupContent(request, PopupTemplates.createNoDataState(title));
          return;
        }
      }

      this.updatePopupContent(request, this.generatePopupContent(metadata));
      if (isNew) return; // First-time processing already requests enrichment.
      const service = window.MetadataModules?.metadataService;
      for (const method of ["triggerLazyJikan", "triggerLazyPrivateEnrichment"]) {
        if (!service?.[method]) continue;
        service[method](metadata, true)
          .then((updated) => this.queueEnrichmentUpdate(request, updated))
          .catch(() => {}); // Optional enrichment may be unavailable.
      }
    } catch (error) {
      if (!this.isCurrent(request)) return;
      PopupUtils.log("error", "Failed to load metadata for popup:", error);
      this.updatePopupContent(request, PopupTemplates.createNoDataState("Título indisponível"));
    }
  }

  async priorityProcessElement(element) {
    try {
      return await this.metadataStorage.processAndSaveTitleElement(
        element,
        this.domProcessor,
        true,
      );
    } catch (error) {
      console.error(`[METADATA][Priority Process] Failed for element:`, error);
      return null;
    }
  }

  // Generate basic HTML content for immediate display (Skeleton UI)
  generateBasicPopupContent(mediaInfo) {
    const title = mediaInfo.title || "Título indisponível";

    return `
            <div class="metadata-popup-title">
                <div class="metadata-popup-title-main">${title}</div>
            </div>
            <div class="skeleton-wrapper">
                <div class="skeleton-meta"></div>
                <div class="skeleton-tags">
                    <div class="skeleton-tag"></div>
                    <div class="skeleton-tag"></div>
                    <div class="skeleton-tag"></div>
                </div>
                <div class="skeleton-text"></div>
                <div class="skeleton-text"></div>
                <div class="skeleton-text"></div>
                <div class="skeleton-text"></div>
                <div class="skeleton-text"></div>
                <div class="skeleton-text"></div>
                <div class="skeleton-people">
                    <div class="skeleton-person"></div>
                    <div class="skeleton-person"></div>
                    <div class="skeleton-person"></div>
                    <div class="skeleton-person"></div>
                </div>
            </div>
        `;
  }

  // Generate rich HTML content for popup
  generatePopupContent(metadata) {
    // Create cache key from metadata object (stable serialization)
    const cacheKey = MemoizationCache.generateKey(metadata);

    // Check cache first
    const cached = contentCache.get(cacheKey);
    if (cached) {
      PopupUtils.log(
        "debug",
        "Content generation cached - returning cached HTML",
      );
      return cached;
    }

    PopupUtils.log("debug", "Generating popup content (cache miss)");

    const content = `
            ${PopupTemplates.createOscarStatuette(metadata)}
            ${PopupTemplates.createTitleSection(metadata)}
            ${PopupTemplates.createRatingsSection(metadata)}
            ${PopupTemplates.createGenresSection(metadata)}
            ${PopupTemplates.createPlotSection(metadata)}
            ${PopupTemplates.createPersonSection(
              metadata.directors,
              "director",
              2,
            )}
            ${PopupTemplates.createPersonSection(metadata.stars, "actor", 4, {
              showCharacter: true,
            })}
        `;

    PopupUtils.log("debug", "Generated popup content (cached for future use)");

    // Cache the result
    return contentCache.set(cacheKey, content);
  }

  // Handle person click events (for future filmography display)
  handlePersonClick(event) {
    const personItem = event.target.closest(".metadata-popup-person-item");
    if (!personItem) return;

    const personName = personItem.dataset.personName;
    const personRole = personItem.dataset.personRole;

    PopupUtils.log("info", `Person clicked: ${personName} (${personRole})`);

    // Navigate to Stremio search for this person
    const searchUrl = `#/search?search=${encodeURIComponent(personName)}`;
    window.location.href = searchUrl;

    // Hide popup immediately after navigation
    this.closePopup();
  }

  // Handle genre click events
  handleGenreClick(event) {
    const genreBadge = event.target.closest(".metadata-popup-genre-badge");
    if (!genreBadge) return;

    const genre = genreBadge.dataset.genre;
    const type = genreBadge.dataset.type;

    PopupUtils.log("info", `Genre clicked: ${genre} (${type})`);

    // Standard Cinemeta Genres (Safe for Discover)
    // These keys map to what the official router expects
    const STANDARD_GENRES = new Set([
      "action",
      "adventure",
      "animation",
      "biography",
      "comedy",
      "crime",
      "documentary",
      "drama",
      "family",
      "fantasy",
      "history",
      "horror",
      "mystery",
      "romance",
      "sci-fi",
      "sport",
      "thriller",
      "war",
      "western",
      "reality-tv",
      "talk-show",
      "game-show",
    ]);

    const lowerGenre = genre.toLowerCase();

    if (STANDARD_GENRES.has(lowerGenre)) {
      // Safe to use Discover page
      PopupUtils.log(
        "debug",
        `Navigating to Discover (Standard Genre): ${genre}`,
      );
      const discoverUrl = `#/discover/https%3A%2F%2Fv3-cinemeta.strem.io%2Fmanifest.json/${type}/top?genre=${encodeURIComponent(
        genre,
      )}`;
      window.location.href = discoverUrl;
    } else {
      // Unsafe/Custom Tag (Interests, Niche Genres) -> Fallback to Search
      PopupUtils.log("debug", `Navigating to Search (Custom Tag): ${genre}`);
      const searchUrl = `#/search?search=${encodeURIComponent(genre)}`;
      window.location.href = searchUrl;
    }

    // Hide popup immediately after navigation
    this.closePopup();
  }

  // Cleanup method
  destroy() {
    PopupUtils.log("info", "Destroying hover popup service");

    // Clear hide timeout
    if (this.hideTimeout) {
      clearTimeout(this.hideTimeout);
      this.hideTimeout = null;
    }

    // Clear show timeout
    if (this.showTimeout) {
      clearTimeout(this.showTimeout);
      this.showTimeout = null;
    }

    this.closePopup();

    // Remove single popup
    if (this.popup && this.popup.parentNode) {
      this.popup.parentNode.removeChild(this.popup);
      this.popup = null;
    }

    this.pendingContainer = null;
    this.imageObserver = null;

    // Remove delegated listeners
    this.teardownDelegatedListeners();

    // Clear memoization caches
    contentCache.clear();

    PopupUtils.log("info", "Hover popup service destroyed");
  }
}

// Export to global scope
window.MetadataModules = window.MetadataModules || {};
window.MetadataModules.hoverPopup = {
  MetadataHoverPopupService,
  PopupTemplates, // Export templates for reuse in other scripts
};

// ALSO expose PopupTemplates directly on window for backward compatibility and easy access
window.PopupTemplates = PopupTemplates;

// ------------------------------------------------------------------
// Caps Lock: show/hide toggle for the hover panel
// Caps Lock ON  → adds `hover-popup-disabled` to <body> → CSS hides panel
// Caps Lock OFF → removes the class → panel resumes normally
// getModifierState on keyup returns the NEW state after the toggle.
// ------------------------------------------------------------------
document.addEventListener(
  "keyup",
  (e) => {
    if (e.key === "CapsLock") {
      document.body.classList.toggle(
        "hover-popup-disabled",
        e.getModifierState("CapsLock"),
      );
    }
  },
  { passive: true },
);
