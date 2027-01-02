"""Launch the real Kai executable with a temporary library and generated video."""
import ctypes as c
from ctypes.wintypes import BOOL, HWND, LPARAM, DWORD, RECT
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

u = c.windll.user32
u.SetThreadDpiAwarenessContext(c.c_void_p(-4))
exe = Path(sys.argv[1]).resolve()
ffmpeg = Path(os.environ.get("KAI_RUNTIME",Path.home()/"Downloads/Stremio Kai Cinema"))/"ffmpeg.exe"
scale = float(sys.argv[2]) if len(sys.argv)>2 else 1

def windows(parent=0):
    result = []
    @c.WINFUNCTYPE(BOOL,HWND,LPARAM)
    def record(h,_):
        pid=DWORD()
        u.GetWindowThreadProcessId(h,c.byref(pid))
        result.append((h,pid.value))
        return True
    if parent:
        u.EnumChildWindows(parent,record,0)
    else:
        u.EnumWindows(record,0)
    return result

def wait(condition, message, timeout=11):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        item=condition()
        if item:
            return item
        time.sleep(0.06)
    raise AssertionError(message() if callable(message) else message)

from layout_locadora import Layout
L=Layout(1050,680)

def size(h):
    r=RECT()
    u.GetClientRect(h,c.byref(r))
    return (r.right,r.bottom)

def click(h,x,y):
    pos=round(x*scale) | (round(y*scale)<<16)
    for msg in (0x200,0x201,0x202):
        u.PostMessageW(h,msg,int(msg==0x201),pos)
    time.sleep(0.33)

def drag(h,points):
    for i,(x,y) in enumerate(points):
        pos=round(x*scale) | (round(y*scale)<<16)
        if i==0:
            u.PostMessageW(h,0x200,0,pos)
            u.PostMessageW(h,0x201,1,pos)
        else:
            u.PostMessageW(h,0x200,1,pos)
        time.sleep(0.05)
    u.PostMessageW(h,0x202,0,pos)

def wheel(h,x,y,steps):
    point=(c.c_long*2)(round(x*scale),round(y*scale))
    u.ClientToScreen(h,point)
    for _ in range(abs(steps)):
        u.PostMessageW(h,0x20a,(120 if steps>0 else -120)<<16,(point[0]&0xffff)|((point[1]&0xffff)<<16))
        time.sleep(0.08)

def yellow(h,base,x,y):
    from PIL import Image
    capture(h,base/"tela.png")
    with Image.open(base/"tela.png") as im:
        red,green,blue=im.getpixel((round(x*scale),round(y*scale)))
    return red>200 and green>170 and blue<120

def key(h,k):
    u.PostMessageW(h,0x100,k,1)
    u.PostMessageW(h,0x101,k,0xc0000001)
    time.sleep(0.35)

def capture(h, path):
    from PIL import Image
    g=c.windll.gdi32
    w,height=size(h)
    dc=u.GetDC(h)
    target=g.CreateCompatibleDC(dc)
    bitmap=g.CreateCompatibleBitmap(dc,w,height)
    old=g.SelectObject(target,bitmap)
    try:
        assert u.PrintWindow(h,target,3)
        data=c.create_string_buffer(w*height*4)
        g.GetBitmapBits(bitmap,len(data),data)
        Image.frombytes("RGB",(w,height),data.raw,"raw","BGRX").save(path)
    finally:
        g.SelectObject(target,old)
        g.DeleteObject(bitmap)
        g.DeleteDC(target)
        u.ReleaseDC(h,dc)

