// Baldes soltos da abertura: sprite, x%, y%, tamanho, desfoque, profundidade. Deitado usa % da altura; em pé, da largura.
const SOLTAS = {
  deitado: [[0, 6, 50, 17, 0, 1], [2, 94, 47, 16, 0, 1], [4, 19, 78, 25, 0, 1.5], [1, 80, 76, 27, 0, 1.6], [6, 1, 91, 40, 7, 2.8], [5, 100, 88, 42, 7, 3], [7, 31, 95, 14, 0, .8], [3, 69, 97, 13, 0, .8], [5, 14, 59, 6, 2, .4], [7, 87, 61, 6, 2, .4], [3, 32, 70, 7, 1.5, .5], [6, 67.5, 71, 7, 1.5, .5]],
  retrato: [[0, 11, 57, 25, 0, 1], [1, 90, 53, 24, 0, 1], [4, 0, 87, 38, 4, 2.4], [5, 101, 84, 40, 4, 2.4], [3, 13, 67.5, 10, 0, .6], [2, 84, 65, 12, 0, .6]],
};

const $ = (s, r = document) => r.querySelector(s);
const el = (t, p = {}, ...f) => { const e = Object.assign(document.createElement(t), p); e.append(...f); return e; };
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const faixa = (v, a, b) => clamp((v - a) / (b - a));
const saiCubico = t => 1 - (1 - t) ** 3;
const suave = t => t * t * (3 - 2 * t);
const quica = t => 1 + 2.4 * (t - 1) ** 3 + 1.4 * (t - 1) ** 2;
const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;

/* ---------- um loop para a página inteira ---------- */
const lenis = !calmo && window.Lenis ? new window.Lenis({ lerp: 0.09, smoothWheel: true, wheelMultiplier: 0.9 }) : null;
document.addEventListener('click', e => {
  const a = e.target.closest('a[href^="#"]');
  const alvo = a && a.hash.length > 1 && $(a.hash);
  if (!alvo || !lenis) return;
  e.preventDefault(); andar(false); lenis.scrollTo(alvo, { duration: 1.8, offset: a.hash === '#loja' ? innerHeight * 0.3 : 0 }); alvo.tabIndex = -1; alvo.focus({ preventScroll: true });
});

/* ---------- palco ----------
   Progresso do download: 0.10–0.56 o filme baixa; 0.56–0.72 a internet morre e só ficam os olhos;
   0.66–0.82 a plateia desce e o player entra; 0.80–1.00 o filme toca. O prólogo fica antes disso. */
const palco = $('#inicio'), pino = $('#pino'), topo = $('#topo');
const abre = $('#c-abre'), conta = $('#c-conta'), caiu = $('#c-caiu'), noite = $('#noite'), malha = $('#malha');
const heroi = $('#heroi'), janela = $('#janela'), filme = $('video', janela), pct = $('#pct'), mib = $('#mib');
const mostrar = (e, o) => { e.style.opacity = o; e.style.visibility = o > 0.004 ? 'visible' : 'hidden'; };

let anterior = -1, tocando = false, retrato = false;
/* O capeta: corpo e rosto em imagens separadas. O rosto acompanha o cursor. */
const rosto = $('#olhar'); let olho = [0, 0], mira = [0, 0], caraAtual = 'feliz';
if (matchMedia('(hover: hover)').matches && !calmo) addEventListener('pointermove', e => {
  const r = heroi.getBoundingClientRect();
  mira = [clamp((e.clientX - r.left - r.width / 2) / innerWidth * 2.2, -1, 1), clamp((e.clientY - r.top - r.height / 2) / innerHeight * 1.8, -1, 1)];
}, { passive: true });
function capeta(p) {
  if (p > 0.74) return;
  const cara = p < 0.107 ? 'feliz' : p < 0.55 ? 'baixando' : p < 0.6 ? 'rindo' : 'surpresa';
  if (cara !== caraAtual) heroi.dataset.cara = caraAtual = cara;
  const dx = mira[0] - olho[0], dy = mira[1] - olho[1];
  if (Math.abs(dx) + Math.abs(dy) < 0.004) return;
  olho = [olho[0] + dx * 0.12, olho[1] + dy * 0.12];
  rosto.style.transform = `translate3d(${(olho[0] * 3.2).toFixed(2)}%,${(olho[1] * 3).toFixed(2)}%,0)`;
}

heroi.addEventListener('click', () => {
  Som.efeito('rosna');
  if (calmo) return; heroi.dataset.cara = 'rindo'; setTimeout(() => { heroi.dataset.cara = caraAtual; }, 1100);
  heroi.animate([{ scale: '1 1' }, { scale: '1.08 .9' }, { scale: '.95 1.09' }, { scale: '1 1' }], { duration: 520, easing: 'ease-out' });
});

/* Capetas soltos: seguem o cursor conforme a profundidade e caem quando o download começa. */
const caixa = $('#soltas'); let soltas = [], vento = [0, 0], chaveSoltas = '';
function semear() {
  const base = retrato ? L / 100 : A / 100;
  soltas = SOLTAS[retrato ? 'retrato' : 'deitado'].map(([f, x, y, t, b, prof], i) => {
    const im = el('img', { src: `media/a${f}.webp`, alt: '', width: 360, height: 360, draggable: false }), dentro = el('i', {}, im), e = el('span', { className: 'solta' + (b > 3 ? ' frente' : '') }, dentro);
    t *= 1.34; e.style.width = t * base + 'px'; if (b) im.style.filter = `blur(${b}px)`; im.style.animationDelay = 120 + i * 55 + 'ms'; dentro.style.animationDuration = 4.4 + acaso(i) * 3 + 's'; dentro.style.animationDelay = -acaso(i + 3) * 6 + 's';
    e.addEventListener('click', () => { if (!calmo) e.firstChild.firstChild.animate([{ transform: 'none' }, { transform: 'scale(1.7) rotate(-14deg)', filter: 'brightness(2.2)', offset: 0.18 }, { transform: 'scale(1.5) rotate(12deg)', filter: 'brightness(1.8)', offset: 0.4 }, { transform: 'none' }], { duration: 700, easing: 'cubic-bezier(.3,.7,.3,1)' }); });
    return { e, x: x / 100 * L - t * base / 2, y: y / 100 * A - t * base / 2, prof, i };
  });
  caixa.replaceChildren(...soltas.map(o => o.e)); chaveSoltas = '';
}
function soltar(p) {
  if (p > 0.1045) { if (chaveSoltas !== 'fora') { caixa.style.display = 'none'; chaveSoltas = 'fora'; } return; }
  const chave = `${p.toFixed(4)} ${vento[0].toFixed(3)} ${vento[1].toFixed(3)}`; if (chave === chaveSoltas) return;
  caixa.style.display = 'contents'; chaveSoltas = chave;
  for (const o of soltas) { const q = faixa(p, 0.012 + acaso(o.i + 1) * 0.03, 0.1), cai = calmo ? 0 : q * q * A * 1.25;
    o.e.style.transform = `translate3d(${o.x - vento[0] * o.prof * 16}px,${o.y - vento[1] * o.prof * 12 + cai}px,0) rotate(${calmo ? 0 : q * (o.i % 2 ? 80 : -80)}deg)`; if (calmo) o.e.style.opacity = 1 - q; }
}

