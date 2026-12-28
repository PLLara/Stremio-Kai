"""Windows-only offline playback test using a disposable Kai profile and local HTTP fixture.

Pass an extracted Kai folder. Add --private-peer to exercise Kai 4.8.0's actual
torrent engine with a synthetic video and one loopback peer. No account or public
peer is used. The test needs local port 11470 to be free.
"""
import argparse
import hashlib
import json
import os
import shutil
import socket
import subprocess
from contextlib import contextmanager
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[1] / "portable_config" / "scripts" / "predownload"
PREFIX = "/" + "a" * 40
URL = "http://127.0.0.1:11470" + PREFIX + "/0"


class TestServer(ThreadingHTTPServer):
    allow_reuse_address = False

    def server_bind(self):
        self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()


class Engine(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        is_worker = not self.headers.get("User-Agent")
        if self.path == PREFIX + "/stats.json":
            body = json.dumps({"files": [{"name": "Cena de ação.mkv", "length": len(self.server.data)}]}).encode()
            self.send_response(200)
        elif self.path.split("?")[0] in (PREFIX + "/0", PREFIX + "/1"):
            data = self.server.data
            request_range = self.headers.get("Range")
            offset = int(request_range[6:].split("-")[0]) if request_range else 0
            if is_worker:
                self.server.offsets.append(offset)
            body = data[offset:]
            self.send_response(206 if request_range else 200)
            self.send_header("Content-Type", "video/x-matroska")
            self.send_header("Accept-Ranges", "bytes")
            if request_range:
                self.send_header("Content-Range", f"bytes {offset}-{len(data)-1}/{len(data)}")
        else:
            self.send_error(404)
            return
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            for i in range(0, len(body), 65536):
                if is_worker:
                    time.sleep(.065)
                self.wfile.write(body[i:i+65536])
        except (ConnectionResetError, BrokenPipeError, ConnectionAbortedError):
            pass  # A paused download and MPV's range seeks close the connection.


@contextmanager
def local_engine(kai, folder, private_peer):
    if not private_peer:
        with TestServer(("127.0.0.1", 11470), Engine) as engine:
            threading.Thread(target=engine.serve_forever, daemon=True).start()
            try:
                yield engine
            finally:
                engine.shutdown()
        return
    engine = PrivateTorrent(kai, folder)
    try:
        yield engine
    finally:
        engine.shutdown()


class PrivateTorrent:
    def __init__(self, kai, folder):
        self.kai = kai
        self.folder = folder
        self.server = None

    def start(self):
        keys = ("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "TMP", "TEMP")
        env = {**os.environ, **dict.fromkeys(keys, str(self.folder))}
        self.server = subprocess.Popen([self.kai / "stremio-runtime.exe",
                                        Path(__file__).resolve().with_name("private-peer.cjs")],
                                       cwd=self.folder, env=env)
        ready = self.folder / "ready"
        for _ in range(120):
            if self.server.poll() is not None:
                raise RuntimeError("Private peer failed to start")
            if ready.exists() and ready.stat().st_size:
                return ready.read_text()
            time.sleep(.1)
        raise TimeoutError("Private peer did not respond")

    def verify(self, offset):
        stats = json.loads((self.folder / "stats.json").read_text())
        assert stats["sent"] >= len(self.data), stats
        assert stats["requests"] == [["", 200], [f"bytes={offset}-", 206]], stats
        print("Private peer", stats)

    def shutdown(self):
        if self.server and self.server.poll() is None:
            self.server.terminate()
            self.server.wait(timeout=8)


def playback(kai, folder, engine):
    mpv = kai / "portable_config/mpv/mpv.exe"
    clip = folder / "test.mkv"
    subprocess.run([str(kai / "ffmpeg.exe"), "-v", "error", "-f", "lavfi", "-i",
                    "testsrc2=s=640x360:r=24", "-t", "16", "-c:v", "mpeg4", "-q:v", "3",
                    str(clip)], check=True, timeout=40)
    engine.data = clip.read_bytes()
    engine.offsets = []
    private = isinstance(engine, PrivateTorrent)
    source = engine.start() if private else URL
    scripts = folder / "portable_config/scripts/predownload"
    shutil.copytree(SOURCE, scripts, ignore=shutil.ignore_patterns("__pycache__"))
    for pattern in ("python*.exe", "python*.dll", "python312.zip", "python312._pth", "*.pyd",
                    "vcruntime*.dll", "libcrypto*.dll", "libssl*.dll", "libffi*.dll"):
        for binary in kai.glob(pattern):
            shutil.copy2(binary, folder)
    pipe = rf"\\.\pipe\kai-test-{os.getpid()}"
    options = ["--no-config", "--vo=null", "--ao=null", "--no-terminal"]
    env = {**os.environ, "USERPROFILE": str(folder), "TEMP": str(folder), "TMP": str(folder)}
    process = subprocess.Popen([str(mpv), *options, "--idle=yes", "--pause", f"--script={scripts}",
                                f"--input-ipc-server={pipe}", source], env=env)
    watchdog = threading.Timer(65, process.kill)
    watchdog.start()
    try:
        for _ in range(100):
            try:
                channel = open(pipe, "r+b", buffering=0)
                break
            except OSError:
                time.sleep(.1)
        else:
            raise RuntimeError("MPV IPC unavailable")

        with channel:
            events = []

            def command(*args):
                channel.write((json.dumps({"command": args, "request_id": 1}) + "\n").encode())
                while True:
                    event = json.loads(channel.readline())
                    if event.get("request_id") == 1:
                        return event.get("data")
                    if event.get("event") == "property-change":
                        events.append(event.get("data"))

            def wait_for(expected, timeout=25):
                deadline = time.monotonic() + timeout
                while time.monotonic() < deadline:
                    state = command("get_property", "user-data/kai-download")
                    if expected(state):
                        return state
                    if state == "error":
                        break
                    time.sleep(.1)
                raise RuntimeError(f"Missing MPV state, observed {events}")

            def toggle():
                command("script-message-to", "predownload", "toggle-download")

            command("observe_property", 5, "user-data/kai-download")
            wait_for(lambda s: s == "idle")
            for _ in range(100):
                if command("get_property", "duration"):
                    break
                time.sleep(.1)
            else:
                raise RuntimeError("MPV failed to load synthetic stream")
            toggle()
            wait_for(lambda s: str(s).isdigit() and int(s) > 0)
            if not private:
                command("loadfile", URL[:-1] + "1", "replace")
                wait_for(lambda s: s == "busy")
                toggle()  # A different video must not interrupt the original job.
                command("loadfile", URL + "?tr=changed&tr=second", "replace")
                wait_for(lambda s: str(s).isdigit())
            toggle()
            wait_for(lambda s: s == "paused")
            videos = folder / "Videos/Stremio Kai"
            partial, = videos.glob("*.part")
            offset = partial.stat().st_size
            assert 0 < offset < len(engine.data)
            toggle()
            wait_for(lambda s: s == "saved")
            saved, = videos.glob("*.mkv")
            assert saved.read_bytes() == engine.data and not partial.exists()
            if private:
                engine.verify(offset)
            else:
                assert engine.offsets == [0, offset], engine.offsets
            assert "paused" in events and "saved" in events, events
            command("loadfile", str(clip), "replace")
            wait_for(lambda s: s == "idle")
            command("loadfile", source, "replace")
            wait_for(lambda s: s == "saved")
            saved = saved.rename(folder / "moved.mkv")
            reopened = source if private else source + "?tr=new"
            command("loadfile", reopened, "replace")
            wait_for(lambda s: s == "idle")
            # Wait for file-loaded, since end-file also publishes idle.
            for _ in range(100):
                if command("get_property", "path") == reopened and command("get_property", "duration"):
                    break
                time.sleep(.1)
            else:
                raise RuntimeError("Stream did not reopen")
            assert command("get_property", "user-data/kai-download") == "idle"
            command("loadfile", str(saved), "replace")
            wait_for(lambda s: s == "idle")
            print(json.dumps(dict(bytes=len(engine.data), sha256=hashlib.sha256(engine.data).hexdigest(),
                                  resumed_at=offset, states=events)))
    finally:
        watchdog.cancel()
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=5)
    engine.shutdown()
    subprocess.run([str(mpv), *options, "--frames=3", "--", str(saved)], env=env, check=True, timeout=10)
    print("PASS: MPV decoded the saved video with the local server stopped.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kai", type=Path)
    parser.add_argument("--private-peer", action="store_true")
    args = parser.parse_args()
    kai = args.kai.resolve()
    with tempfile.TemporaryDirectory() as tmp, local_engine(kai, Path(tmp), args.private_peer) as engine:
        playback(kai, Path(tmp), engine)