def seed_fixture(base, clip):
    """Build an isolated runtime copy. All BitTorrent sockets use loopback."""
    import shutil
    project=Path(__file__).resolve().parent
    dist=base/"fixture"
    dist.mkdir()
    for f in ("kai-native.exe","player.lua","mpv.exe"):
        shutil.copy2(exe.parent/f,dist/f)
    for f in ("server.js","stremio-runtime.exe"):
        shutil.copy2(ffmpeg.parent/f,dist/f)
    peer=(project.parent/"tests/private-peer.cjs").read_text(encoding="utf8")
    seed=peer[peer.index("const seed ="):peer.index("vm.compileFunction")]
    seed+=peer[peer.index("seed.on("):peer.index("seed.listen(")]
    stub=(project/"src/test_peer.cjs").read_text(encoding="utf8")
    (dist/"test-only.cjs").write_text(stub.replace("// INJECT_SEED",seed),encoding="utf8")
    launch=(project/"engine.cjs").read_text(encoding="utf8")
    marker="engine.engine = load(816);"
    assert marker in launch
    (dist/"engine.cjs").write_text(launch.replace(marker,marker+" require('./test-only.cjs')(load,engine);"),encoding="utf8")
    clip.rename(dist/"test.mkv")
    (base/"Kai Native").mkdir(exist_ok=True)
    # Sem bandeja, fechar encerra o processo, como o teste espera.
    (base/"Kai Native/library.json").write_text(json.dumps({"saved":[{"id":"a"*40,"kind":"torrent","name":"Cena de teste"}]}))
    return dist/"kai-native.exe"

def test_torrent(h,base):
    click(h,*L.tape(3))
    click(h,*L.card(0))
    def start():
        if not u.GetDlgItem(h,5170):
            click(h,*L.option(0))
        return u.GetDlgItem(h,5170)
    host=wait(start,"No torrent surface",14)
    wait(lambda:u.IsWindowVisible(host),"No torrent video",25)
    time.sleep(0.4)
    click(h,840,27)
    time.sleep(1.4)
    if os.getenv("KAI_TEST_CAPTURE"): capture(h,os.environ["KAI_TEST_CAPTURE"])
    folder=base/"Videos/Stremio Kai"
    file=wait(lambda:next(folder.glob("*.mkv"),None),"Pre-download failed",38)
    assert file.read_bytes()==(base/"fixture/test.mkv").read_bytes()
    assert u.IsWindowVisible(host)
    print("Private torrent is playing in the Kai window. Download byte comparison passed.",flush=True)
    key(h,27)
    wait(lambda:not u.IsWindow(host),"Torrent close failed")
    u.PostMessageW(h,0x10,0,0)
    assert proc.wait(timeout=5)==0

def test_volume(h,base,again=False):
    """A barra fica onde foi solta, e o MPV confirma o valor."""
    left,wide,y=680,86,644
    at=lambda f:(left+wide*f,y)
    def volume():
        try: return json.loads((base/"Kai Native/library.json").read_text(encoding="utf-8")).get("volume") or 0
        except (OSError,ValueError): return 0
    if again:
        assert not yellow(h,base,*at(.7)),"Volume forgotten between videos"
        return
    assert yellow(h,base,*at(.7)),"Volume must start full"
    drag(h,[at(.95),at(.8),at(.6),at(.4),at(.25)])
    for _ in range(4):
        time.sleep(0.4)
        assert not yellow(h,base,*at(.7)),"Volume bar jumped back after release"
    assert yellow(h,base,*at(.12)),"Volume bar is empty"
    u.PostMessageW(h,0x200,0,round(300*scale)|(round(300*scale)<<16))
    wait(lambda:abs(volume()-25)<3,lambda:f"MPV volume is not 25: {volume()}")
    key(h,0x26)
    wait(lambda:abs(volume()-30)<3,"Keyboard volume is not 30")
    wheel(h,400,644,2)
    wait(lambda:abs(volume()-40)<3,"Wheel volume is not 40")
    wait(lambda:yellow(h,base,*at(.2)),"Volume at 40 not shown")
    click(h,653,644)
    wait(lambda:not yellow(h,base,*at(.2)),"Mute not shown")
    click(h,653,644)
    time.sleep(0.3)
    wait(lambda:yellow(h,base,*at(.2)),"Unmute not shown")
    print("Volume drag, keyboard, wheel and mute OK",volume(),flush=True)