/* Plateia: posições fixas por semente, tudo função do progresso. */
const lona = $('#plateia'), g = lona.getContext('2d');
const figuras = { a: [], b: [], e: [] };   // normal, olhando para cima e só o fogo do rosto
for (const k of 'abe') for (let i = 0; i < 8; i++) { const im = new Image(); im.src = `media/${k}${i}.webp`;
  im.decode().then(() => createImageBitmap(im)).then(b => { figuras[k][i] = b; sujo = true; }).catch(() => {}); }
const acaso = n => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

let baldes = [], L = 0, A = 0, T = 0, sujo = true, ultimo = -1;
function arrumar() {
  const d = Math.min(devicePixelRatio || 1, 2); L = pino.clientWidth; A = pino.clientHeight; retrato = L / A < 0.8; anterior = -1;
  lona.width = L * d; lona.height = A * d; g.setTransform(d, 0, 0, d, 0, 0);
  T = clamp(L * 0.135, 104, 210);
  const linhas = Math.max(3, Math.floor((A * 0.52 - T * 0.62) / (T * 0.74)) + 1), passo = T * 0.8, n = Math.ceil(L / passo) + 2; baldes = [];
  for (let l = 0; l < linhas; l++) for (let c = 0; c < n; c++) {
    const i = l * 53 + c, h = (l + 0.6 * acaso(i)) / linhas;            // l = 0 é a fila de baixo
    baldes.push({ x: (c - 0.5 + (l % 2) * 0.5) * passo + (acaso(i + 7) - 0.5) * T * 0.2, y: A - T * 0.20 - l * T * 0.74 + (acaso(i + 3) - 0.5) * T * 0.18,
      f: (c * 5 + l * 3) % 8, t: T * (1.42 + acaso(i + 9) * 0.24), quando: 0.11 + h * 0.42, l, fase: acaso(i + 5) * 6.28 });
  }
  baldes.sort((a, b) => b.l - a.l); semear(); sujo = true;
}
function plateia(p, tempo) {
  const desce = suave(faixa(p, 0.70, 0.80)), vivo = p > 0.79 && !calmo;
  // O corpo some no escuro e volta inteiro, mas sombreado, antes de a janela subir por trás.
  const corpo = 1 - suave(faixa(p, 0.595, 0.64)) + suave(faixa(p, 0.70, 0.74)), sombra = 0.42 * suave(faixa(p, 0.70, 0.74));
  if (!sujo && !vivo && Math.abs(p - ultimo) < 0.00005) return;
  sujo = false; ultimo = p; g.clearRect(0, 0, L, A);
  for (const o of baldes) {
    const t = faixa(p, o.quando, o.quando + 0.035); if (t <= 0) continue;
    const s = (calmo ? 1 : quica(t)) * o.t, pulo = calmo ? 0 : Math.sin(Math.PI * t) * T * 0.55;
    const y = o.y - pulo + desce * T * (1.07 + o.l * 0.02) + (vivo ? Math.sin(tempo / 420 + o.fase) * 2.5 : 0);
    if (y - s / 2 > A) continue;
    const noEscuro = p > 0.60, im = figuras[noEscuro ? 'b' : 'a'][o.f];
    if (im && corpo > 0.01) { g.globalAlpha = corpo; g.drawImage(im, o.x - s / 2, y - s / 2, s, s); }
    // Cada par de olhos acende na sua hora.
    const olhos = figuras.e[o.f], abre = faixa(p, 0.60 + acaso(o.fase) * 0.06, 0.615 + acaso(o.fase) * 0.06);
    if (olhos && noEscuro && corpo < 0.99 && abre > 0) { g.globalAlpha = abre; g.drawImage(olhos, o.x - s / 2, y - s / 2, s, s); }
  }
  g.globalAlpha = 1;
  if (sombra > 0) { g.globalCompositeOperation = 'source-atop'; g.fillStyle = `rgba(6,3,4,${sombra})`; g.fillRect(0, 0, L, A); g.globalCompositeOperation = 'source-over'; }
}

/* Fagulhas: sobem do fogo, mais delas conforme o download anda. */
const brasas = $('#fagulhas'), gb = brasas.getContext('2d'); let fag = [];
function soprar(p, tempo) {
  if (calmo || p > 0.70) return;
  if (brasas.width !== Math.round(L)) { brasas.width = Math.round(L); brasas.height = Math.round(A); fag = Array.from({ length: 110 }, (_, i) => ({ i, x: acaso(i + 40), v: 0.05 + acaso(i + 80) * 0.11, f: acaso(i + 120), t: 1 + acaso(i + 160) * 2.2 })); }
  gb.clearRect(0, 0, L, A); const n = 34 + Math.round(76 * faixa(p, 0.1, 0.55)), s = tempo / 1000;
  for (const o of fag.slice(0, n)) {
    const u = (o.f + s * o.v) % 1, x = (o.x + Math.sin(s * 0.7 + o.i) * 0.012 + u * 0.05) * L, y = A * (1.02 - u * 0.95), a = Math.sin(Math.PI * Math.min(1, u * 1.15)) * (0.55 + 0.45 * Math.sin(s * 9 + o.i * 3));
    if (a <= 0) continue; gb.globalAlpha = a; gb.fillStyle = u < 0.35 ? '#ffd27a' : u < 0.7 ? '#ff7a2a' : '#c9260c'; gb.fillRect(x, y, o.t, o.t * 1.6);
  }
}

