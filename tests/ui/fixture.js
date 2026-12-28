/* The shell supplies React markup, routes and the WebView2 transport.
   Production scripts populate the hero, bind the keyboard and create Baixar. */
(() => {
  const svg = (w,h,art) => "data:image/svg+xml," + encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h + '">' + art + '</svg>');
  const icon = (cls,path) => `<svg class="${cls}" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="${path}"/></svg>`;
  const art = (sky, sun, land) => svg(1600,850,`
    <defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="${sky}"/><stop offset="1" stop-color="${sun}"/></linearGradient></defs>
    <rect width="1600" height="850" fill="url(#sky)"/>
    <circle cx="1130" cy="340" r="175" fill="${sun}"/>
    <path fill="${land}" opacity=".55" d="M0 540 500 150 710 465 855 352 1100 530 1460 226 1600 355V850H0Z"/>
    <path fill="${land}" d="M0 430 350 280 720 590 945 499 1190 660 1600 410V850H0Z"/>`);
  const titles = [
    {type:"series", imdb:"tt101", title:"Fronteira", year:"2024–2026", duration:"45 min",
      background:art("#325772","#ffe4b7","#141e32"), plot:""},
    {type:"movie", imdb:"tt202", title:"A última noite antes de o sol nascer", year:2026, duration:"2 h 14 min",
      genres:["Aventura","Mistério","Drama"], contentRating:"12", tagline:"As montanhas guardam seus segredos.",
      background:art("#8f3e48","#ffbe7b","#24102c"),
      plot:"Durante uma travessia pela serra, duas irmãs descobrem uma estação que envia mensagens de outro tempo. Ao anoitecer, precisam decidir se seguem a trilha ou se voltam para casa."}
  ];
  const names = ["Horizonte","Do outro lado","O farol","Oceano sul","Maré alta","Sopro","O inverno de 82","Norte","Sol de julho"];
  const posters = names.map((name,i) => {
    const hue = (i*107+11)%360;
    return svg(320,468,`<rect width="320" height="468" fill="hsl(${hue},48%,28%)"/>
      <circle cx="${80+i*21}" cy="180" r="98" fill="hsl(${hue+30},76%,72%)"/>
      <path fill="hsl(${hue},54%,15%)" d="M0 316L${45+i*33} 153L320 397V468H0Z"/>
      <text x="160" y="418" text-anchor="middle" fill="white" font-family="Georgia" font-size="29">${name}</text>`);
  });
  const actions = `<div class="buttons-container-Oc5z1">
    <div class="button-container-xT9_L button-container-zVLH6" tabindex="-1" title="Tela cheia">${icon("icon-T8MU6","M3 9V3H9 M15 3H21V9 M21 15V21H15 M9 21H3V15")}</div>
    <div class="button-container-xT9_L button-container-zVLH6 menu-button-container-DtW4v" tabindex="-1" title="Menu">${icon("icon-T8MU6","M4 6H20 M4 12H20 M4 18H20")}</div>
  </div>`;
  const tabs = [
    ["","Início","M3 10L12 3L21 10V21H3Z"],
    ["discover","Descobrir","M12 2A10 10 0 1 1 11.9 2M8 16L10 10L16 8L14 14Z"],
    ["library","Biblioteca","M4 3V21 M10 3V21 M15 3L20 21"],
    ["calendar","Calendário","M3 5H21V21H3Z M3 10H21 M7 2V8 M17 2V8"],
    ["addons","Extensões","M3 3H10V10H3Z M14 3H21V10H14Z M3 14H10V21H3Z M14 17H21 M17 14V21"],
    ["settings","Configurações","M12 3A9 9 0 1 1 11.9 3M12 9A3 3 0 1 1 11.9 9"]
  ];
  function row(label,n) {
    const movies = names.map((_,i) => {
      const j = (i+3*n)%names.length;
      return `<a href="#/detail/movie/tt${j+1}" title="${names[j]}" tabindex="0"
        class="meta-item-QFHCh poster-shape-poster-LKBza meta-item-container-Tj0Ib poster-shape-poster-MEhNx button-container-zVLH6">
        <div class="poster-container-qkw48">
          <div class="poster-image-layer-KimPZ"><img class="poster-image-NiV7O" src="${posters[j]}" alt=""></div>
          ${n ? "" : `<div class="progress-bar-layer-LVYYi"><div class="progress-bar-w1rNN" style="width:${20+i*8}%"></div><div class="progress-bar-background-kyRgp"></div></div>`}
        </div><div class="title-bar-container-1Ba0x"><div class="title-label-VnEAc">${names[j]}</div></div></a>`;
    }).join("");
    return `<div class="board-row-CoJrZ meta-row-container-xtlB1 ${n ? "board-row-poster-QPQqC" : "continue-watching-row-ZiNSa"}">
      <div class="header-container-tR3Ev"><div class="title-container-Mkwnq">${label}</div>
      <a class="see-all-container-MoOtW button-container-zVLH6" href="#/discover" tabindex="-1"><div class="label-bytni">Ver tudo</div></a></div>
      <div class="meta-items-container-qcuUA">${movies}</div></div>`;
  }
  const route = document.querySelector(".route-content");
  route.innerHTML = `<div class="board-container-DTN_b"><div class="board-content-container-ToQTz main-nav-bars-container-wNjS5">
    <nav class="horizontal-nav-bar-ji5GB horizontal-nav-bar-container-Y_zvK">
      <div class="logo-container-jteMT"><img class="logo-oPx1q" alt="Kai" src="${svg(40,40,'<path fill="white" d="M4 4L36 20L4 36Z"/>')}"></div>
      <div class="search-bar-h60ja search-bar-container-asfq1">
        <div class="search-input-IQ0ZW"><div class="placeholder-label-XyrN_">Buscar ou colar link</div></div>
        <div class="submit-button-container-MImNa button-container-zVLH6" tabindex="0">${icon("icon-TkvAO","M10 3A7 7 0 1 1 9.9 3M15 15L21 21")}</div>
      </div>${actions}
    </nav>
    <nav class="vertical-nav-bar-qGRze vertical-nav-bar-container-UPAkA">
      ${tabs.map(([hash,label,path])=>`<a href="#/${hash}" title="${label}" class="nav-tab-button-tW6qT nav-tab-button-container-dYhs0 ${hash ? "" : "selected"}">${icon("icon-TzPrK",path)}<div class="label-BCz2f">${label}</div></a>`).join("")}
    </nav><div class="nav-content-container-zl9hQ"><div class="board-content-nPWv1">
      ${["Continuar assistindo","Filmes populares","Séries em destaque"].map(row).join("")}
    </div></div></div></div>`;

  // Capture native markup before the scripts insert their own controls.
  const stack = document.querySelector(".routes-container");
  const header = route.querySelector(".horizontal-nav-bar-ji5GB").outerHTML;
  window.changeRoute = async hash => {
    if (location.hash === hash) return;
    await new Promise(resolve => {
      window.addEventListener("hashchange", resolve, {once:true});
      location.hash = hash;
    });
  };
  // Tests intentionally commit each route in a separate browser task after
  // hashchange. This keeps the old React page mounted, including its header.
  window.commitRoute = () => {
    if (location.hash === "#/") {
      while (stack.children.length > 1) stack.lastElementChild.remove();
      return;
    }
    const page = document.createElement("div");
    page.className = "route-container";
    page.innerHTML = '<div class="route-content"></div>';
    const content = page.firstElementChild;
    if (location.hash.startsWith("#/player")) {
      content.innerHTML = `<div class="player-container-wIELK">
        <nav class="layer-qalDW nav-bar-layer-r9HT5 horizontal-nav-bar-container-Y_zvK">
          <div class="button-container-xT9_L button-container-zVLH6 back-button-container-lDB1N" tabindex="-1">${icon("icon-T8MU6","M16 3L7 12L16 21")}</div>
          <h2 class="title-DGh6h">Fronteira • Temporada 2 • Episódio 4 • O fim da estrada</h2>
          ${actions}</nav></div>`;
    } else {
      content.innerHTML = '<div class="main-nav-bars-container-wNjS5">' + header + '</div>';
      if (location.hash.startsWith("#/search")) {
        const search = content.querySelector(".search-bar-container-asfq1");
        search.classList.add("active");
        search.firstElementChild.outerHTML = '<input class="search-input-IQ0ZW" tabindex="-1" type="text">';
      }
    }
    stack.append(page);
  };
  document.querySelector(".search-bar-container-asfq1").onclick = () => { location.hash = "#/search"; };

  window.messages = [];
  window.chrome = window.chrome || {};
  const bridge = window.chrome.webview = new EventTarget();
  bridge.postMessage = input => window.messages.push(typeof input === "string" ? JSON.parse(input) : input);
  window.downloadEvent = (value, serialized = false) => {
    const data = {args:["mpv-prop-change", {name:"user-data/kai-download", data:value}]};
    bridge.dispatchEvent(new MessageEvent("message", {data:serialized ? JSON.stringify(data) : data}));
  };
  window.fixtureTitles = titles;
  window.mountHero = () => {
    const { State, UI } = window.HeroPlugin;
    Object.assign(State,{heroTitles:titles, isAutoRotating:false, isHeroDisabled:false});
    window.playTitle = window.showMoreInfo = (type,id) => { location.hash = "#/detail/" + type + "/" + id; };
    window.goToTitle = index => {
      State.currentIndex = (index+titles.length)%titles.length;
      UI.updateHeroContent(titles[State.currentIndex]);
    };
    window.nextTitle = () => goToTitle(State.currentIndex+1);
    window.previousTitle = () => goToTitle(State.currentIndex-1);
    UI.createHeroDirect();
  };
})();
