"""Save the original video served by Kai's local torrent engine."""
import http.client
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from urllib.parse import parse_qsl, urlencode, urlsplit

VIDEO_TYPES = ("mkv", "mp4", "m4v", "avi", "webm", "mov", "ts", "m2ts", "mpg", "mpeg", "wmv", "flv", "ogv")
FOLDER = Path.home() / "Videos" / "Stremio Kai"


class DownloadError(Exception):
    pass


def torrent(url):
    source = urlsplit(url)
    if (source.scheme, source.netloc.lower()) not in {
        ("http", "127.0.0.1:11470"), ("http", "localhost:11470"),
        ("https", "local.strem.io:12470"),
    }:
        raise DownloadError("Abra um torrent pelo servidor local do Kai.")
    match = re.fullmatch(r"/([a-fA-F0-9]{40})/(-1|[0-9]+)/?", source.path)
    if not match:
        raise DownloadError("Disponível apenas para torrents do Kai.")
    info_hash, index = match.groups()
    # Keep the file filters, especially for season packs with an automatic index.
    filters = urlencode([(k, v) for k, v in parse_qsl(source.query) if k == "f"])
    return info_hash.lower(), int(index), filters


def video_name(name):
    name = re.sub(r'[\x00-\x1f<>:"/\\|?*\u202a-\u202e\u2066-\u2069]', "_", name)
    stem, _, extension = name.rpartition(".")
    if extension.lower() not in VIDEO_TYPES:
        raise DownloadError("O arquivo selecionado não é um vídeo compatível.")
    return stem.strip(" .")[:110] or "Vídeo", extension.lower()


def select_video(client, url):
    info_hash, index, filters = torrent(url)
    # The active engine already has the trackers. Never follow redirects or
    # pass the original URL to a shell or another host.
    client.request("GET", f"/{info_hash}/stats.json")
    with client.getresponse() as stats:
        if stats.status != 200:
            raise DownloadError("Torrent indisponível. Reabra o vídeo.")
        files = (json.load(stats) or {}).get("files") or []
    if not files:
        raise DownloadError("Aguarde o vídeo carregar e tente novamente.")

    path = f"/{info_hash}/{index}"
    if index == -1 or filters:
        # Ask the server to apply the same selection rules as playback.
        client.request("HEAD", path + ("?" + filters if filters else ""))
        with client.getresponse() as head:
            length = int(head.getheader("Content-Length", "0"))
            candidates = [i for i, f in enumerate(files) if f["length"] == length]
            if head.status != 200 or len(candidates) != 1:
                raise DownloadError("Não foi possível identificar o vídeo do torrent.")
            index = candidates[0]
    if index >= len(files) or files[index]["length"] <= 0:
        raise DownloadError("Vídeo indisponível neste torrent.")
    item = files[index]
    stem, extension = video_name(item["name"])
    return f"/{info_hash}/{index}", f"{stem} [{info_hash[:12]}-{index}].{extension}", item["length"]


