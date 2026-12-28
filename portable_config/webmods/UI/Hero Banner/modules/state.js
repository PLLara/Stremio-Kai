// Ensure namespace exists
window.HeroPlugin = window.HeroPlugin || {};

// Load saved catalog preference or default to movies
// Note: We can't access Config here safely if it's not loaded yet, so we hardcode the key or check existence
const CATALOG_PERSIST_KEY = 'heroCatalogPreference'; 
let savedCatalog = localStorage.getItem(CATALOG_PERSIST_KEY) || 'movies';
console.log(`[Hero Plugin] Loaded saved catalog preference: ${savedCatalog}`);

/**
 * Runtime State Management.
 * Holds the current ephemeral state of the Hero Banner (titles, indices, intervals).
 * Some properties (like currentCatalog) are persisted to localStorage but loaded here.
 */
window.HeroPlugin.State = {
    heroTitles: [],
    queuedTitles: null,
    currentIndex: 0,
    autoRotateInterval: null,
    backgroundRefreshInterval: null,
    isAutoRotating: !window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    isSwitching: false,
    
    // Catalog switching state variables
    currentCatalog: savedCatalog, // 'movies' or 'anime'
    movieSeriesTitles: [],
    animeTitles: [],
    
    // Initialization state
    isInitializing: false,
    initializationComplete: false,
    titlesReady: false,

    fallbackTitles: [
        {
            id: "tt0903747",
            title: "Breaking Bad",
            background: "https://images.metahub.space/background/large/tt0903747/img",
            logo: "https://images.metahub.space/logo/medium/tt0903747/img",
            description: "Após descobrir um câncer incurável, um professor de química se une a um ex-aluno para produzir metanfetamina e garantir o futuro da família.",
            releaseInfo: "2008-2013",
            status: "Ended",
            duration: "45 min",
            seasons: "5 seasons",
            rating: "9.5",
            numericRating: 9.5,
            totalEpisodes: null,
            href: null,
            type: "series"
        },
        {
            id: "tt1375666",
            title: "A Origem",
            background: "https://images.metahub.space/background/large/tt1375666/img",
            logo: "https://images.metahub.space/logo/medium/tt1375666/img",
            description: "Um ladrão que invade sonhos para roubar segredos recebe uma missão bem diferente. Desta vez, precisa plantar uma ideia na mente de um empresário.",
            releaseInfo: "2010",
            status: null,
            duration: "148 min",
            seasons: "Movie",
            rating: "8.8",
            numericRating: 8.8,
            totalEpisodes: null,
            href: null,
            type: "movie"
        },
        {
            id: "tt0468569",
            title: "Batman, o Cavaleiro das Trevas",
            background: "https://images.metahub.space/background/large/tt0468569/img",
            logo: "https://images.metahub.space/logo/medium/tt0468569/img",
            description: "O Coringa espalha o caos pelas ruas de Gotham e obriga Batman a enfrentar os limites das próprias convicções.",
            releaseInfo: "2008",
            status: null,
            duration: "152 min",
            seasons: "Movie",
            rating: "9.0",
            numericRating: 9.0,
            totalEpisodes: null,
            href: null,
            type: "movie"
        }
    ]
};
