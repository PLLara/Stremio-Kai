"""Offline integration tests. Run with python -m unittest discover -s tests."""
import http.client
import json
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "portable_config/scripts/predownload"))
import download


DATA = b"video frame" * 100000
HASH = "a" * 40
URL = f"http://127.0.0.1:11470/{HASH}/1"


class Engine(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_HEAD(self):
        self.server.head = self.path
        self.send_response(200)
        self.send_header("Content-Length", str(len(DATA)))
        self.end_headers()

    def do_GET(self):
        if self.path == f"/{HASH}/stats.json":
            files = [{"name": "sample.mp4", "length": 42},
                     {"name": "../Filme: ação.mkv", "length": len(DATA)}]
            body = json.dumps({"files": files}).encode()
            self.send_response(200)
        elif self.path == f"/{HASH}/1":
            self.server.request_range = self.headers.get("Range")
            if self.server.request_range and not self.server.ignore_range:
                start = int(self.server.request_range[6:-1])
                self.send_response(206)
                self.send_header("Content-Range", f"bytes {start}-{len(DATA) - 1}/{len(DATA)}")
                body = DATA[start:]
            else:
                self.send_response(200)
                body = DATA
        else:
            self.send_error(404)
            return
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.server.truncate and self.path.endswith("/1"):
            body = body[:100000]
        self.wfile.write(body)


class PredownloadTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.engine = ThreadingHTTPServer(("127.0.0.1", 0), Engine)
        threading.Thread(target=cls.engine.serve_forever, daemon=True).start()
        cls.addClassCleanup(cls.engine.server_close)
        cls.addClassCleanup(cls.engine.shutdown)

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.engine.ignore_range = False
        self.engine.truncate = False

    def save(self, url=URL):
        client = http.client.HTTPConnection(*self.engine.server_address, timeout=3)
        try:
            return download.download(client, url, self.folder, lambda *_: None)
        finally:
            client.close()

    def test_automatic_selection_and_existing_file(self):
        url = URL[:-1] + "-1?tr=tracker&f=episode+1&f=1080p"
        self.save(url)
        self.assertEqual(self.engine.head, f"/{HASH}/-1?f=episode+1&f=1080p")
        video, = self.folder.iterdir()
        self.assertEqual(video.suffix, ".mkv")
        self.assertEqual(video.read_bytes(), DATA)
        message, target, size = self.save(url)
        self.assertIn("já está", message)
        self.assertEqual(target.stat().st_size, size)
        video.write_bytes(b"other")
        with self.assertRaises(download.DownloadError):
            self.save(url)
        self.assertEqual(video.read_bytes(), b"other")

    def test_interruption_and_resume(self):
        self.engine.truncate = True
        with self.assertRaises(download.DownloadError):
            self.save()
        partial, = self.folder.iterdir()
        self.assertEqual(partial.suffix, ".part")
        self.engine.truncate = False
        self.engine.ignore_range = True
        with self.assertRaises(download.DownloadError):
            self.save()
        self.assertEqual(partial.read_bytes(), DATA[:100000])
        self.engine.ignore_range = False
        self.save()
        self.assertEqual(self.engine.request_range, "bytes=100000-")
        video, = self.folder.iterdir()
        self.assertEqual(video.read_bytes(), DATA)

    def test_disk_full(self):
        with patch("download.shutil.disk_usage") as usage:
            usage.return_value.free = 1
            with self.assertRaisesRegex(download.DownloadError, "Espaço"):
                self.save()
        self.assertFalse(list(self.folder.glob("*.mkv")))

    def test_browse_playback_or_cancellation(self):
        video = self.folder / "Ação & aventura (2026).mkv"
        video.touch()
        with patch.object(download, "FOLDER", self.folder), \
                patch.object(download.subprocess, "CREATE_NO_WINDOW", 0, create=True), \
                patch.object(download.subprocess, "run") as dialog, \
                patch.object(download.subprocess, "Popen") as play:
            dialog.return_value.stdout = ""
            download.browse()
            play.assert_not_called()
            for path in ("missing.mkv", "partial.mkv.part", "other.exe"):
                filename = self.folder / path
                if path != "missing.mkv":
                    filename.touch()
                dialog.return_value.stdout = str(filename)
                with self.assertRaises(download.DownloadError):
                    download.browse()
                play.assert_not_called()
            dialog.return_value.stdout = str(video)
            download.browse()
            mpv = Path(download.__file__).resolve().parents[2] / "mpv" / "mpv.exe"
            play.assert_called_once_with([str(mpv), "--no-config", "--", str(video)])

    def test_fallback_if_native_library_is_unavailable(self):
        with patch.object(download, "FOLDER", self.folder), \
                patch.object(download.subprocess, "CREATE_NO_WINDOW", 0, create=True), \
                patch.object(download.subprocess, "run") as dialog, \
                patch.object(download.subprocess, "Popen") as play:
            dialog.side_effect = [download.subprocess.CalledProcessError(1, "powershell.exe"),
                                  download.subprocess.CompletedProcess([], 0, stdout="")]
            download.browse()
            self.assertEqual(dialog.call_count, 2)
            self.assertIn("-File", dialog.call_args_list[0].args[0])
            self.assertIn("-Command", dialog.call_args_list[1].args[0])
            play.assert_not_called()

    def test_reject_other_streams_and_unsafe_extensions(self):
        for url in (URL.replace("127.0.0.1", "example.org"), URL + "/stats.json",
                    "file:///movie.mp4", "http://127.0.0.1:11470/proxy/video"):
            with self.assertRaises(download.DownloadError):
                self.save(url)
        with self.assertRaises(download.DownloadError):
            download.video_name("Movie.mkv.exe")