def download(client, url, folder, progress):
    path, name, total = select_video(client, url)
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / name
    partial = target.with_suffix(target.suffix + ".part")
    if target.exists():
        if target.stat().st_size == total:
            return "O vídeo já está em Vídeos / Stremio Kai.", target, total
        raise DownloadError("Já existe um arquivo diferente com o mesmo nome.")

    with partial.open("ab") as output:
        if sys.platform == "win32":
            # Two open Kai windows must not append to the same partial file.
            import msvcrt
            output.seek(0)
            try:
                msvcrt.locking(output.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError as error:
                raise DownloadError("Este vídeo já está sendo baixado.") from error
            output.seek(0, 2)
        offset = output.tell()
        if offset > total:
            raise DownloadError("Arquivo .part inválido. Remova-o e tente novamente.")
        if shutil.disk_usage(folder).free < total - offset:
            raise DownloadError("Espaço insuficiente na pasta Vídeos.")
        progress(offset, total)
        if offset < total:
            headers = {"Range": f"bytes={offset}-"} if offset else {}
            client.request("GET", path, headers=headers)
            with client.getresponse() as stream:
                if offset and (stream.status != 206 or stream.getheader("Content-Range") !=
                               f"bytes {offset}-{total - 1}/{total}"):
                    raise DownloadError("O servidor não retomou o download. Arquivo parcial mantido.")
                if (not offset and stream.status != 200) or stream.length != total - offset:
                    raise DownloadError("Resposta incompleta do servidor. Tente novamente.")
                while chunk := stream.read(512 * 1024):
                    output.write(chunk)
                    offset += len(chunk)
                    progress(offset, total)
    if partial.stat().st_size != total:
        raise DownloadError("Download interrompido. Use Baixar para retomar.")
    partial.rename(target)
    return "Pronto! Salvo em Vídeos / Stremio Kai.", target, total


def browse():
    """Keep file selection and playback outside the web page, even offline."""
    FOLDER.mkdir(parents=True, exist_ok=True)
    picker = """
        $ErrorActionPreference = 'Stop'
        Add-Type -AssemblyName System.Windows.Forms
        $pick = New-Object System.Windows.Forms.OpenFileDialog
        $pick.Title = 'Assistir offline - Stremio Kai'
        $pick.InitialDirectory = $env:KAI_VIDEOS
        $pick.Filter = $env:KAI_FILTER
        $pick.RestoreDirectory = $true
        if ($pick.ShowDialog() -eq 'OK') { [Console]::Write($pick.FileName) }
    """
    def select(*command):
        return subprocess.run(
            ["powershell.exe", "-NoProfile", "-STA", *command],
            env={**os.environ, "KAI_VIDEOS": str(FOLDER),
                 "KAI_FILTER": "Videos|" + ";".join("*." + ext for ext in VIDEO_TYPES)},
            stdout=subprocess.PIPE, encoding="utf-8-sig", check=True,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )

    try:
        result = select("-File", str(Path(__file__).with_name("Library.ps1")))
    except subprocess.CalledProcessError:
        # Keep the original dialog available if WPF or local scripts are unavailable.
        result = select("-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8; " + picker)
    if not result.stdout:
        return  # Dialog cancelled.
    selected = Path(result.stdout)
    if not selected.is_file() or selected.suffix.lower()[1:] not in VIDEO_TYPES:
        raise DownloadError("Escolha um arquivo de vídeo disponível no computador.")
    mpv = Path(__file__).resolve().parents[2] / "mpv" / "mpv.exe"
    subprocess.Popen([str(mpv), "--no-config", "--", str(selected)])


def main():
    if sys.argv[1:] == ["--browse"]:
        try:
            browse()
            return 0
        except (OSError, subprocess.SubprocessError, DownloadError) as exc:
            # The offline shortcut has no terminal and the home screen hides MPV's OSD.
            message = str(exc) if isinstance(exc, DownloadError) else (
                "Não foi possível abrir os vídeos salvos. Verifique a pasta Vídeos e o MPV do Kai."
            )
            if sys.platform == "win32":
                import ctypes
                ctypes.windll.user32.MessageBoxW(None, message, "Stremio Kai", 0x10)
            return 1
    status = Path(sys.argv[1])
    last_update = 0

    def progress(done, total):
        nonlocal last_update
        now = time.monotonic()
        if now - last_update >= 0.5:
            try:
                status.write_text(f"{done} {total}", encoding="ascii")
            except OSError:
                pass  # Progress is optional. Never interrupt the transfer for it.
            last_update = now

    client = http.client.HTTPConnection("127.0.0.1", 11470, timeout=120)
    try:
        url = sys.argv[2]
        message, target, size = download(client, url, FOLDER, progress)
        print(json.dumps({"message": message, "target": str(target), "size": size}))
        return 0
    except DownloadError as error:
        message = str(error)
    except (OSError, http.client.HTTPException, ValueError, KeyError, TypeError):
        message = "Falha no download. Confira a conexão e a pasta Vídeos e tente novamente."
    finally:
        client.close()
    sys.stdout.buffer.write(message.encode("utf-8"))
    return 1


if __name__ == "__main__":
    sys.exit(main())
