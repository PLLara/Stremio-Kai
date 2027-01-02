"""Filma e fotografa o aplicativo de verdade para a página.

uso: py -3 telas_app.py kai-native.exe saida cena [cena...]
O app roda numa pasta isolada, com um addon local que lista só filmes livres da Blender.
"""
import http.server, json, os, queue, shutil, sys, tempfile, threading, time
import ctypes as c, subprocess as sp
from pathlib import Path
from urllib.parse import unquote
AQUI = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(AQUI / "native"))
EXE, SAIDA, CENAS = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3:]
ESCALA = float(os.environ.get("ESCALA", "1.25")); W, H = map(int, os.environ.get("JANELA", "1280x800").split("x"))
sys.argv = [sys.argv[0], str(EXE), str(ESCALA)]
from test_player import u, wait, windows, size, click, key, capture, ffmpeg, drag
from test_extras import main_window, mini
from layout_locadora import Layout
L = Layout(W, H)
SAIDA.mkdir(parents=True, exist_ok=True)

FILMES = {
    "tt1727587": ("Sintel", 2010, 15, "7.4", "Uma garota solitária procura o filhote de dragão que virou seu único amigo."),
    "tt1254207": ("Big Buck Bunny", 2008, 10, "6.4", "Um coelho gigante e pacato resolve dar uma lição em três roedores valentões."),
    "tt2285752": ("Tears of Steel", 2012, 12, "5.5", "Guerreiros e cientistas se reúnem em Amsterdã para salvar o mundo de robôs."),
}
def ficha(i, **mais):
    n, ano, dur, nota, plot = FILMES[i]
    b = "https://images.metahub.space"
    return dict(id=i, kind="movie", name=n, info=f"Filme   •   {ano}   •   {dur} min   •   IMDb {nota}", plot=plot, genres="Animação  ·  Curta  ·  Fantasia",
                poster=f"{b}/poster/medium/{i}/img", background=f"{b}/background/medium/{i}/img", provider="Cinemeta") | mais
def versoes(i):
    n, ano = FILMES[i][0].replace(" ", "."), FILMES[i][1]; r = []
    for k, (q, fonte, cod, extra, gb, gente) in enumerate([
        ("2160p", "WEB-DL", "HEVC", "HDR10.DUAL.PT-BR", 6.8, 214), ("2160p", "BluRay", "x265", "DV.REMUX", 11.2, 96), ("2160p", "WEB-DL", "AV1", "HDR10", 3.1, 61),
        ("1080p", "WEB-DL", "H264", "DUAL.PT-BR", 1.9, 402), ("1080p", "BluRay", "x264", "DTS", 2.4, 318), ("1080p", "BluRay", "x265", "DDP5.1", 1.2, 150),
        ("1080p", "WEBRip", "HEVC", "LEGENDADO", .9, 88), ("720p", "WEB-DL", "x264", "DUAL.PT-BR", .7, 173), ("720p", "BluRay", "x264", "AAC", .8, 120), ("480p", "DVDRip", "XviD", "DUBLADO", .4, 37)]):
        for g, grupo in enumerate(("ACERVO", "CINECLUBE", "LIVRE")):
            nome = f"{n}.{ano}.{q}.{fonte}.{extra}.{cod}-{grupo}"
            r.append({"infoHash": f"{k * 3 + g + 1:040x}", "fileIdx": 0, "name": f"{grupo.title()}\n{q}", "description": f"{nome}\n👤 {max(3, gente // (g + 1))} 💾 {gb + g * .1:.1f} GB"})
    nome = f"{n}.{ano}.1080p.WEB-DL.DUAL.PT-BR.H264-DIRETO.mp4"
    r.insert(0, {"url": URL + "/filme.mp4", "name": "Cinema livre\n1080p", "description": nome, "behaviorHints": {"filename": nome, "videoSize": VIDEO.stat().st_size}})
    return r
MANIFESTO = {"id": "org.cinema.livre", "name": "Cinema livre", "version": "1.0.0", "description": "Curtas de código aberto da Blender.", "types": ["movie"], "idPrefixes": ["tt"], "catalogs": [], "resources": ["stream", "subtitles"]}
FALAS = ["O que te traz à terra dos guardiões?", "Estou procurando alguém.", "Alguém muito querido?", "Um dragão."]
def srt():
    t = lambda s: f"{s // 3600:02}:{s // 60 % 60:02}:{s % 60:02},000"
    return "\n\n".join(f"{i + 1}\n{t(i * 4)} --> {t(i * 4 + 4)}\n{FALAS[i % 4]}" for i in range(220)).encode()
