"""Bandeja, cópia única, player suspenso, setas e ajustes, com o executável de verdade."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time
import ctypes as c
from test_player import u, c, wait, windows, size, click, key, capture, exe, ffmpeg, L, scale

shots = os.environ.get("KAI_TEST_SHOTS")
def shot(h, name):
    if shots:
        time.sleep(0.35)
        capture(h, Path(shots) / f"{name}.png")
def title(h):
    text = c.create_unicode_buffer(200)
    u.GetWindowTextW(h, text, 200)
    return text.value
def main_window(pid):
    return next((h for h, p in windows() if p == pid and title(h).endswith("FLIX")), 0)
def mini(pid):
    return next((h for h, p in windows() if p == pid and u.IsWindowVisible(h) and 100 < size(h)[0] < 700 and u.GetWindowLongW(h, -20) & 8), 0)
def prefs(base):
    return json.loads((base / "Kai Native/ajustes.json").read_text(encoding="utf-8"))

def test(run, base):
    proc = run()
    h = wait(lambda: main_window(proc.pid), "Kai missing")
    wait(lambda: u.IsWindowVisible(h), "Kai hidden")
    time.sleep(0.8)
    u.SetWindowPos(h, 0, 40, 40, round(1050 * scale), round(680 * scale), 0x14)
    time.sleep(0.5)
    shot(h, "1-inicio")

    # A última fita abre os Ajustes. A primeira linha é a bandeja, e vale na hora.
    click(h, *L.tape(9))
    shot(h, "1b-ajustes")
    for tray in (False, True):
        click(h, *L.option(1))
        wait(lambda: prefs(base)["tray"] is tray, "Settings tape does not reach the tray option")
    key(h, 27)

    # Setas levam o foco pelos cartões. Enter abre.
    click(h, *L.tape(3))
    shot(h, "2-downloads")
    key(h, 0x28)
    key(h, 0x28)
    shot(h, "3-foco")

    # Fechar esconde. Abrir de novo traz a mesma janela.
    u.PostMessageW(h, 0x10, 0, 0)
    wait(lambda: not u.IsWindowVisible(h), "Close did not hide to the tray")
    assert proc.poll() is None
    assert run().wait(timeout=8) == 0, "Second copy stayed open"
    wait(lambda: u.IsWindowVisible(h), "Second launch did not bring the window back")
    saved = prefs(base)
    assert saved["told"] and saved["window"], saved
    print("Tray and single instance OK", flush=True)

    # Player suspenso.
    click(h, *L.tape(3))
    click(h, *L.slip(0, True))
    host = wait(lambda: u.GetDlgItem(h, 5170), "Surface missing")
    wait(lambda: u.IsWindowVisible(host), "Video never ready")
    time.sleep(0.6)
    shot(h, "4-player")
    key(h, ord("O"))
    shot(h, "5-gaveta")
    # As setas andam pela gaveta: velocidade sobe e o volume fica.
    key(h, 0x28)
    key(h, 0x27)
    shot(h, "5b-velocidade")
    key(h, ord("J"))
    shot(h, "5c-legendas")
    key(h, ord("O"))
    narrow = size(host)[0]
    assert narrow < size(h)[0] - 200 * scale, (narrow, size(h))
    key(h, 27)
    wait(lambda: size(host)[0] > narrow, "Side drawer did not close")
    key(h, ord("I"))
    small = wait(lambda: mini(proc.pid), "Mini player missing")
    wait(lambda: u.GetParent(host) == small and u.IsWindowVisible(host), "Video did not move to the mini player")
    time.sleep(0.4)
    shot(h, "6-catalogo-com-mini")
    shot(small, "7-mini")
    click(h, *L.tape(3))
    u.PostMessageW(h, 0x10, 0, 0)
    wait(lambda: not u.IsWindowVisible(h), "Close with mini did not hide")
    assert u.IsWindowVisible(small), "Mini player must survive"
    key(small, 27)
    time.sleep(0.5)
    print("Mini player OK, after Esc:", title(h), bool(u.IsWindow(small)), flush=True)
    assert run().wait(timeout=8) == 0
    wait(lambda: u.IsWindowVisible(h), "Window did not return")

    # Encerrar por fora.
    assert run("--sair").wait(timeout=8) == 0
    assert proc.wait(timeout=8) == 0, "Did not quit"
    print("Quit from the command line OK", flush=True)

    # Volta ao mesmo lugar.
    proc = run()
    h = wait(lambda: main_window(proc.pid), "Kai missing")
    wait(lambda: u.IsWindowVisible(h), "Kai hidden")
    time.sleep(0.8)
    assert abs(size(h)[0] - 1050 * scale) < 24, size(h)
    assert run("--sair").wait(timeout=8) == 0
    assert proc.wait(timeout=8) == 0
    # Direto na bandeja, como ao ligar o computador.
    proc = run("--bandeja")
    time.sleep(2.5)
    assert not any(p == proc.pid and u.IsWindowVisible(i) and size(i)[0] > 100 for i, p in windows()), "Tray start shows a window"
    assert run("--sair").wait(timeout=8) == 0
    assert proc.wait(timeout=8) == 0
    print("Window place and tray start OK", flush=True)

if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="kai-extras-", ignore_cleanup_errors=True) as temp:
        base = Path(temp)
        folder = base / "Videos/Stremio Kai"
        folder.mkdir(parents=True)
        (base / "Kai Native").mkdir()
        (base / "Kai Native/ajustes.json").write_text(json.dumps({"notify": False, "episodes": False}))
        # Um título salvo divide Minha lista com os vídeos baixados.
        (base / "Kai Native/library.json").write_text(json.dumps({"saved": [{"id": "tt0000001", "kind": "movie", "name": "Guardado"}]}))
        for name in ("A viagem", "B viagem", "C viagem"):
            sp.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=24", "-t", "45", "-c:v", "mpeg4", "-q:v", "5", folder / f"{name}.mkv"], check=True)
        si = sp.STARTUPINFO()
        si.dwFlags |= sp.STARTF_USESHOWWINDOW
        si.wShowWindow = 8
        started = []
        def run(*args):
            p = sp.Popen([exe, *args], cwd=temp, env=dict(os.environ, LOCALAPPDATA=temp, USERPROFILE=temp, SLINT_SCALE_FACTOR=str(scale)), startupinfo=si)
            started.append(p)
            return p
        try:
            test(run, base)
        finally:
            for p in started:
                if p.poll() is None:
                    p.kill()
                    p.wait()
            time.sleep(0.6)
