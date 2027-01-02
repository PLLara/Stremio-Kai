"""Link direto baixado, próximo episódio sozinho e ponto de retomada, com o executável de verdade.

uso: py -3 test_serie.py kai-native.exe
"""
import http.server
import json
import os
from pathlib import Path
import subprocess as sp
import tempfile
import threading
import time
from urllib.parse import unquote

from test_player import u, windows, wait, click, key, capture, exe, ffmpeg, L

requests = []
shots = os.getenv("KAI_TEST_SHOTS")
item = {"type": "series", "id": "demo:serie", "name": "Turma de teste", "description": "Série de teste"}
manifest = {
    "id": "org.kai.serie", "name": "Cine série", "version": "1.0.0", "types": ["series"], "idPrefixes": ["demo:"],
    "catalogs": [{"id": "tudo", "type": "series", "name": "Tudo"}], "resources": ["catalog", "meta", "stream"],
}


class Fixture(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        path = unquote(self.path)
        requests.append(path)
        if path == "/manifest.json":
            data = manifest
        elif path == "/catalog/series/tudo.json":
            data = {"metas": [item]}
        elif path == "/meta/series/demo:serie.json":
            data = {"meta": dict(item, videos=[{
                "id": f"demo:ep{n}", "title": f"Parte {n}", "season": 1, "episode": n,
                "released": f"2020-01-0{n}T00:00:00.000Z"} for n in (1, 2)])}
        elif path.startswith("/stream/series/demo:ep"):
            n = path[len("/stream/series/demo:ep")]
            data = {"streams": [{"url": f"{server_url}/ep{n}.mp4", "name": "Livre 1080p",
                                 "behaviorHints": {"filename": f"Turma.S01E0{n}.1080p.WEB-DL.mp4"}}]}
        elif path in ("/ep1.mp4", "/ep2.mp4"):
            return self.media()
        else:
            return self.send_error(404)
        data = json.dumps(data).encode()
        self.reply(200, "application/json", data)

    def media(self):
        part = self.headers.get("Range")
        if not part:
            return self.reply(200, "video/mp4", video)
        a, b = part.split("=")[1].split("-")
        a, b = int(a), int(b) if b else len(video) - 1
        self.reply(206, "video/mp4", video[a:b + 1], f"bytes {a}-{b}/{len(video)}")

    def reply(self, code, mime, data, part=None):
        self.send_response(code)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Accept-Ranges", "bytes")
        if part:
            self.send_header("Content-Range", part)
        self.end_headers()
        try:
            self.wfile.write(data)
        except OSError:
            pass


def snap(h, name):
    if shots:
        time.sleep(0.3)
        capture(h, Path(shots) / f"serie-{name}.png")


def source(h):
    """Addons, Explorar catálogos, a série, o primeiro episódio e a única fonte dele."""
    click(h, *L.addons())
    time.sleep(0.5)
    click(h, *L.option(0, True))
    time.sleep(0.5)
    click(h, *L.option(0))
    time.sleep(0.9)
    click(h, *L.card(0))
    time.sleep(0.8)
    snap(h, "episodios")
    click(h, *L.release(0, True))
    wait(lambda: "/stream/series/demo:ep1.json" in requests, "No stream request")
    time.sleep(0.6)
    snap(h, "fonte")
    click(h, *L.release(0))
    wait(lambda: "/ep1.mp4" in requests, "The direct link was never probed")
    time.sleep(0.8)
    snap(h, "escolha")


def test(h, base):
    time.sleep(0.6)
    u.SetWindowPos(h, 0, 0, 0, 1050, 680, 0x16)
    time.sleep(0.5)
    library = base / "Kai Native/library.json"
    wait(lambda: library.exists() and json.loads(library.read_text("utf8")).get("installed"), "Install failed")
    source(h)
    click(h, *L.option(1))
    saved = wait(lambda: next((p for p in base.rglob("*.mp4") if p != clip), None), "Nothing was downloaded")
    assert saved.read_bytes() == video, "The saved file is different"
    print("Direct link download OK", saved.name, flush=True)
    time.sleep(0.5)
    requests.clear()
    source(h)
    click(h, *L.option(0))
    host = wait(lambda: u.GetDlgItem(h, 5170), "No player")
    wait(lambda: u.IsWindowVisible(host), "No video")
    print("First episode playing", flush=True)
    # O episódio tem 9 segundos. Depois vem a contagem e o seguinte abre sozinho.
    wait(lambda: not u.IsWindow(host), "The episode never ended", 20)
    time.sleep(0.5)
    snap(h, "contagem")
    wait(lambda: "/stream/series/demo:ep2.json" in requests, "The next episode was not looked up", 20)
    host = wait(lambda: u.GetDlgItem(h, 5170), "The next episode did not open")
    wait(lambda: u.IsWindowVisible(host), "No video on the next episode")
    time.sleep(4.5)
    snap(h, "seguinte")
    key(h, 27)
    wait(lambda: not u.IsWindow(host), "Player stayed open")
    time.sleep(0.5)
    data = json.loads(library.read_text("utf8"))
    assert "series|demo:ep1" in data["watched"], data["watched"]
    first = data["history"][0]
    assert first["episode"] == "demo:ep2" and first["seconds"] >= 3, first
    print("Next episode, seen mark and resume point OK", flush=True)


with tempfile.TemporaryDirectory(prefix="kai-serie-", ignore_cleanup_errors=True) as temp:
    base = Path(temp)
    clip = base / "ep.mp4"
    sp.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=480x270:r=24", "-t", "9", "-c:v", "mpeg4",
            "-q:v", "7", "-movflags", "+faststart", clip], check=True)
    video = clip.read_bytes()
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
        server_url = f"http://127.0.0.1:{server.server_port}"
        (base / "Kai Native").mkdir()
        (base / "Kai Native/ajustes.json").write_text(json.dumps({"tray": False, "notify": False, "episodes": False}))
        (base / "Kai Native/library.json").write_text(json.dumps({"addons": [server_url + "/manifest.json"]}))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        si = sp.STARTUPINFO()
        si.dwFlags |= sp.STARTF_USESHOWWINDOW
        env = dict(os.environ, LOCALAPPDATA=temp, USERPROFILE=temp, SLINT_SCALE_FACTOR="1")
        with sp.Popen([exe], cwd=temp, env=env, startupinfo=si) as proc:
            try:
                h = wait(lambda: next((h for h, p in windows() if p == proc.pid and u.IsWindowVisible(h)
                                       and u.GetWindowTextLengthW(h)), 0), "No Kai window")
                test(h, base)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                server.shutdown()