function cena(p) {
  const some = faixa(p, 0.05, 0.1);
  mostrar(abre, 1 - some); abre.style.transform = `translate3d(0,${-some * 60}px,0)`; abre.inert = some > 0.6;
  const c = saiCubico(faixa(p, 0.12, 0.17)) * (1 - faixa(p, 0.575, 0.61)); mostrar(conta, c);
  const b = faixa(p, 0.13, 0.555); pct.textContent = Math.round(b * 100); mib.textContent = Math.round(b * 650);
  const luz = suave(faixa(p, 0.585, 0.63)); noite.style.opacity = luz; malha.style.transform = `scale(1.04,${1.02 + 0.55 * faixa(p, 0.08, 0.56)})`; malha.style.visibility = luz === 1 ? 'hidden' : 'visible';
  const q = saiCubico(faixa(p, 0.62, 0.65)) * (retrato ? 1 : 1 - faixa(p, 0.71, 0.74)); mostrar(caiu, q);
  const pactua = suave(faixa(qAgora, 0.42, 0.465)) * (1 - suave(faixa(qAgora, 0.505, 0.55))); // no pacto ele se levanta
  heroi.style.transform = `translate3d(0,${suave(faixa(p, 0.1, 0.2)) * 14 + suave(faixa(p, 0.52, 0.60)) * 90 - pactua * (retrato ? 34 : 44)}%,0) scale(${1 - 0.12 * faixa(p, 0.1, 0.5) + pactua * (retrato ? 0 : 0.22)}) rotate(${calmo ? 0 : Math.sin(p * 24) * 3}deg)`;
  heroi.style.visibility = p > 0.73 ? 'hidden' : 'visible';
  const j = saiCubico(faixa(p, 0.735, 0.82)); janela.style.visibility = 'visible'; // pintada já no carregamento, fora da tela
  if (calmo) janela.style.opacity = j; else janela.style.transform = `translate3d(0,${(1 - j) * A}px,0) scale(${0.9 + 0.1 * j})`;
}
function tocar(sim) {
  if (sim === tocando) return; tocando = sim;
  if (sim && !calmo) filme.play().catch(() => { tocando = false; }); else filme.pause();
}
/* ---------- a linha do tempo ----------
   O palco tem duas partes: o prólogo, que segura a abertura no lugar, e o download, que usa o progresso de sempre. */
const noPalco = q => q < 0.08 ? q / 0.08 * 0.105 : q < 0.5 ? 0.105 : 0.105 + (q - 0.5) / 0.5 * 0.895;
const sala = $('#sala'), camera = $('#camera'), balde = $('#balde'), corpoBalde = $('.corpo', balde), faceBalde = $('.face', balde), tvFilme = $('.tv video');
const contos = [...document.querySelectorAll('.conto')].map(e => ({ e, a: +e.dataset.de, b: +e.dataset.ate }));
function partir(raiz) { for (const h of raiz.querySelectorAll('h2')) { let n = 0; const t = h.textContent; h.setAttribute('aria-label', t); h.replaceChildren(...t.split(' ').flatMap(p => { const i = el('i', { textContent: p }), s = el('span', { className: 'pal', ariaHidden: 'true' }, i); i.style.setProperty('--n', n++); return [s, ' ']; })); } }
contos.forEach(o => partir(o.e));
function prologo(q) {
  const op = faixa(q, 0.07, 0.09) * (1 - suave(faixa(q, 0.425, 0.455))); mostrar(sala, op);
  for (const { e, a, b } of contos) { mostrar(e, faixa(q, a - 0.01, a + 0.01) * (1 - faixa(q, b - 0.012, b))); e.classList.toggle('viva', q > a - 0.004 && q < b); }
  if (op <= 0) { tvFilme.pause(); return; }
  const presa = q > 0.2, morta = q > 0.318; sala.classList.toggle('presa', presa); sala.classList.toggle('morta', morta);
  if (!presa && !calmo) { if (tvFilme.paused) tvFilme.play().catch(() => {}); } else if (!tvFilme.paused) tvFilme.pause();
  const perto = suave(faixa(q, 0.08, 0.31)) * 0.14 + suave(faixa(q, 0.315, 0.43)) * 1.15;
  const centro = suave(faixa(q, 0.315, 0.35)) * (retrato ? 12.500 : 18.500) * A / 100; // o balde vem para o meio da tela
  camera.style.transform = calmo ? '' : `translate3d(${(-vento[0] * 10 - centro).toFixed(1)}px,${(-vento[1] * 7 + faixa(q, 0.32, 0.43) * 5 * A / 100).toFixed(1)}px,0) scale(${(1 + perto).toFixed(4)})`;
  // Os chifres saem de trás da aba; os olhos acendem depois, falhando.
  const h = saiCubico(faixa(q, 0.333, 0.362)), y = (42 * (1 - h)).toFixed(1);
  corpoBalde.style.clipPath = `polygon(0 100%,0 ${y}%,34% ${y}%,34% 0,66% 0,66% ${y}%,100% ${y}%,100% 100%)`;
  const o = faixa(q, 0.352, 0.37); faceBalde.style.opacity = o <= 0 ? 0 : o < 1 ? (Math.sin(q * 5200) > 0 ? 1 : 0.15) : 1;
  corpoBalde.style.filter = `brightness(${(0.16 + 0.55 * o).toFixed(2)}) saturate(${(0.5 + 0.5 * o).toFixed(2)})`;
}