http.server.ThreadingHTTPServer.handle_error = lambda *a: None
class Loja(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"; ritmo = 0
    def log_message(self, *a): pass
    def do_GET(self):
        p = unquote(self.path); mime = "application/json"; cod, ex = 200, {}
        if p == "/manifest.json": d = MANIFESTO
        elif p.startswith("/stream/"): i = p.split("/")[3].split(".")[0]; d = {"streams": versoes(i) if i in FILMES else []}
        elif p.startswith("/subtitles/"): d = {"subtitles": [{"id": str(k), "lang": a, "label": b, "url": URL + "/l.srt"} for k, (a, b) in enumerate((("pob", "Português (Brasil)"), ("eng", "English"), ("spa", "Español"), ("jpn", "日本語")))]}
        elif p == "/l.srt": d = srt(); mime = "text/plain"
        elif p == "/filme.mp4": return self.filme()
        else: return self.send_error(404)
        d = d if isinstance(d, bytes) else json.dumps(d).encode(); self.cabeca(cod, mime, len(d), ex); self.wfile.write(d)
    def cabeca(self, cod, mime, n, ex):
        self.send_response(cod); self.send_header("Content-Type", mime); self.send_header("Content-Length", str(n))
        for k, v in ex.items(): self.send_header(k, v)
        self.end_headers()
    def filme(self):
        n = VIDEO.stat().st_size; r = self.headers.get("Range"); a, b = 0, n - 1
        if r: x, y = r.split("=")[1].split("-"); a = int(x); b = int(y) if y else b
        self.cabeca(206 if r else 200, "video/mp4", b - a + 1, {"Accept-Ranges": "bytes"} | ({"Content-Range": f"bytes {a}-{b}/{n}"} if r else {}))
        try:
            with open(VIDEO, "rb") as f:
                f.seek(a); falta = b - a + 1
                while falta > 0:
                    d = f.read(min(1 << 18, falta)); falta -= len(d); self.wfile.write(d)
                    if Loja.ritmo: time.sleep(len(d) / Loja.ritmo)
        except OSError: pass

class Fita:
    """Grava a janela em vídeo enquanto o bloco roda."""
    def __init__(self, h, nome, largura=1280, crf=25): self.h, self.nome, self.largura, self.crf = h, nome, largura, crf
    def __enter__(self):
        w, a = size(self.h)
        self.p = sp.Popen([str(ffmpeg), "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr0", "-s", f"{w}x{a}", "-use_wallclock_as_timestamps", "1", "-i", "-",
            "-vf", f"fps=30,scale={self.largura}:-2:flags=lanczos", "-c:v", "libx264", "-preset", "slow", "-crf", str(self.crf), "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-an", str(SAIDA / f"{self.nome}.mp4")], stdin=sp.PIPE)
        self.fim = False; self.n = 0; self.t = threading.Thread(target=self.roda); self.t.start(); return self
    def roda(self):
        u.SetThreadDpiAwarenessContext(c.c_void_p(-4)); g = c.windll.gdi32; w, a = size(self.h); dc = u.GetDC(self.h); alvo = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, a); g.SelectObject(alvo, b); d = c.create_string_buffer(w * a * 4)
        while not self.fim:
            t = time.perf_counter(); u.PrintWindow(self.h, alvo, 3); g.GetBitmapBits(b, len(d), d); self.p.stdin.write(d.raw); self.n += 1
            time.sleep(max(0, 1 / 30 - (time.perf_counter() - t)))
        g.DeleteObject(b); g.DeleteDC(alvo); u.ReleaseDC(self.h, dc)
    def __exit__(self, *a): self.fim = True; self.t.join(); self.p.stdin.close(); self.p.wait(); print(self.nome, self.n, "quadros", flush=True)
def foto(h, nome, d=.4): time.sleep(d); capture(h, SAIDA / f"{nome}.png"); print(nome, flush=True)
def mover(h, x, y): u.PostMessageW(h, 0x200, 0, round(x * ESCALA) | (round(y * ESCALA) << 16))
def roda(h, x, y, n, ritmo=.05):
    for _ in range(abs(n)): mover(h, x, y); u.PostMessageW(h, 0x20a, (120 if n > 0 else -120) << 16, 0); time.sleep(ritmo)
def escreve(h, texto, ritmo=.16):
    for ch in texto:
        v = ord(ch.upper()) if ch.isalnum() else {" ": 0x20, "-": 0xBD, ".": 0xBE}[ch]; s = u.MapVirtualKeyW(v, 0) << 16
        u.PostMessageW(h, 0x100, v, s | 1); u.PostMessageW(h, 0x101, v, s | 0xC0000001); time.sleep(ritmo)

