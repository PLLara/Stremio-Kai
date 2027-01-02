"""Faixa cinza e velocidade no player, com um servidor local que entrega devagar."""
import http.server, json, os, re, subprocess as sp, sys, tempfile, threading, time
from pathlib import Path
from urllib.parse import unquote
from PIL import Image

sys.argv[2:]=["1"]
from test_player import u, windows, wait, click, key, capture, exe, ffmpeg
from layout_locadora import Layout

W,H=1334,850
L=Layout(W,H)
RATE=1_200_000
ID={"id":"org.kai.rede","name":"Rede","version":"1.0.0","types":["film"],"idPrefixes":["demo:"],
    "catalogs":[{"id":"cinema","type":"film","name":"Curtas"}],"resources":["catalog","meta","stream"]}
item={"type":"film","id":"demo:a","name":"A viagem"}
asked=[]
class Fixture(http.server.BaseHTTPRequestHandler):
    protocol_version="HTTP/1.1"
    def log_message(self,*args): pass
    def do_GET(self):
        path=unquote(self.path)
        answers={"/manifest.json":ID,"/catalog/film/cinema.json":{"metas":[item]},
            "/meta/film/demo:a.json":{"meta":dict(item,videos=[{"id":"demo:a","title":"Curta","season":1,"episode":1}])},
            "/stream/film/demo:a.json":{"streams":[{"url":server_url+"/video.mkv","name":"1080p","behaviorHints":{"filename":"A.Viagem.1080p.mkv"}}]}}
        if path!="/video.mkv":
            data=json.dumps(answers.get(path,{})).encode()
            self.send_response(200 if path in answers else 404)
            self.send_header("Content-Type","application/json")
            self.send_header("Content-Length",str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        m=re.match(r"bytes=(\d+)-(\d*)",self.headers.get("Range",""))
        start=int(m[1]) if m else 0
        asked.append(start)
        self.send_response(206 if m else 200)
        self.send_header("Content-Type","video/x-matroska")
        self.send_header("Accept-Ranges","bytes")
        self.send_header("Content-Length",str(len(video)-start))
        if m: self.send_header("Content-Range",f"bytes {start}-{len(video)-1}/{len(video)}")
        self.end_headers()
        try:
            for i in range(start,len(video),RATE//20):
                self.wfile.write(video[i:i+RATE//20])
                time.sleep(.05)
        except OSError: pass

def bands(h,base):
    """Lê a barra: onde há amarelo, cinza e fundo, de 0 a 1."""
    capture(h,base/"tela.png")
    with Image.open(base/"tela.png") as im:
        row=[im.getpixel((24+round(i/1000*(W-48)),H-94+4+12)) for i in range(1001)]
    out=[]
    for i,(r,g,b) in enumerate(row):
        kind="amarelo" if r>200 and b<120 else "cinza" if abs(r-141)<9 and abs(g-138)<9 and abs(b-130)<9 else "fundo" if r<70 else None
        if kind and (not out or out[-1][0]!=kind): out.append([kind,i/1000,i/1000])
        elif kind: out[-1][2]=i/1000
    return [b for b in out if b[2]-b[1]>.003]
def grey(h,base): return [b[1:] for b in bands(h,base) if b[0]=="cinza"]
def snap(h,name):
    if d:=os.getenv("KAI_REDE_CAPTURE"): capture(h,Path(d)/(name+".png"))

def test(h,base):
    time.sleep(.6)
    u.SetWindowPos(h,0,0,0,W,H,0x16)
    time.sleep(.6)
    click(h,*L.addons()); click(h,*L.option(0,True)); click(h,*L.option(0))
    time.sleep(1)
    click(h,*L.card(0)); time.sleep(.6)
    click(h,*L.release(0,True)); time.sleep(.8)
    snap(h,"fontes")
    click(h,*L.release(0))
    host=wait(lambda:u.GetDlgItem(h,5170),"Player não abriu")
    wait(lambda:u.IsWindowVisible(host),"Vídeo não apareceu",15)
    time.sleep(3.5)
    first=grey(h,base); snap(h,"carregando")
    assert first,bands(h,base)
    time.sleep(6)
    later=grey(h,base)
    grown=later[0][1]-first[0][1]
    real=RATE*6/len(video)
    print("Faixa cinza",first,"->",later,f"cresceu {grown:.3f}, esperado perto de {real:.3f}",flush=True)
    assert real*.5<grown<real*1.9
    assert later[-1][1]<.9,"Marcou como carregado o que ainda não veio"
    # Um salto para a frente abre um segundo trecho, com um vão no meio.
    n=len(asked)
    click(h,24+.7*(W-48),H-94+4+12)
    u.PostMessageW(h,0x200,0,300|(300<<16))
    wait(lambda:len(asked)>n,"O salto não pediu outro trecho")
    time.sleep(4)
    jumped=bands(h,base); snap(h,"salto")
    print("Depois do salto",jumped,flush=True)
    assert any(k=="cinza" and .69<a<.73 for k,a,b in jumped),"Sem cinza depois do salto"
    key(h,27)
    wait(lambda:not u.IsWindow(host),"Não voltou ao catálogo")
    print("PASS faixa carregada e velocidade",flush=True)

with tempfile.TemporaryDirectory(prefix="kai-rede-",ignore_cleanup_errors=True) as temp:
    base=Path(temp); clip=base/"v.mkv"
    sp.run([ffmpeg,"-v","error","-f","lavfi","-i","testsrc2=s=640x360:r=24,noise=alls=25:allf=t","-t","240","-c:v","mpeg4","-b:v","3200k",clip],check=True)
    video=clip.read_bytes(); clip.unlink()
    print("Vídeo",round(len(video)/1e6,1),"MB",flush=True)
    with http.server.ThreadingHTTPServer(("127.0.0.1",0),Fixture) as server:
        server_url=f"http://127.0.0.1:{server.server_port}"
        (base/"Kai Native").mkdir()
        (base/"Kai Native/ajustes.json").write_text(json.dumps({"tray":False,"notify":False,"episodes":False}))
        (base/"Kai Native/library.json").write_text(json.dumps({"addons":[server_url+"/manifest.json"]}))
        threading.Thread(target=server.serve_forever,daemon=True).start()
        si=sp.STARTUPINFO(); si.dwFlags|=sp.STARTF_USESHOWWINDOW
        with sp.Popen([exe],cwd=temp,env=dict(os.environ,LOCALAPPDATA=temp,USERPROFILE=temp,SLINT_SCALE_FACTOR="1"),startupinfo=si) as proc:
            try:
                h=wait(lambda:next((h for h,p in windows() if p==proc.pid and u.IsWindowVisible(h) and u.GetWindowTextLengthW(h)),0),"Janela não abriu",25)
                test(h,base)
            finally:
                if proc.poll() is None: proc.kill(); proc.wait()
                server.shutdown()