/* ---------- ato dois ---------- */
const PAISES = [['BR', 'Brasil'], ['AR', 'Argentina'], ['JP', 'Japão'], ['US', 'Estados Unidos'], ['KR', 'Coreia do Sul'], ['FR', 'França'], ['MX', 'México'], ['PT', 'Portugal']];
// cor, sprite do balde, título, texto, mídia real (v- é gravação), como entra, e para onde a lente anda [x%, y%, zoom]
const CENAS = [
  { placa: 1, cor: '#d23c08', rotulo: 'Locadora 666', h: 'Locadora 666', p: 'O balde tinha endereço. Sete fitas na estante e nenhuma multa por atraso.' },
  { cor: '#d23c08', s: 'g-inicio', rotulo: 'Início', h: 'Entre. Ele já sabia que você vinha.', p: 'O que está em alta, o que você deixou pela metade e uma busca que abre com Ctrl+K.', v: 'passeio', foto: 'app-inicio', alt: 'Passeio pelas seções do app', entra: 'fundo' },
  { cor: '#a8760a', s: 'a0', rotulo: 'Filmes', h: 'A prateleira não tem fim.', p: 'Role até cansar. Ordene por popularidade, nota ou ano, filtre por gênero ou deixe o dado escolher.', v: 'filmes', foto: 'app-filmes', alt: 'Catálogo de filmes rolando', entra: 'baixo' },
  { cor: '#0d6f86', s: 'a1', rotulo: 'Séries', h: 'Só mais um episódio.', p: 'Cada temporada em ordem, com data, cena e a marca do que você já viu. O próximo começa sozinho.', foto: 'app-episodios', alt: 'Lista de episódios de uma série', entra: 'lado', lente: [40, 55, 1.16] },
  { cor: '#bb1766', s: 'g-legendas', rotulo: 'Animes', h: 'Os animes ganharam estante própria.', p: 'Os mais populares, os que estão no ar, os sucessos de sempre e as melhores notas.', foto: 'app-animes', alt: 'Seção de animes do app', entra: 'cima', lente: [70, 30, 1.14] },
  { cor: '#128a40', s: 'g-downloads', rotulo: 'Popular no país', h: 'Veja o que o mundo está vendo.', p: 'Os mais populares de 59 países. Escolha um:', paises: 1, foto: 'pais-BR', alt: 'Filmes mais populares no Brasil', entra: 'gira' },
  { cor: '#6424c4', s: 'g-player', rotulo: 'Fontes', h: 'Digite um pedaço do nome.', p: '“2160p hevc”, “1080p bluray”, em qualquer ordem. A lista obedece na hora.', v: 'fontes', foto: 'app-fontes', alt: 'Busca filtrando as fontes de Sintel', entra: 'lado' },
  { cor: '#7d8a0a', s: 'g-addons', rotulo: 'Filtros', h: 'Ou peneire até sobrar a certa.', p: 'Qualidade, idioma, tamanho, seeds e origem, cada um com a sua contagem.', foto: 'app-fontes-filtros', alt: 'Painel com todos os filtros', entra: 'baixo', lente: [55, 62, 1.24] },
  { cor: '#0f8f78', s: 'a2', rotulo: 'Downloads', h: 'Agora ele trabalha.', p: 'Pause e retome de onde parou. Até o visor do videocassete conta a porcentagem.', v: 'baixando', foto: 'app-baixando', alt: 'Download em andamento', entra: 'tomba' },
  { cor: '#c96a1c', s: 'a3', rotulo: 'Legendas', h: 'Ele fala a sua língua.', p: 'Legendas do próprio arquivo ou dos seus addons, com atraso, tamanho e altura ajustáveis.', v: 'legendas', foto: 'app-player-legenda-ligada', alt: 'Escolha de legenda no player', entra: 'perto' },
  { cor: '#b30f26', s: 'g-lista', rotulo: 'Player suspenso', h: 'O filme vai junto.', p: 'Aperte I e o player encolhe para um canto, por cima de tudo. Continue fuçando a estante.', foto: 'app-suspenso-fundo', mini: 1, alt: 'Catálogo com o player suspenso por cima', entra: 'gira' },
  { cor: '#7d8a0a', s: 'a5', rotulo: 'Addons', h: 'Você escolhe os fornecedores.', p: 'Cole o link de um addon, importe da conta Stremio ou procure nos diretórios. O app não vem com filmes.', foto: 'app-addons', alt: 'Tela de addons', entra: 'cima', lente: [45, 40, 1.15] },
  { cor: '#d23c08', s: 'a6', rotulo: 'Bandeja', h: 'Nem fechar ele fecha.', p: 'Fica na bandeja baixando, avisa quando termina e liga junto com o Windows, se você mandar.', foto: 'app-ajustes', alt: 'Tela de ajustes', entra: 'lado', lente: [55, 45, 1.2] },
  { cor: '#6424c4', s: 'a7', rotulo: 'Celular e TV', h: 'Do sofá ao ônibus.', p: 'O Android já vem com o motor de torrent no app. Baixe no Wi-Fi e assista no caminho, mesmo sem internet.', foto: 'app-tv-foco', celulares: 1, alt: 'App com uma capa em foco, e duas telas do Android', entra: 'fundo' },
];
const loja = $('#loja'), vitral = $('#vitral'), caixaCenas = $('#cenas'), parede = $('.parede'), voa = $('#voa'), voaNome = $('span', voa), PASSO = 1.3;
loja.style.height = `${Math.round((CENAS.length - 0.5) * PASSO * 100 + 100)}svh`;
const foto = (n, alt = '') => el('img', { src: `media/${n}.webp`, alt, width: 1600, height: 1000, loading: 'lazy', decoding: 'async' });
const quadros = CENAS.map((c, i) => {
  const dizer = el('div', { className: 'dizer' }, el('h2', { textContent: c.h }), el('p', { textContent: c.p })); partir(dizer);
  const q = el('article', { className: 'quadro' + (c.placa ? ' placa' : i % 2 ? '' : ' vira') }, dizer), o = { c, q, dizer };
  if (c.placa) { o.pilha = el('div', { className: 'pilha', ariaHidden: 'true' }, ...[['Início', 'inicio'], ['Filmes', 'filmes'], ['Séries', 'series'], ['Animes', 'animes'], ['Minha lista', 'lista'], ['Downloads', 'downloads'], ['Catálogos', 'catalogos']].map(([t, m]) => el('span', {}, el('img', { src: `media/mascote/${m}.svg`, alt: '', decoding: 'async' }), t))); q.append(o.pilha); }
  else {
    const vidro = el('div', { className: 'vidro' }), app = o.app = el('div', { className: 'palcoapp' }, vidro); o.vidro = vidro;
    if (c.v) { o.v = el('video', { poster: `media/${c.foto}.webp`, muted: true, loop: true, playsInline: true, preload: 'none' }); o.v.setAttribute('aria-label', c.alt); vidro.append(o.v); }
    else { o.im = foto(c.foto, c.alt); o.im.className = 'lente'; vidro.append(o.im); }
    o.espia = el('img', { className: 'espia' + (c.celulares ? ' menor' : ''), src: `media/${c.s}.webp`, alt: '', width: 600, height: 600, loading: 'lazy' }); app.append(o.espia);
    o.espia.addEventListener('click', () => { Som.efeito('rosna'); if (!calmo) o.espia.animate([{ scale: '1' }, { scale: '1.25 .8' }, { scale: '.9 1.2' }, { scale: '1' }], 480); });
    if (c.mini) { o.v = el('video', { className: 'mini', poster: '', muted: true, loop: true, playsInline: true, preload: 'none' }); app.append(o.v); c.v = 'suspenso-mini'; }
    if (c.celulares) app.append(...[['and-animes', 'a', 'App no Android, seção de animes'], ['and-pais', 'b', 'App no Android, popular no país']].map(([n, k, alt]) => el('img', { className: 'celular ' + k, src: `media/${n}.webp`, alt, width: 620, height: 1343, loading: 'lazy' })));
    if (c.paises) { const caixaP = el('div', { className: 'paises', role: 'group', ariaLabel: 'País' }); dizer.append(caixaP);
      PAISES.forEach(([cod, nome], k) => { const b = el('button', { type: 'button', textContent: nome, id: 'pais-' + cod }); b.setAttribute('aria-pressed', !k); caixaP.append(b);
        b.addEventListener('click', async () => { Som.tocar('select-' + (k % 3 + 1)); [...caixaP.children].forEach(x => x.setAttribute('aria-pressed', x === b)); o.escolha = cod;
          const nova = new Image(); nova.src = `media/pais-${cod}.webp`; await nova.decode().catch(() => {}); if (o.escolha !== cod) return; o.im.src = nova.src; o.im.alt = `Filmes mais populares: ${nome}`; estragar();
          if (!calmo) vidro.animate([{ transform: 'rotateY(-70deg) scale(.9)' }, { transform: 'none' }], { duration: 620, easing: 'cubic-bezier(.16,1,.3,1)' }); }); }); }
    q.append(app);
  }
  caixaCenas.append(q); return o;
});
/** Como cada janela chega. a vai de 1 (fora) a 0 (no lugar). */
const ENTRADAS = {
  lado: (a, l) => `translate3d(${l * a * 88}vw,0,${-a * 500}px) rotateY(${-l * a * 62}deg)`,
  cima: a => `translate3d(0,${-a * 118}vh,0) rotateX(${a * 56}deg) rotateZ(${-a * 7}deg)`,
  baixo: a => `translate3d(0,${a * 116}vh,${-a * 300}px) rotateX(${-a * 58}deg)`,
  fundo: a => `translate3d(0,${-a * 8}vh,${-a * 5200}px) rotateZ(${a * 20}deg)`,
  perto: a => `translate3d(0,0,${a * 1150}px)`,
  gira: (a, l) => `translate3d(${l * a * 46}vw,0,${-a * 1500}px) rotateY(${l * a * 190}deg)`,
  tomba: (a, l) => `translate3d(${l * a * 60}vw,${a * 90}vh,0) rotateZ(${l * a * 50}deg)`,
};
let cenaLoja = -1, tempoRuim = 0;
function estragar() { if (calmo) return; vitral.classList.remove('ruim'); void vitral.offsetWidth; vitral.classList.add('ruim'); clearTimeout(tempoRuim); tempoRuim = setTimeout(() => vitral.classList.remove('ruim'), 400); }
function locadora() {
  const r = loja.getBoundingClientRect(), vh = vitral.clientHeight;
  if (r.top > vh || r.bottom < 0) { if (cenaLoja !== -1) { quadros.forEach(o => o.v?.pause()); cenaLoja = -1; } return; }
  const bruto = clamp(-r.top / (vh * PASSO), 0, CENAS.length - 1 + 0.45), k = Math.floor(bruto), t = k < CENAS.length - 1 ? suave(faixa(bruto - k, 0.52, 1)) : 0, pos = k + t, entra = clamp(r.top / vh);
  const atual = Math.round(pos);
  if (atual !== cenaLoja) { cenaLoja = atual; vitral.style.setProperty('--cor', CENAS[atual].cor); quadros.forEach((o, i) => { if (o.v) { if (Math.abs(i - atual) <= 1 && !o.v.src) o.v.src = `media/v-${o.c.v}.mp4`; if (i === atual && !calmo) { if (!o.c.mini) o.v.currentTime = 0; o.v.play().catch(() => {}); } else o.v.pause(); } if (o.im && Math.abs(i - atual) <= 1) o.im.loading = 'eager'; }); }
  const mx = calmo ? 0 : vento[0], my = calmo ? 0 : vento[1];
  parede.style.transform = `translate3d(${(-mx * 14 - pos * 3).toFixed(1)}px,${(-my * 10).toFixed(1)}px,0) scale(1.06)`;
  quadros.forEach((o, i) => {
    const u = pos - i - (i === 0 ? entra : 0), a = clamp(-u), s = clamp(u), l = i % 2 ? 1 : -1, ve = Math.abs(u) < 0.999;
    if (!ve) { if (o.ve !== false) { o.q.style.visibility = 'hidden'; o.q.classList.remove('viva'); o.ve = false; } return; }
    o.ve = true; o.q.style.visibility = 'visible'; o.q.classList.toggle('viva', Math.abs(u) < 0.45);
    o.dizer.style.opacity = clamp(1 - a * 2.6) * clamp(1 - s * 2.4); if (!calmo) o.dizer.style.transform = `translate3d(${(-l * s * 90).toFixed(1)}px,${(a * 60 - s * 40).toFixed(1)}px,0)`;
    if (o.pilha) { [...o.pilha.children].forEach((f, n) => { const e = calmo ? 1 : quica(faixa(bruto + 1 - entra, 0.62 + n * 0.045, 0.85 + n * 0.045)); f.style.transform = `translate3d(${s * (n - 3) * 24}vw,${(1 - e) * -90 + s * 60}vh,0) rotate(${((1 - e) * (n % 2 ? 50 : -50) + (acaso(n) - 0.5) * 5 + s * (n - 3) * 18).toFixed(2)}deg)`; }); return; }
    if (calmo) { o.app.style.opacity = clamp(1 - Math.abs(u) * 2); return; }
    const chega = ENTRADAS[o.c.entra](a, l), sai = `translate3d(${(-l * s * 30).toFixed(2)}vw,${(-s * 6).toFixed(2)}vh,${(-s * 2000).toFixed(0)}px) rotateY(${(l * s * 58).toFixed(2)}deg)`;
    o.app.style.transform = (a > 0 ? chega : sai) + ` rotateY(${(-l * 7 + mx * 6).toFixed(2)}deg) rotateX(${(2 - my * 5).toFixed(2)}deg)`;
    o.app.style.opacity = a > 0 ? (o.c.entra === 'perto' ? 1 - a * a : clamp(3 - a * 3)) : 1 - s ** 1.4;
    o.vidro.style.setProperty('--brilho', (1 - clamp((bruto - i + 0.3) / 0.9) * 2).toFixed(3));
    const surge = quica(faixa(1 - a, 0.72, 1)); o.espia.style.transform = `translate3d(0,${((1 - surge) * 90 - Math.sin(performance.now() / 700 + i) * 3).toFixed(2)}%,60px) rotate(${(l * 7 + mx * 7 + (1 - surge) * l * 60).toFixed(2)}deg) scale(${surge.toFixed(3)})`;
    if (o.c.lente) { const [x, y, z] = o.c.lente, f = 1 - suave(faixa(bruto - i, -0.45, 0.16)); // começa de perto e se afasta até a janela inteira caber
      o.im.style.transformOrigin = `${x}% ${y}%`; o.im.style.transform = `scale(${(1 + (z - 1) * f).toFixed(4)})`; }
  });
  // A fita da próxima cena atravessa a loja e entra no videocassete.
  const f = faixa(t, 0.06, 0.94); if (f > 0 && f < 1 && !calmo) { const d = k + 1, l = d % 2 ? -1 : 1, e = saiCubico(faixa(f, 0, 0.6)), some = faixa(f, 0.66, 1); if (voaNome.textContent !== CENAS[d].rotulo) voaNome.textContent = CENAS[d].rotulo;
    voa.style.visibility = 'visible'; voa.style.opacity = 1 - some ** 3; voa.style.transform = `translate3d(${((1 - e) * l * 70).toFixed(2)}vw,${((1 - e) * -52 - 9 + some * 9).toFixed(2)}vh,0) rotate(${((1 - e) * l * 64).toFixed(1)}deg) scale(${(1 - some * 0.45).toFixed(3)},${(1 - some * 0.8).toFixed(3)})`; } else voa.style.visibility = 'hidden';
}