def abrir(cena, base, extra):
    si = sp.STARTUPINFO(); si.dwFlags |= 1; si.wShowWindow = 8
    p = sp.Popen([str(EXE)], cwd=base, env=dict(os.environ, LOCALAPPDATA=str(base), USERPROFILE=str(base), SLINT_SCALE_FACTOR=str(ESCALA), **extra), startupinfo=si)
    h = wait(lambda: main_window(p.pid), "sem janela"); wait(lambda: u.IsWindowVisible(h), "oculta"); time.sleep(.8)
    u.SetWindowPos(h, 0, 0, 0, round(W * ESCALA), round(H * ESCALA), 0x16); time.sleep(3.2); return p, h

# ---------------- cenas ----------------
def inicio(p, h, base):
    foto(h, "inicio", 1.5); mover(h, *Layout(W, H, True).recent(0)); foto(h, "inicio-foco")
def passeio(p, h, base):
    for t in (1, 2, 8, 3, 4, 0): click(h, *L.tape(t)); time.sleep(2.6)     # aquece as capas
    with Fita(h, "passeio"):
        time.sleep(.7)
        for t in (1, 2, 8, 3, 4, 5, 0): click(h, *L.tape(t)); time.sleep(1.05)
def filmes(p, h, base):
    click(h, *L.tape(1)); foto(h, "filmes", 4)
    roda(h, 760, 600, -46); time.sleep(4); roda(h, 760, 600, 60); time.sleep(1)
    with Fita(h, "filmes"): time.sleep(.4); roda(h, 760, 600, -46, .09); time.sleep(.5)
    foto(h, "filmes-baixo", .2)
def series(p, h, base):
    click(h, *L.tape(2)); foto(h, "series", 4); click(h, *Layout(W, H, True).card(1)); foto(h, "episodios", 4)
def animes(p, h, base):
    click(h, *L.tape(8)); foto(h, "animes", 4.5); click(h, *Layout(W, H, True).card(0)); foto(h, "anime-episodios", 4)
def paises(p, h, base):
    from PIL import Image
    click(h, *L.tape(1)); time.sleep(2); foto(h, "ordem-0")
SETA = float(os.environ.get("SETA", "0")), float(os.environ.get("SETAY", "0"))
def pais(p, h, base):
    click(h, *L.tape(1)); time.sleep(1.5); click(h, *SETA); foto(h, "pais-BR", 4.5)
    x, y = map(float, os.environ["LISTA"].split(","))
    with Fita(h, "paises"):
        time.sleep(.5); click(h, x, y); time.sleep(.8)
        for _ in range(3): key(h, 0x22)
        key(h, 0x24); time.sleep(.3); key(h, 27)
    import re
    from itertools import takewhile
    cods = re.findall(r'\("([A-Z]{2})", "', (AQUI / "native/src/pais.rs").read_text("utf8"))
    atual = cods.index("BR")
    for alvo in tuple(os.environ.get("PAISES", "JP US KR FR MX PT").split()):
        click(h, x, y); time.sleep(.2); k = cods.index(alvo)
        for _ in range(abs(k - atual)): u.PostMessageW(h, 0x100, 0x28 if k > atual else 0x26, 1); u.PostMessageW(h, 0x101, 0x28 if k > atual else 0x26, 0xC0000001); time.sleep(.03)
        key(h, 13); atual = k; foto(h, "pais-" + alvo, 4)
def ate_fontes(h, i=0):
    click(h, *L.tape(3)); time.sleep(1.4); click(h, *L.card(i)); time.sleep(2)
def fontes(p, h, base):
    ate_fontes(h); foto(h, "fontes"); click(h, *L.every()); foto(h, "fontes-filtros", .8); click(h, *L.every()); time.sleep(.5)
    with Fita(h, "fontes"):
        time.sleep(.5); click(h, L.left + 160, L.body + 58); time.sleep(.3); escreve(h, "2160p hevc"); time.sleep(1.2)
        for _ in range(10): key_rapida(h, 8)
        time.sleep(.3); escreve(h, "1080p bluray"); time.sleep(1.4)
    foto(h, "fontes-digitado", .1)
def key_rapida(h, k): u.PostMessageW(h, 0x100, k, 1); u.PostMessageW(h, 0x101, k, 0xC0000001); time.sleep(.05)
def tocar(h):
    ate_fontes(h); click(h, *L.release(0)); time.sleep(.8); click(h, *L.option(0)); host = wait(lambda: u.GetDlgItem(h, 5170), "sem player"); wait(lambda: u.IsWindowVisible(host), "sem video", 12); return host
