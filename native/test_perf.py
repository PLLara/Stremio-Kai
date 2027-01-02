"""Mede abertura, quadros e travadas com um perfil local de 340 fontes.
uso: test_perf.py kai-native.exe perfil [escala] [saida.json]   KAI_PERF_FULL=1 usa a tela inteira"""
import ctypes, http.server, json, os, shutil, statistics as st, subprocess as sp, sys, tempfile, threading, time
from pathlib import Path
exe, perfil = sys.argv[1], Path(sys.argv[2])
scale = float(sys.argv[3]) if len(sys.argv) > 3 else 1.5
out = sys.argv[4] if len(sys.argv) > 4 else ""
sys.argv = ["x", exe]
from test_player import u, windows, wait, size
from layout_locadora import Layout

videos = json.loads((perfil/"Kai Native/videos-teste.json").read_text("utf8"))
class Fixture(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        q = self.path
        d = ({"id":"org.teste","name":"Teste","version":"1.0.0","types":["series","movie"],"idPrefixes":["sintel","cap"],"catalogs":[],"resources":["meta","stream"]} if "manifest" in q
             else {"meta":{"id":"sintel","type":"series","name":"Sintel","videos":videos}} if "/meta/" in q else {"streams":videos[0]["streams"]})
        b = json.dumps(d).encode()
        self.send_response(200); self.send_header("Content-Type","application/json"); self.send_header("Content-Length",str(len(b))); self.end_headers(); self.wfile.write(b)
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1",47811),Fixture).serve_forever, daemon=True).start()

def click(h, x, y):
    pos = round(x*scale) | (round(y*scale) << 16)
    for m in (0x200, 0x201, 0x202): u.PostMessageW(h, m, int(m == 0x201), pos)
def wheel(h, x, y, n, sign):
    pos = round(x*scale) | (round(y*scale) << 16)
    u.PostMessageW(h, 0x200, 0, pos)
    for _ in range(n):
        u.PostMessageW(h, 0x20a, (sign*120 & 65535) << 16, pos); time.sleep(.05)
    time.sleep(.45)

with tempfile.TemporaryDirectory(prefix="kai-perf-", ignore_cleanup_errors=True) as tmp:
    base = Path(tmp)/"p"; shutil.copytree(perfil, base)
    trace = Path(tmp)/"t.json"
    env = dict(os.environ, USERPROFILE=str(base), LOCALAPPDATA=str(base), SLINT_SCALE_FACTOR=str(scale), KAI_PERF=str(trace), HTTPS_PROXY="http://127.0.0.1:9", NO_PROXY="127.0.0.1")
    si = sp.STARTUPINFO(); si.dwFlags |= sp.STARTF_USESHOWWINDOW
    zero = time.perf_counter()
    keep = os.getenv('KAI_PERF_KEEP')
    if keep: env['KAI_PERF'] = str(trace := Path(keep).resolve())
    with sp.Popen([exe], env=env, startupinfo=si) as p:
        try:
            born = (ctypes.c_uint64*4)()
            ctypes.windll.kernel32.GetProcessTimes(ctypes.c_void_p(int(p._handle)), *(ctypes.byref(born, 8*i) for i in range(4)))
            # O relógio do app começa com o processo.
            zero = time.perf_counter() - (time.time() - (born[0]/1e7 - 11644473600))
            h = wait(lambda: next((h for h, q in windows() if q == p.pid and u.IsWindowVisible(h) and u.GetWindowTextLengthW(h)), 0), "sem janela", 20)
            shown = (time.perf_counter()-zero)*1000
            if os.getenv("KAI_PERF_FULL"): u.ShowWindow(h, 3)
            else: u.SetWindowPos(h, 0, 0, 0, round(int(os.getenv('KAI_PERF_W', 1440))*scale), round(int(os.getenv('KAI_PERF_H', 900))*scale), 0x16)
            time.sleep(2.5)
            w, t = size(h); L = Layout(w/scale, t/scale, hero=True, recent=1); S = Layout(w/scale, t/scale, hero=True)
            steps = []
            def step(name, f, rest=.5):
                a = time.perf_counter(); f(); time.sleep(rest); steps.append((name, (a-zero)*1e6, (time.perf_counter()-zero)*1e6))
            step("parado", lambda: None, 2)
            step("rolar inicio", lambda: (wheel(h, L.w*.6, L.h*.6, 12, -1), wheel(h, L.w*.6, L.h*.6, 12, 1)))
            step("trocar secao", lambda: click(h, *L.tape(2)), 1)
            step("trocar destaque", lambda: click(h, L.w-60, S.top+S.hw-75), 1)
            step("abrir episodios", lambda: click(h, *S.card(0)), 1)
            step("abrir 340 fontes", lambda: click(h, *L.release(0, True)), 1.3)
            step("rolar fontes", lambda: (wheel(h, L.w*.6, L.h*.7, 12, -1), wheel(h, L.w*.6, L.h*.7, 12, 1)))
            step("painel de filtros", lambda: click(h, L.left+L.width-24, L.body+112), .8)
            step("rolar painel", lambda: wheel(h, L.left+L.width-100, L.h*.7, 10, -1))
            step("filtrar portugues", lambda: click(h, L.left+L.width-(330 if L.width > 1100 else 150), L.body+112), .8)
            ps = sp.run(["powershell","-NoProfile","-Command",f"$p=Get-Process -Id {p.pid}; $p.PrivateMemorySize64/1MB; $p.WorkingSet64/1MB; $p.CPU"], capture_output=True, text=True, stdin=sp.DEVNULL).stdout.replace(",", ".").split()
            sp.run([exe, "--sair"], env=env, timeout=8)  # O X só guarda na bandeja.
            try: p.wait(timeout=6)
            except sp.TimeoutExpired: print("ERRO: o app não encerrou em 6 s")
        finally:
            if p.poll() is None: p.kill(); p.wait()
    data = json.loads(trace.read_text())
frames, work = data["frames"], data["work"]
first = frames[0][1]
skew = 0
def pct(v, q): v = sorted(v); return v[min(len(v)-1, int(len(v)*q))] if v else 0
report = {"janela": round(shown), "marcos": {n: round(t/1000) for t, n in data["marks"]}, "primeiro quadro": round(first/1000), "MB privado": round(float(ps[0])), "MB residente": round(float(ps[1])), "cpu s": float(ps[2]), "passos": {}}
print(f"{w}x{t}  janela {shown:.0f} ms  primeiro quadro {first/1000:.0f} ms  marcos {report['marcos']}  {float(ps[0]):.0f} MB  cpu {ps[2]} s")
print(f"{'passo':19}{'quadros':>8}{'fps':>7}{'interv p50':>11}{'p95':>7}{'pior':>8}{'desenho p50':>12}{'p95':>7}{'pior':>7}{'cpu p50':>9}{'p95':>6}   trabalho mais longo")
for name, a, b in steps:
    f = [x for x in frames if a-skew <= x[0] < b-skew]
    gaps = [(y[1]-x[1])/1000 for x, y in zip(f, f[1:]) if y[1]-x[1] < 250000]
    draw = [(x[1]-x[0])/1000 for x in f]
    cpu = [x[3]/1000 for x in f] if f and len(f[0]) > 3 else []
    long = sorted(((d/1000, n) for t0, d, n in work if a-skew <= t0 < b-skew), reverse=True)[:2]
    r = dict(quadros=len(f), fps=round(1000/st.mean(gaps), 1) if gaps else 0, i50=pct(gaps,.5), i95=pct(gaps,.95), imax=max(gaps, default=0), d50=pct(draw,.5), d95=pct(draw,.95), dmax=max(draw, default=0), c50=pct(cpu,.5), c95=pct(cpu,.95), trabalho=long)
    report["passos"][name] = r
    print(f"{name:19}{len(f):8}{r['fps']:7}{r['i50']:11.1f}{r['i95']:7.1f}{r['imax']:8.1f}{r['d50']:12.1f}{r['d95']:7.1f}{r['dmax']:7.1f}{r['c50']:9.1f}{r['c95']:6.1f}   " + ", ".join(f"{n} {d:.1f} ms" for d, n in long))
if out: Path(out).write_text(json.dumps(report, ensure_ascii=False, indent=1), "utf8")