/* ---------- cenas, relógio e som ---------- */
const PALCO = [[0, 'Abertura', '23:46'], [0.13, 'Sexta', '23:47'], [0.25, 'Travou', '23:52'], [0.38, 'Os olhos', '00:00'], [0.475, 'O pacto', '00:01'], [0.66, 'Baixando', '00:06'], [0.815, 'Sem internet', '00:13'], [0.975, 'O filme', '00:14']];
const paginaY = e => e.getBoundingClientRect().top + scrollY;
const contrato = $('#contrato'), pacto = $('#pacto'), fim = $('#baixar'); let marcos = [];
function medir() {
  const vh = pino.clientHeight, y0 = paginaY(palco), curso = palco.offsetHeight - vh, y1 = paginaY(loja);
  marcos = [...PALCO.map(([q, nome, hora]) => ({ y: y0 + q * curso, nome, hora })),
    ...CENAS.map((c, i) => ({ y: y1 + (i + 0.28) * PASSO * vh, nome: c.rotulo, hora: `00:${String(15 + i * 3).padStart(2, '0')}` })),
    { y: paginaY(contrato) - 40, nome: 'O contrato', hora: '03:33' }, { y: paginaY(pacto), nome: 'A assinatura', hora: '04:44' }, { y: paginaY(fim), nome: 'Apague a luz', hora: '06:66' }];
}
const SEG = { 0: 'abcdef', 1: 'bc', 2: 'abged', 3: 'abgcd', 4: 'fgbc', 5: 'afgcd', 6: 'afgedc', 7: 'abc', 8: 'abcdefg', 9: 'abcdfg' };
const TRACO = { a: 'M4 2h14l-3 4H7Z', b: 'M20 4v14l-4-3V8Z', c: 'M20 22v14l-4-4v-7Z', d: 'M4 38h14l-3-4H7Z', e: 'M2 22v14l4-4v-7Z', f: 'M2 4v14l4-3V8Z', g: 'M4 20l3-2h8l3 2-3 2H7Z' };
function horas(h) { $('#relogio').innerHTML = [...h].map((ch, i) => { const x = [0, 29, 58, 73, 102][i]; return ch === ':' ? `<g fill="#ff2b34"><rect x="${x + 3}" y="11" width="5" height="5"/><rect x="${x + 3}" y="25" width="5" height="5"/></g>` : `<g transform="translate(${x},0)">${Object.keys(TRACO).map(s => `<path d="${TRACO[s]}" fill="${SEG[ch].includes(s) ? '#ff2b34' : '#33090c'}"/>`).join('')}</g>`; }).join(''); }
const ENTROU = {
  1: () => Som.efeito('letreiro'), 2: () => { Som.tocar('error', 0.7); }, 3: () => { Som.efeito('tv'); setTimeout(() => Som.efeito('coracao'), 700); }, 4: () => { Som.efeito('chama'); Som.efeito('coro'); }, 7: () => Som.efeito('fita'),
  22: () => Som.efeito('risco'), 23: () => Som.efeito('coracao'), 24: () => Som.efeito('coro', 82),
};
const baldeCena = PALCO.length; let cenaAgora = -1, qAgora = 0;
window.clima = () => { // volumes do fundo, conforme o ponto da história
  const n = cenaAgora, morta = qAgora > 0.318;
  if (n < 1) return { fogo: 0.34, grave: 0.1 };
  if (n < 4 && qAgora < 0.43) return morta ? { grave: 0.34 } : { motor: 0.18, chiado: qAgora > 0.2 ? 0.05 : 0.012, grave: 0.08 };
  if (n < 6 && qAgora < 0.768) return { fogo: 0.3 + 0.5 * faixa(qAgora, 0.5, 0.75), grave: 0.16 };
  if (n < 7) return { grave: 0.26 };
  if (n < baldeCena + CENAS.length) return { motor: 0.2, grave: 0.07 };
  return n === 23 ? { fogo: 0.5, grave: 0.3 } : { fogo: 0.3, grave: 0.14 };
};
function narrar(y) {
  let n = 0; for (let i = 1; i < marcos.length; i++) { const meio = i < baldeCena || i > baldeCena ? marcos[i - 1].y + (marcos[i].y - marcos[i - 1].y) * 0.5 : marcos[i].y - pino.clientHeight * 0.5; if (y >= meio) n = i; }
  if (n !== cenaAgora) { const antes = cenaAgora; cenaAgora = n; const m = marcos[n]; horas(m.hora); $('#rotulo').textContent = m.nome;
    if (antes >= 0) { if (n >= baldeCena && n < baldeCena + CENAS.length) { Som.efeito(n === baldeCena ? 'letreiro' : 'fita', 0, 260); estragar(); } else ENTROU[n]?.(); } }
  Som.ambiente(clima());
}

