"""O caminho dos outros computadores, conferido no Windows: MPV embutido, tela cheia e player suspenso.

uso: py -3 test_mesa.py <kai-native.exe compilado com --features portatil> [escala]
KAI_LIBMPV aponta para a libmpv-2.dll."""
import ctypes as c
import json, os, subprocess as sp, sys, tempfile, time
from pathlib import Path
from PIL import Image, ImageChops
from layout_locadora import Layout
from test_player import L, capture, click, exe, ffmpeg, scale, size, u, wait, wheel, windows, yellow

def key(h,k):
    """O winit lê a letra pelo código físico da tecla."""
    code=u.MapVirtualKeyW(k,0)<<16 | (1<<24 if 0x25<=k<=0x28 else 0)
    u.PostMessageW(h,0x100,k,1|code); time.sleep(.06); u.PostMessageW(h,0x101,k,0xc0000001|code)
    time.sleep(.35)

def shot(h,path,box=None):
    capture(h,path)
    with Image.open(path) as im:
        return im.crop([round(v*scale) for v in box]).copy() if box else im.copy()

def lively(im):
    """O vídeo de teste tem muitas cores fortes. Uma tela preta ou parada não passa."""
    small=im.convert("RGB").resize((48,27))
    return sum(max(p)-min(p)>90 for p in small.get_flattened_data())>300

def moving(h,base,box):
    a=shot(h,base/"a.png",box); time.sleep(.5); b=shot(h,base/"b.png",box)
    return ImageChops.difference(a,b).convert("L").point(lambda v:255*(v>40)).getbbox() is not None

def top(proc):
    return [h for h,p in windows() if p==proc.pid and u.IsWindowVisible(h) and min(size(h))>0]

