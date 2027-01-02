"""Junta o aplicativo do Windows e seus acompanhantes num instalador só.

uso: py -3 empacotar_windows.py kai-native.exe pasta-com-mpv-e-motor destino.exe
Precisa do NSIS. Informe outro lugar em MAKENSIS.
"""
import os, shutil, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

AQUI = Path(__file__).resolve().parent
NSIS = Path(os.environ.get("MAKENSIS") or Path(os.environ["LOCALAPPDATA"]) / "tauri/NSIS-3.13/makensis.exe")
VERSAO = next(l.split('"')[1] for l in (AQUI / "Cargo.toml").read_text("utf8").splitlines() if l.startswith("version"))

exe, runtime, destino = (Path(a).resolve() for a in sys.argv[1:4])
arquivos = {"kai-native.exe": exe, "LICENSE.md": AQUI.parent / "LICENSE.md"}
arquivos |= {n: runtime / n for n in ("mpv.exe", "stremio-runtime.exe", "server.js")}
arquivos |= {n: AQUI / n for n in ("engine.cjs", "player.lua", "README.md", "FONTS-LICENSE.txt",
                                   "RUIDO-LICENSE.txt", "STREMIO-CORE-LICENSE.md")}
with tempfile.TemporaryDirectory() as t:
    t = Path(t)
    (t / "origem").mkdir()
    for nome, p in arquivos.items():
        shutil.copyfile(p, t / "origem" / nome)
    (t / "apagar.nsh").write_text("".join(f'Delete "$INSTDIR\\{n}"\n' for n in arquivos), "utf8")
    arte = Image.open(AQUI / "assets/marca/icone.png").convert("RGBA")
    arte.save(t / "app.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    destino.parent.mkdir(parents=True, exist_ok=True)
    r = subprocess.run([NSIS, "/V2", "/INPUTCHARSET", "UTF8", f"/DORIGEM={t / 'origem'}", f"/DDESTINO={destino}",
                        f"/DICONE={t / 'app.ico'}", f"/DVERSAO={VERSAO}", AQUI / "instalador.nsi"],
                       capture_output=True, text=True, errors="replace", stdin=subprocess.DEVNULL)
    if r.returncode:
        sys.exit(r.stdout + r.stderr)
print(destino, round(destino.stat().st_size / 1e6, 1), "MB")