/* ---------- o videocassete ---------- */
const botaoPlay = $('#play'), botaoSom = $('#som'), deque = $('#deque'); let andando = false, antesQuadro = 0;
const irPara = (y, op = {}) => lenis ? lenis.scrollTo(y, { duration: 1.5, ...op }) : scrollTo(0, y);
function andar(sim) { andando = sim && !!lenis; botaoPlay.setAttribute('aria-pressed', andando); $('span', botaoPlay).textContent = andando ? 'Pausa' : 'Play'; }
async function som(sim) { const s = await Som.alternar(sim); botaoSom.setAttribute('aria-pressed', s); $('span', botaoSom).textContent = s ? 'Som ligado' : 'Ligar o som'; if (s) Som.ambiente(clima()); return s; }
botaoSom.addEventListener('click', async () => { if (await som()) Som.tocar('toggle-liga-1'); });
$('#dar-play').addEventListener('click', async () => { await som(true); Som.efeito('fita'); Som.efeito('chama'); if (lenis) setTimeout(() => andar(true), 500); else irPara(marcos[1].y); });
botaoPlay.addEventListener('click', () => { Som.tocar('tap-forte-1'); if (scrollY > marcos.at(-1).y - 40) { rebobinar(); return; } andar(!andando); });
const saltar = passo => { andar(false); Som.tocar('tap-' + (passo > 0 ? 1 : 2)); irPara(marcos[clamp(cenaAgora + passo, 0, marcos.length - 1)].y, { duration: 1.3 }); };
$('#volta').addEventListener('click', () => saltar(-1)); $('#avanca').addEventListener('click', () => saltar(1));
for (const t of ['wheel', 'touchstart']) addEventListener(t, e => { if (andando && !e.target.closest?.('.deque')) andar(false); }, { passive: true });
addEventListener('keydown', e => { if (e.target.closest?.('button,a,input')) return; if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { e.preventDefault(); saltar(e.key === 'ArrowRight' ? 1 : -1); } else if (andando && /^(Arrow|Page|Home|End| |Esc)/.test(e.key)) andar(false); });
function rebobinar() { andar(false); Som.efeito('rebobina'); document.documentElement.classList.add('rebobinando'); irPara(0, { duration: calmo ? 0 : 2.2, lock: true, easing: t => 1 - (1 - t) ** 2 }); setTimeout(() => document.documentElement.classList.remove('rebobinando'), calmo ? 0 : 2150); }
$('#rebobinar').addEventListener('click', rebobinar);
document.addEventListener('pointerover', e => { const b = e.target.closest?.('button,.botao'); if (b && !b.contains(e.relatedTarget) && e.pointerType === 'mouse') Som.tocar('tap-leve-' + (1 + Math.round(Math.random())), 0.25); });