def play(proc,base):
    keep=os.getenv("KAI_TEST_CAPTURE")
    h=wait(lambda:next((i for i in top(proc) if u.GetWindowTextLengthW(i)),0),"Kai missing")
    time.sleep(.8)
    u.SetWindowPos(h,0,0,0,round(1050*scale),round(680*scale),0x16)
    time.sleep(.5)
    assert size(h)==(round(1050*scale),round(680*scale)),f"System frame still there {size(h)}"
    middle=lambda:size(h)[0]/scale-6-1.5*Layout(size(h)[0]/scale,size(h)[1]/scale).cell
    click(h,middle(),27); wait(lambda:u.IsZoomed(h),"Maximize button failed"); time.sleep(.4)
    click(h,middle(),27); wait(lambda:not u.IsZoomed(h),"Restore button failed"); time.sleep(.4)
    print("Own title bar OK",flush=True)
    film=(0,54,1050,586); library=base/"Kai Native/library.json"
    def data():
        try: return json.loads(library.read_text("utf-8"))
        except (OSError,ValueError): return {}
    saved=lambda:(data().get("history") or [{}])[0].get("seconds",0)
    def begin():
        click(h,*L.slip(0))
        u.PostMessageW(h,0x200,0,round(300*scale)|(round(20*scale)<<16))
        wait(lambda:lively(shot(h,base/"tela.png",film)),"No picture inside the window",15)
    click(h,*L.tape(3)); begin()
    assert top(proc)==[h],"The film opened another window"
    assert moving(h,base,film),"The film is frozen"
    print("Embedded video OK",flush=True)
    if keep: shot(h,keep+"-janela.png")

    # Pausar congela, a seta avança e o volume obedece.
    key(h,0x27); time.sleep(.5); key(h,0x20); time.sleep(.5)
    assert not moving(h,base,film),"Pause does not freeze"
    wait(lambda:saved()>=9,lambda:f"No seek/progress {saved()}")
    key(h,0x28); wheel(h,400,300,-2)
    wait(lambda:abs((data().get("volume") or 0)-85)<1,lambda:f"Volume {data().get('volume')}")
    click(h,500,300); time.sleep(.3)
    assert moving(h,base,film),"Click on the film does not resume"
    print("Keys, wheel and click OK",saved(),flush=True)

    # Gaveta: o vídeo encolhe e continua.
    key(h,0x4a)
    wait(lambda:lively(shot(h,base/"tela.png",(0,54,690,586))) and not lively(shot(h,base/"tela.png",(700,54,1050,586))),"Drawer over the film")
    if keep: shot(h,keep+"-gaveta.png")
    key(h,0x4a)
    wait(lambda:lively(shot(h,base/"tela.png",(700,54,1050,586))),"Drawer did not close")

    key(h,0x46)
    full=wait(lambda:size(h)[1]>=u.GetSystemMetrics(1) and size(h),"Fullscreen failed")
    assert lively(shot(h,base/"tela.png",(0,0,full[0]/scale,full[1]/scale))),"No picture in fullscreen"
    wait(lambda:not yellow(h,base,74,full[1]/scale-36),"Controls stay over the film",8)
    if keep: shot(h,keep+"-cheia.png")
    key(h,0x1b)
    wait(lambda:size(h)==(round(1050*scale),round(680*scale)),lambda:f"Restore failed {size(h)}")
    print("Drawer and fullscreen OK",full,flush=True)

    # Suspenso: outra janela, por cima, com o mesmo filme. A principal volta ao catálogo.
    before=saved(); key(h,0x49)
    m=wait(lambda:next((i for i in top(proc) if i!=h),0),"No floating window")
    strip=40*scale
    wait(lambda:abs((size(m)[1]-strip)*16/9-size(m)[0])<4,lambda:f"Shape {size(m)}")
    assert u.GetWindowLongW(m,-20)&8,"Not always on top"
    area=lambda:(0,0,size(m)[0]/scale,size(m)[1]/scale-40)
    wait(lambda:lively(shot(m,base/"mini.png",area())),"No picture in the floating window",8)
    assert moving(m,base,area()),"Floating film is frozen"
    assert not lively(shot(h,base/"tela.png",film)),"Film still in the main window"
    if keep: shot(m,keep+"-suspenso.png"); shot(h,keep+"-catalogo.png")
    click(m,20,size(m)[1]/scale-18); time.sleep(.4)
    assert not moving(m,base,area()),"Floating pause failed"
    click(m,20,size(m)[1]/scale-18); time.sleep(.4)
    assert moving(m,base,area()),"Floating resume failed"
    click(m,size(m)[0]/scale-60,size(m)[1]/scale-18)
    wait(lambda:top(proc)==[h],"Floating window did not close")
    wait(lambda:lively(shot(h,base/"tela.png",film)),"Film did not come back",8)
    assert moving(h,base,film)
    print("Floating player OK",before,saved(),flush=True)

    # Fechar o suspenso encerra o filme e guarda o ponto.
    key(h,0x49)
    m=wait(lambda:next((i for i in top(proc) if i!=h),0),"No second floating window")
    wait(lambda:lively(shot(m,base/"mini.png",area())),"No picture the second time",8)
    click(m,size(m)[0]/scale-20,size(m)[1]/scale-18)
    wait(lambda:top(proc)==[h],"Close from the floating window failed")
    assert 9<=saved()<44,saved()
    begin()
    click(h,1000,602)
    wait(lambda:not lively(shot(h,base/"tela.png",film)),"No automatic return after the end",14)
    wait(lambda:saved()==0,lambda:f"Film not finished {saved()}")
    print("Close, resume and automatic return OK",flush=True)
    u.PostMessageW(h,0x10,0,0)
    assert proc.wait(timeout=6)==0
    print("Exit OK",flush=True)

if __name__=="__main__":
    with tempfile.TemporaryDirectory(prefix="kai-mesa-",ignore_cleanup_errors=True) as temp:
        base=Path(temp); folder=base/"Videos/Stremio Kai"; folder.mkdir(parents=True)
        sp.run([ffmpeg,"-v","error","-f","lavfi","-i","testsrc2=s=640x360:r=24","-t","45","-c:v","mpeg4","-q:v","5",folder/"A viagem.mkv"],check=True)
        (base/"Kai Native").mkdir()
        (base/"Kai Native/ajustes.json").write_text(json.dumps({"tray":False,"notify":False,"episodes":False}))
        env=dict(os.environ,LOCALAPPDATA=temp,USERPROFILE=temp,SLINT_SCALE_FACTOR=str(scale))
        env.setdefault("KAI_LIBMPV",str(ffmpeg.parent/"libmpv-2.dll"))
        with sp.Popen([exe],cwd=temp,env=env,stderr=sp.STDOUT) as proc:
            try: play(proc,base)
            except AssertionError:
                for i,h in enumerate(top(proc)): shot(h,(os.getenv("KAI_TEST_CAPTURE") or str(Path(tempfile.gettempdir())/"kai-mesa"))+f"-falha{i}.png")
                raise
            finally:
                if proc.poll() is None: proc.kill(); proc.wait()
                time.sleep(.6)
