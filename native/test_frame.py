"""Test only the window launched here. Run on Windows with Python 3."""
from ctypes import byref, c_void_p, c_longlong, windll, WINFUNCTYPE
from ctypes.wintypes import DWORD, RECT, HWND, LPARAM, POINT, BOOL
from pathlib import Path
from subprocess import Popen, STARTUPINFO, STARTF_USESHOWWINDOW
import os
import sys
import tempfile
import time
from layout_locadora import Layout

user = windll.user32
user.SetThreadDpiAwarenessContext(c_void_p(-4))
user.SendMessageW.restype = c_longlong
exe = Path(sys.argv[1] if len(sys.argv) > 1 else "native/target/release/kai-native.exe").resolve()
scale = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
assert windll.shell32.ExtractIconExW(str(exe), -1, None, None, 0) > 0, "Missing executable icon"


def find_window(pid):
    result = []

    @WINFUNCTYPE(BOOL, HWND, LPARAM)
    def check(handle, _):
        owner = DWORD()
        user.GetWindowThreadProcessId(handle, byref(owner))
        if owner.value == pid and user.IsWindowVisible(handle) and user.GetWindowTextLengthW(handle):
            result.append(handle)
        return True

    for _ in range(75):
        user.EnumWindows(check, 0)
        if result:
            return result[0]
        time.sleep(0.08)
    raise AssertionError("Window missing")


def packed(x, y):
    return (y << 16) | (x & 65535)


def check_frame(h):
    def wait_for_zoom(expected, action):
        # A software renderer may still be painting the resized desktop.
        start = time.monotonic()
        while bool(user.IsZoomed(h)) != expected:
            if time.monotonic() - start > 3:
                raise AssertionError((action, expected))
            time.sleep(0.02)
        user.SendMessageW(h, 0, 0, 0)
        print(f"{action} zoom={expected} after {time.monotonic()-start:.2f}s")
        time.sleep(0.2)

    def point(x, y):
        pt = POINT(round(x * scale), round(y * scale))
        user.ClientToScreen(h, byref(pt))
        return packed(pt.x, pt.y)

    def click(x, y):
        pos = packed(round(x * scale), round(y * scale))
        for msg in (0x200, 0x201, 0x202):
            user.PostMessageW(h, msg, int(msg == 0x201), pos)
        time.sleep(0.4)

    def width():
        r = RECT()
        user.GetClientRect(h, byref(r))
        return r.right / scale

    def lay():
        r = RECT()
        user.GetClientRect(h, byref(r))
        return Layout(r.right / scale, r.bottom / scale)

    time.sleep(0.85)
    for size in (1220, 880, 640):
        user.SetWindowPos(h, 0, 0, 0, round(size * scale), round(620 * scale), 0x16)
        time.sleep(0.36)
        w = width()
        for x, y, code in [(1,1,13), (1,140,10), (33,28,2), (135,28,2),
                           (w/2-44,28,1), (*lay().addons(),1), (*lay().caption(1),9), (*lay().caption(2),1)]:
            hit = user.SendMessageW(h, 0x84, 0, point(x, y))
            assert hit == code, (x, y, w, hit, code)
        print(f"{w} logical pixels at {scale}, all eight hit regions OK")
    for slot in (0,1):
        assert user.SendMessageW(h, 0x7f, slot, 0), "Missing icon"
    click(*lay().addons())
    assert user.SendMessageW(h, 0x84, 0, point(width()/2-44,27)) == 2, "Modal missing"
    user.PostMessageW(h, 0x100, 27, 1)
    user.PostMessageW(h, 0x101, 27, 1)
    time.sleep(0.35)
    assert user.SendMessageW(h, 0x84, 0, point(width()/2-44,27)) == 1, "Escape failed"
    print("Sources dialog and Escape OK")
    for zoom in (True, False):
        user.PostMessageW(h, 0xa3, 2, point(135,28))
        wait_for_zoom(zoom, "Double click")
    print("Icons and caption double-click OK")
    for zoom in (True, False):
        pos = point(*lay().caption(1))
        user.PostMessageW(h, 0xa1, 9, pos)
        user.PostMessageW(h, 0xa2, 9, pos)
        wait_for_zoom(zoom, "Maximize click")
    click(*lay().caption(0))
    assert user.IsIconic(h), "Minimize failed"
    user.PostMessageW(h, 0x112, 0xf120, 0)
    time.sleep(0.4)
    click(*lay().caption(2))


with tempfile.TemporaryDirectory(prefix="kai-frame-") as temp:
    env = dict(os.environ, LOCALAPPDATA=temp, USERPROFILE=temp, SLINT_SCALE_FACTOR=str(scale))
    os.mkdir(os.path.join(temp, "Kai Native"))
    with open(os.path.join(temp, "Kai Native", "ajustes.json"), "w") as f:
        f.write('{"tray":false,"notify":false,"episodes":false}')
    startup = STARTUPINFO()
    startup.dwFlags |= STARTF_USESHOWWINDOW
    with Popen([exe], cwd=temp, env=env, startupinfo=startup) as proc:
        try:
            check_frame(find_window(proc.pid))
            assert proc.wait(timeout=4) == 0
            print("Maximize, restore, minimize, close OK")
        finally:
            if proc.poll() is None:
                proc.kill()
