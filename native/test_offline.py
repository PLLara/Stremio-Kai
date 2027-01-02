"""Sem internet o app avisa, e volta sozinho quando ela volta. Um proxy local faz o papel da rede."""
import json
import os
from pathlib import Path
import socket
import subprocess as sp
import sys
import tempfile
import threading
import time
from test_player import u, capture, click, exe, scale, wait
from test_extras import main_window

up = threading.Event()
tried = []

def pump(a, b):
    try:
        while data := a.recv(65536):
            b.sendall(data)
    except OSError:
        pass
    for s in (a, b):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

def serve(client):
    head = b""
    while b"\r\n\r\n" not in head and (part := client.recv(4096)):
        head += part
    tried.append(time.time())
    if not up.is_set():
        client.close()
        return
    host, port = head.split()[1].decode().rsplit(":", 1)
    remote = socket.create_connection((host, int(port)), 8)
    client.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
    threading.Thread(target=pump, args=(client, remote), daemon=True).start()
    pump(remote, client)

door = socket.create_server(("127.0.0.1", 0))
def listen():
    while True:
        threading.Thread(target=serve, args=(door.accept()[0],), daemon=True).start()
threading.Thread(target=listen, daemon=True).start()
proxy = f"http://127.0.0.1:{door.getsockname()[1]}"

with tempfile.TemporaryDirectory(prefix="kai-offline-", ignore_cleanup_errors=True) as temp:
    base = Path(temp)
    (base / "Kai Native").mkdir()
    (base / "Kai Native/ajustes.json").write_text(json.dumps({"tray": False, "notify": False}))
    env = dict(os.environ, LOCALAPPDATA=temp, USERPROFILE=temp, SLINT_SCALE_FACTOR=str(scale), HTTPS_PROXY=proxy, ALL_PROXY=proxy)
    si = sp.STARTUPINFO()
    si.dwFlags |= sp.STARTF_USESHOWWINDOW
    si.wShowWindow = 8
    shots = Path(os.environ.get("KAI_TEST_SHOTS", temp))
    with sp.Popen([exe], cwd=temp, env=env, startupinfo=si) as proc:
        try:
            h = wait(lambda: main_window(proc.pid), "Kai missing")
            time.sleep(4)
            assert tried, "The app ignored the proxy"
            capture(h, shots / "sem-internet.png")
            first = len(tried)
            time.sleep(13)
            assert len(tried) > first, "No automatic retry"
            capture(h, shots / "sem-internet-2.png")
            print("Offline notice and automatic retry OK", flush=True)
            up.set()
            for _ in range(60):
                if (base / "Kai Native/movie.json").exists():
                    break
                time.sleep(0.5)
            else:
                raise AssertionError("The catalog did not come back")
            time.sleep(3)
            capture(h, shots / "voltou.png")
            print("Catalog came back by itself OK", flush=True)
        finally:
            proc.kill()
            proc.wait()
            time.sleep(0.6)