/* ---------- um quadro ---------- */
let caidos = 0, pAntes = 0, qCena = -1;
function quadro(tempo) {
  const dt = Math.min(60, tempo - antesQuadro); antesQuadro = tempo;
  if (andando) { const fimY = document.documentElement.scrollHeight - innerHeight; if (lenis.scroll >= fimY - 2) andar(false); else lenis.scrollTo(lenis.scroll + innerHeight * 0.215 * dt / 1000, { immediate: true }); }
  lenis?.raf(tempo);
  const r = palco.getBoundingClientRect(), vh = pino.clientHeight, dentro = r.bottom > 0;
  const q = clamp(-r.top / Math.max(1, r.height - vh)), p = noPalco(q); qAgora = q;
  vento[0] += (mira[0] - vento[0]) * 0.07; vento[1] += (mira[1] - vento[1]) * 0.07;
  if (dentro) {
    prologo(q); if (Math.abs(q - qCena) > 0.00003 || anterior < 0) { qCena = q; anterior = p; cena(p); }
    if (q < 0.09 || q > 0.42) { capeta(p); soltar(p); soprar(p, tempo); plateia(p, tempo); }
    // Cada balde que cai estoura uma pipoca; perto do fim elas viram enxurrada.
    const n = Math.floor(faixa(p, 0.13, 0.555) * 90); if (n > caidos && p > pAntes) Som.efeito('estouro', n / 90, 45); caidos = n;
    if (pAntes < 0.555 && p >= 0.555) Som.tocar('success-forte', 0.8); if (pAntes < 0.59 && p >= 0.59) Som.efeito('apaga', 0, 2000); pAntes = p;
  } else pAntes = 1;
  locadora(); queimar(dt); desenharFila(tempo); narrar(scrollY);
  tocar(dentro && p > 0.66 && r.bottom > vh * 0.3);
  topo.classList.toggle('solido', fim.getBoundingClientRect().top < 72 || contrato.getBoundingClientRect().top < 72);
  topo.classList.toggle('abertura', p < 0.09); deque.classList.toggle('fora', q < 0.02);
  requestAnimationFrame(quadro);
}

/* ---------- ato três ---------- */
const pergaminho = $('.pergaminho');
if ('IntersectionObserver' in window && !calmo) { pergaminho.classList.add('surge'); const ve = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add('escrito'); Som.efeito('risco', 0, 300); ve.unobserve(e.target); } }), { rootMargin: '0px 0px -14% 0px' }); pergaminho.querySelectorAll('dl>div').forEach(e => ve.observe(e)); }
const segura = $('#segura'), enche = $('#enche'), tinta = $('#tinta'), fogoPacto = $('#brasa'); let tintaV = 0, apertado = false, assinado = false, calaTensao = () => {}, tintaAntes = -1;
function apertar(sim) { if (assinado || apertado === sim) return; apertado = sim; calaTensao(); calaTensao = sim ? Som.tensao() : () => {}; }
let jaAssinado = false; // o clique que termina a assinatura não pode também pular a cena
segura.addEventListener('pointerdown', e => { jaAssinado = assinado; andar(false); segura.setPointerCapture(e.pointerId); apertar(true); });
for (const t of ['pointerup', 'pointercancel', 'blur']) segura.addEventListener(t, () => apertar(false));
segura.addEventListener('contextmenu', e => e.preventDefault());
segura.addEventListener('keydown', e => { if (e.key !== ' ' && e.key !== 'Enter') return; if (!e.repeat) jaAssinado = assinado; if (!jaAssinado) { e.preventDefault(); andar(false); apertar(true); } }); segura.addEventListener('keyup', e => { if (!jaAssinado) e.preventDefault(); apertar(false); });
segura.addEventListener('click', e => { if (assinado) { if (jaAssinado || e.detail === 0) irPara(marcos.at(-1).y); } else if (e.detail === 0 && !apertado) tintaV = 1; }); // leitor de tela não consegue segurar
function queimar(dt) {
  if (!assinado) tintaV = clamp(tintaV + (apertado ? dt / 1900 : tintaV >= 1 ? 0 : -dt / 800));
  if (tintaV !== tintaAntes) { tintaAntes = tintaV; tinta.style.strokeDashoffset = 1 - tintaV; enche.style.transform = `scaleX(${tintaV})`; fogoPacto.style.transform = `scaleY(${0.5 + tintaV * 0.9})`; fogoPacto.style.opacity = 0.55 + tintaV * 0.45; }
  if (tintaV >= 1 && !assinado) { assinado = true; apertado = false; calaTensao(); Som.efeito('selo'); pacto.classList.add('assinado'); $('#pacto-titulo').textContent = 'Negócio fechado.'; $('#pacto-texto').textContent = 'Ele baixa. Você assiste. Ninguém mais trava em 12%.'; $('span', segura).textContent = 'Agora apague a luz'; }
}

