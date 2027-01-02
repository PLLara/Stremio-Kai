"""Teste de ponta a ponta com um vídeo sintético, sem rastreador ou pares públicos.

Uso: py -3 test_torrent_android.py SERIAL --adb .../adb.exe --ffmpeg .../ffmpeg.exe
O APK deve estar instalado. Escolha Baixar no aparelho e aguarde a conferência.
"""
import argparse
from contextlib import ExitStack
from hashlib import sha1, sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import secrets
from shlex import quote
import socket
from socketserver import StreamRequestHandler, ThreadingTCPServer
from struct import pack, unpack
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
import time
from urllib.parse import parse_qs, urlencode, urlsplit


HOST = "127.0.0.1"
PIECE = 128 * 1024
PACKAGE = "app.desgracaflix"


def encode(value):
    """Bencode dos campos utilizados pelo teste."""
    if isinstance(value, int):
        return b"i%d" % value + b"e"
    if isinstance(value, dict):
        return b"d" + b"".join(encode(k) + encode(value[k]) for k in sorted(value)) + b"e"
    if isinstance(value, str):
        value = value.encode()
    return b"%d:" % len(value) + value


def clip(ffmpeg):
    with TemporaryDirectory() as folder:
        path = Path(folder) / "teste.mp4"
        subprocess.run([
            ffmpeg, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=24",
            "-t", "30", "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p",
            "-preset", "veryfast", "-b:v", "1200k", "-movflags", "+faststart", str(path)
        ], check=True)
        return path.read_bytes()


def handlers(data, name, delay):
    pieces = [sha1(data[i:i + PIECE]).digest() for i in range(0, len(data), PIECE)]
    info = encode({"name": name, "length": len(data), "piece length": PIECE,
                   "pieces": b"".join(pieces), "private": 1})
    assert len(info) <= 16384  # um único bloco BEP 9
    digest = sha1(info).digest()
    peer_id = b"-DF0001-" + secrets.token_bytes(12)

    class Peer(StreamRequestHandler):
        timeout = 60

        def send(self, kind, body=b""):
            self.wfile.write(pack(">IB", len(body) + 1, kind) + body)

        def handle(self):
            try:
                self.exchange()
            except (ConnectionError, TimeoutError):
                pass  # o player pode mudar de posição ou fechar a sessão

        def exchange(self):
            read = self.rfile.read
            hello = read(68)
            if len(hello) != 68 or hello[:20] != b"\x13BitTorrent protocol" or hello[28:48] != digest:
                return
            self.wfile.write(hello[:20] + bytes(5) + b"\x10\0\0" + digest + peer_id)
            bits = ((1 << len(pieces)) - 1) << (-len(pieces) % 8)
            self.send(5, bits.to_bytes((len(pieces) + 7) // 8, "big"))
            self.send(20, b"\0" + encode({"m": {"ut_metadata": 2}, "metadata_size": len(info)}))
            self.send(1)
            extension = None
            while prefix := read(4):
                size = int.from_bytes(prefix, "big")
                if not size:
                    continue
                if size > 65536:
                    return
                msg = read(size)
                if len(msg) != size:
                    return
                if msg.startswith(b"\x14\x00"):
                    match = re.search(rb"11:ut_metadatai(\d{1,3})e", msg)
                    if match and 0 < int(match[1]) < 256:
                        extension = bytes([int(match[1])])
                elif msg.startswith(b"\x14\x02") and extension and b"8:msg_typei0e" in msg:
                    reply = encode({"msg_type": 1, "piece": 0, "total_size": len(info)})
                    self.send(20, extension + reply + info)
                elif msg[0] == 6 and size == 13:
                    index, offset, count = unpack(">III", msg[1:])
                    start = index * PIECE + offset
                    if not 0 < count <= 16384 or offset + count > PIECE or start + count > len(data):
                        return
                    time.sleep(delay)
                    self.send(7, msg[1:9] + data[start:start + count])

    class Tracker(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            url = urlsplit(self.path)
            query = parse_qs(url.query, encoding="latin1")
            if url.path != "/announce" or query.get("info_hash") != [digest.decode("latin1")]:
                self.send_error(404)
                return
            peer = socket.inet_aton(HOST) + pack(">H", self.server.peer_port)
            body = encode({"interval": 15, "peers": peer, "complete": 1, "incomplete": 0})
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    return Peer, Tracker, digest.hex()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", help="Serial exato do aparelho em adb devices")
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--ffmpeg", default="ffmpeg")
    args = parser.parse_args()

    def adb(*cmd, check=True):
        return subprocess.run([args.adb, "-s", args.serial, *cmd], check=check, timeout=15,
                              stdout=subprocess.PIPE, text=True).stdout.strip()

    if not adb("shell", "pm", "path", PACKAGE).startswith("package:"):
        raise SystemExit("Instale o DESGRAÇAFLIX antes do teste.")
    data = clip(args.ffmpeg)
    title = "Teste-DF-" + secrets.token_hex(3)
    peer, tracker, info_hash = handlers(data, title + ".mp4", 0.08)
    with ExitStack() as stack:
        seed = stack.enter_context(ThreadingTCPServer((HOST, 0), peer))
        seed.daemon_threads = True
        announce = stack.enter_context(ThreadingHTTPServer((HOST, 0), tracker))
        announce.peer_port = seed.server_address[1]
        for server in (seed, announce):
            addr = f"tcp:{server.server_address[1]}"
            adb("reverse", "--no-rebind", addr, addr)
            stack.callback(adb, "reverse", "--remove", addr, check=False)
            Thread(target=server.serve_forever, daemon=True).start()
            stack.callback(server.shutdown)
        url = f"http://{HOST}:{announce.server_address[1]}/announce"
        magnet = "magnet:?xt=urn:btih:" + info_hash + "&" + urlencode({"dn": title, "tr": url})
        adb("shell", f"am start -W -a android.intent.action.VIEW -d {quote(magnet)} -p {PACKAGE}")
        print(f"Escolha Baixar para assistir depois em {title}.", flush=True)
        name = f"{title} [{info_hash[:12]}-0].mp4"
        file = f"/sdcard/Android/data/{PACKAGE}/files/Movies/{name}"
        until = time.monotonic() + 180
        while time.monotonic() < until:
            result = adb("shell", f"if test -f {quote(file)}; then sha256sum {quote(file)}; fi")
            if result:
                if result.split()[0] != sha256(data).hexdigest():
                    raise SystemExit("O arquivo baixado é diferente da referência.")
                print("SHA-256 conferido:", result.split()[0], flush=True)
                break
            time.sleep(2)
        else:
            raise SystemExit("O download não terminou dentro de três minutos.")
    print("Fonte encerrada. Abra o vídeo em Baixados e apague o teste quando terminar.")


if __name__ == "__main__":
    main()