def play(proc,base):
    h=wait(lambda:next((i for i,p in windows() if p==proc.pid and u.IsWindowVisible(i) and u.GetWindowTextLengthW(i)),0),"Kai missing")
    print("Kai",h,flush=True)
    time.sleep(0.7)
    u.SetWindowPos(h,0,0,0,round(1050*scale),round(680*scale),0x16)
    time.sleep(0.45)
    if torrent:
        return test_torrent(h,base)
    click(h,*L.tape(3))
    click(h,*L.slip(0))
    host=wait(lambda:u.GetDlgItem(h,5170),"Surface missing")
    child,pid=wait(lambda:next(((i,p) for i,p in windows(host) if p!=proc.pid),None),"MPV child missing")
    print("Video",host,child,pid,size(host),size(child),flush=True)
    wait(lambda:u.IsWindowVisible(child),"MPV never ready")
    def check():
        assert u.IsChild(h,child) and u.IsWindowVisible(child)
        visible=[i for i,p in windows() if p in (pid,proc.pid) and u.IsWindowVisible(i)]
        # Winit also has a zero-size event target.
        assert [i for i in visible if size(i)[0]>0 and size(i)[1]>0]==[h],visible
        wait(lambda:size(child)==size(host),"MPV size mismatch")
    check()
    assert abs(size(host)[1]-532*scale)<2
    test_volume(h,base)
    key(h,0x27)
    time.sleep(0.55)
    key(h,0x20)
    def saved():
        f=base/"Kai Native/library.json"
        if not f.exists():
            return 0
        entries=json.loads(f.read_text(encoding="utf-8"))["history"]
        return entries[0]["seconds"] if entries else 0
    wait(lambda:saved()>=9,"No seek/progress")
    print("Seek OK",saved(),flush=True)
    if os.getenv("KAI_TEST_CAPTURE"):
        capture(h,os.environ["KAI_TEST_CAPTURE"])
    click(h,1050-16-24,680-94+34+25)
    wait(lambda:size(host)[1] >= size(h)[1]-96*scale,"Fullscreen failed")
    check()
    time.sleep(0.45)
    print("Fullscreen",size(h),size(host),flush=True)
    key(h,27)
    wait(lambda:abs(size(host)[1]-532*scale)<2,"Restore failed")
    check()
    click(h,35,27)
    wait(lambda:not u.IsWindow(host),"Back failed")
    assert not u.IsWindow(child)
    assert 9<=saved()<36, saved()
    print("Back, pause and resume point OK",saved(),flush=True)
    click(h,*L.slip(0))
    host=wait(lambda:u.GetDlgItem(h,5170),"Reopen failed")
    wait(lambda:u.IsWindowVisible(host),"Replay never ready")
    time.sleep(1.5)
    test_volume(h,base,True)
    key(h,27)
    wait(lambda:not u.IsWindow(host),"Escape failed")
    assert saved()>=10,saved()
    click(h,*L.slip(0))
    host=wait(lambda:u.GetDlgItem(h,5170),"Third play failed")
    wait(lambda:u.IsWindowVisible(host),"Playback never ready")
    click(h,1000,602)
    wait(lambda:not u.IsWindow(host),"No automatic return after the end")
    assert saved()==0,(base/"Kai Native/library.json").read_text("utf8")[:1500]
    print("Seek bar and automatic return OK",flush=True)
    u.PostMessageW(h,0x10,0,0)
    assert proc.wait(timeout=5)==0
    print("Resume and close OK",flush=True)

if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="kai-video-", ignore_cleanup_errors=True) as temp:
        base=Path(temp)
        folder=base/"Videos/Stremio Kai"
        folder.mkdir(parents=True)
        sp.run([ffmpeg,"-v","error","-f","lavfi","-i","testsrc2=s=640x360:r=24","-t","45","-c:v","mpeg4","-q:v","5",folder/"A viagem.mkv"],check=True)
        (base/"Kai Native").mkdir()
        (base/"Kai Native/ajustes.json").write_text(json.dumps({"tray":False,"notify":False,"episodes":False}))
        torrent="--torrent" in sys.argv
        binary=seed_fixture(base,folder/"A viagem.mkv") if torrent else exe
        si=sp.STARTUPINFO()
        si.dwFlags |= sp.STARTF_USESHOWWINDOW
        with sp.Popen([binary],cwd=temp,env=dict(os.environ,LOCALAPPDATA=temp,USERPROFILE=temp,SLINT_SCALE_FACTOR=str(scale)),startupinfo=si) as proc:
            try:
                play(proc,base)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                time.sleep(0.6)