new ResizeObserver(() => { arrumar(); medir(); }).observe(pino); new ResizeObserver(medir).observe(document.body); arrumar(); medir();
{ const t = el('canvas', { width: 180, height: 180 }), x = t.getContext('2d'), d = x.createImageData(180, 180); for (let i = 0; i < d.data.length; i += 4) { d.data[i] = d.data[i + 1] = d.data[i + 2] = Math.random() * 255; d.data[i + 3] = 255; } x.putImageData(d, 0, 0); $('.grao').style.backgroundImage = `url(${t.toDataURL()})`; }

/* Fechamento: a plateia sobe quando aparece e pula por onde o cursor passa. */
const fila = $('#fila'), gf = fila.getContext('2d'); let claro = 1, alvoLuz = 1, gente = [], FL = 0, FA = 0, FT = 0, filaVista = false, filaSuja = true;
function arrumarFila() {
  const d = Math.min(devicePixelRatio || 1, 2); FL = fila.clientWidth; FA = fila.clientHeight; fila.width = FL * d; fila.height = FA * d; gf.setTransform(d, 0, 0, d, 0, 0);
  FT = clamp(FL * 0.125, 104, 230); const antes = gente.length > 0; gente = [];
  const passo = FT * 0.82, n = Math.ceil(FL / passo) + 2, linhas = Math.max(2, Math.floor((FA - FT * 1.15) / (FT * 0.72)) + 1);
  for (let l = linhas - 1; l >= 0; l--) for (let c = 0; c < n; c++) { const i = l * 41 + c + 11;
    gente.push({ x: (c - 0.5 + (l % 2) * 0.5) * passo + (acaso(i) - 0.5) * FT * 0.18, y: FA - FT * 0.22 - l * FT * 0.72 + (acaso(i + 2) - 0.5) * FT * 0.14, t: FT * (1.4 + acaso(i + 4) * 0.24), f: (c * 3 + l * 5) % 8, salto: -1, sobe: antes || calmo ? -9999 : 0, atraso: acaso(i + 6) * 420 + (linhas - l) * 60 }); }
  filaSuja = true;
}
function pular(x, y, raio, onda) {
  if (calmo) return; const agora = performance.now();
  for (const o of gente) { const d = Math.hypot(o.x - x, (o.y - y) * 1.1); if (d < raio && agora > o.salto + 620) { o.salto = agora + d * onda; Som.efeito('estouro', Math.random(), 60); } }
}
function desenharFila(tempo) {
  if (!filaVista) return; let ativo = false; const agora = performance.now();
  for (const o of gente) if (!o.sobe) { o.sobe = agora + o.atraso; }
  if (claro !== alvoLuz) { claro += (alvoLuz - claro) * (calmo ? 1 : 0.09); if (Math.abs(claro - alvoLuz) < 0.01) claro = alvoLuz; filaSuja = true; }
  if (!filaSuja && !gente.some(o => agora < o.salto + 640 || agora < o.sobe + 760)) return; filaSuja = false;
  gf.clearRect(0, 0, FL, FA);
  for (const o of gente) {
    const s = clamp((agora - o.sobe) / 700), j = clamp((agora - o.salto) / 600), alto = j > 0 && j < 1 ? Math.sin(Math.PI * j) : 0;
    const im = figuras[alto > 0.08 || claro < 0.99 ? 'b' : 'a'][o.f]; if (!im) { filaSuja = true; continue; }
    const y = o.y + (1 - quica(s)) * FA * 0.7 - alto * FT * 0.42, k = 1 + alto * 0.07;
    gf.globalAlpha = claro; gf.drawImage(im, o.x - o.t * k / 2, y - o.t * k / 2, o.t * k, o.t * k);
    if (claro < 1 && figuras.e[o.f]) { gf.globalAlpha = 1 - claro; gf.drawImage(figuras.e[o.f], o.x - o.t * k / 2, y - o.t * k / 2, o.t * k, o.t * k); }
  }
}
const naFila = e => { const r = fila.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
fila.addEventListener('pointermove', e => { if (e.pointerType === 'mouse') pular(...naFila(e), FT * 0.6, 0.4); });
fila.addEventListener('click', e => pular(...naFila(e), 1e5, 0.7));
const luzBotao = $('#luz');
luzBotao.addEventListener('click', () => {
  const apagar = alvoLuz === 1; Som.tocar(apagar ? 'toggle-desliga-1' : 'toggle-liga-1'); if (apagar) Som.efeito('trovao', 0); alvoLuz = apagar ? 0 : 1; $('#baixar').classList.toggle('apagado', apagar);
  luzBotao.setAttribute('aria-pressed', apagar); luzBotao.textContent = apagar ? 'Acender a luz' : 'Apagar a luz';
});
new ResizeObserver(arrumarFila).observe(fila);
new IntersectionObserver(es => { filaVista = es.at(-1).isIntersecting; }, { threshold: 0.12 }).observe(fila);

// Com a página parada, prepara as imagens das cenas seguintes uma a uma: a primeira entrada não engasga.
addEventListener('load', async () => {
  const folga = () => new Promise(k => window.requestIdleCallback ? requestIdleCallback(k, { timeout: 900 }) : setTimeout(k, 60));
  for (const im of document.querySelectorAll('#palco img, #loja img')) { await folga(); im.loading = 'eager'; await im.decode().catch(() => {}); }
});

requestAnimationFrame(quadro);