def player(p, h, base):
    tocar(h); time.sleep(1.2)
    for i in range(3): mover(h, 500 + i * 20, 400); foto(h, f"player-{i}", 1.1)
    with Fita(h, "player", crf=24):
        for i in range(14): mover(h, 500 + i * 6, 420); time.sleep(.35)
    key(h, ord("O")); foto(h, "player-gaveta", .9); key(h, ord("J")); foto(h, "player-legendas", 1.2)
    with Fita(h, "legendas", crf=24): time.sleep(.5); click(h, 1004, 490); time.sleep(1.5); key(h, 27); time.sleep(4.5)
    foto(h, "player-legenda-ligada", .2)
def suspenso(p, h, base):
    tocar(h); time.sleep(1); key(h, ord("I")); m = wait(lambda: mini(p.pid), "sem mini"); time.sleep(.8); click(h, *L.tape(1)); time.sleep(3.5)
    foto(h, "suspenso-fundo"); foto(m, "suspenso-mini")
    with Fita(m, "suspenso-mini", 480): time.sleep(5)
def baixar(p, h, base):
    Loja.ritmo = 9_000_000; ate_fontes(h); click(h, *L.release(0)); foto(h, "escolha", 1.2); click(h, *L.option(1)); time.sleep(1); foto(h, "baixar-1")
    click(h, *L.tape(4)); time.sleep(.8); foto(h, "baixando", .5)
    with Fita(h, "baixando"): time.sleep(11)
    foto(h, "baixado", 2)
def downloads(p, h, base):
    click(h, *L.tape(4)); foto(h, "downloads", 1)
def addons(p, h, base):
    click(h, 1010, 27); foto(h, "addons", 1.2); click(h, *L.option(2, True)); foto(h, "addons-oficiais", 3.5)
def lista(p, h, base):
    click(h, *L.tape(3)); foto(h, "lista", 2.5)
def ajustes(p, h, base):
    click(h, W - 184 * 1.0, 27); foto(h, "ajustes", .8)
def celular(p, h, base): foto(h, "celular", 3)
def tv(p, h, base):
    foto(h, "tv", 2)
    for k in (0x28, 0x28, 0x27, 0x27): key(h, k)
    foto(h, "tv-foco", 1)

if __name__ == "__main__":
    for cena in CENAS:
        with tempfile.TemporaryDirectory(prefix="kai-estudio-", ignore_cleanup_errors=True) as t, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Loja) as loja:
            base = Path(t); pasta = base / "Videos/Stremio Kai"; pasta.mkdir(parents=True); (base / "Kai Native").mkdir()
            VIDEO = base / "filme.mp4"; sp.run([str(ffmpeg), "-v", "error", "-stream_loop", "62", "-i", str(AQUI / "site/media/sintel.mp4"), "-c", "copy", str(VIDEO)], check=True)
            URL = f"http://127.0.0.1:{loja.server_port}"; threading.Thread(target=loja.serve_forever, daemon=True).start()
            nomes = {"Sintel.2010.1080p.WEB-DL.DUAL.PT-BR.H264-DIRETO.mp4": "tt1727587", "Big.Buck.Bunny.2008.1080p.BluRay.x264-ACERVO.mp4": "tt1254207", "Tears.of.Steel.2012.2160p.WEB-DL.HEVC-CINECLUBE.mp4": "tt2285752"}
            if cena in ("downloads", "inicio", "passeio"):
                for n in nomes: os.link(VIDEO, pasta / n)
            hist = [ficha("tt1727587", seconds=412, duration=888), ficha("tt1254207", seconds=220, duration=596), ficha("tt2285752", seconds=590, duration=734)]
            (base / "Kai Native/library.json").write_text(json.dumps({"addons": [URL + "/manifest.json"], "saved": [ficha(i) for i in FILMES], "history": hist if cena in ("inicio", "passeio") else [], "files": {n: ficha(i) for n, i in nomes.items()}, "volume": 100}), "utf8")
            (base / "Kai Native/ajustes.json").write_text(json.dumps(dict(tray=False, notify=False, episodes=False, country="BR", subs="pt")))
            p, h = abrir(cena, base, {"KAI_CELULAR": "1"} if cena.startswith("celular") else {"KAI_TV": "1"} if cena.startswith("tv") else {})
            try: globals()[cena](p, h, base)
            finally:
                if p.poll() is None: p.kill(); p.wait()
                time.sleep(.4); loja.shutdown()
