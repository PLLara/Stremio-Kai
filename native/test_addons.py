"""Windows GUI integration. All media and addon requests use an isolated fixture."""
import http.server
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import threading
import time
from urllib.parse import unquote

from test_player import u, windows, wait, click, key, capture, exe, ffmpeg, L

requests = []
manifest = {
    "id":"org.kai.fixture","name":"Clube de cinema","version":"1.0.0",
    "types":["film"],"idPrefixes":["demo:"],
    "catalogs":[{"id":"cinema","type":"film","name":"Curtas","extra":[{"name":"skip"}]}],
    "resources":["catalog", "meta", {"name":"stream","types":["film"],"idPrefixes":["demo:"]}, "subtitles"],
}
item={"type":"film","id":"demo:a/b","name":"A viagem","description":"Curta de teste"}
class Fixture(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_GET(self):
        path=unquote(self.path)
        requests.append(path)
        print(path,flush=True)
        mime="application/json"
        if path=="/manifest.json": data=manifest
        elif path=="/catalog/film/cinema.json": data={"metas":[item]}
        elif path=="/meta/film/demo:a/b.json":
            data={"meta":dict(item,videos=[{"id":"demo:ep1","title":"A chegada","season":1,"episode":1,"overview":"A equipe se reúne para a primeira viagem."},{"id":"demo:ep2","title":"O regresso","season":2,"episode":1}])}
        elif path=="/stream/film/demo:ep1.json":
            data={"streams":[{"infoHash":"a"*40,"fileIdx":7,"name":"1080p","description":"A.Viagem.S01E01.1080p.BluRay.x264-GRUPO 👤 81  2.4 GB"},
                {"url":server_url+"/video.mkv","name":"A.Viagem.S01E01.2160p.WEB-DL.PT-BR.HEVC-GRUPO",
                "behaviorHints":{"filename":"A.Viagem.S01E01.2160p.WEB-DL.PT-BR.HEVC-GRUPO.mkv","videoSize":5123456789,
                "proxyHeaders":{"request":{"X-Kai-Test":"fixture-only"},"response":{}}}}]}
        elif path.startswith("/subtitles/film/demo:ep1/"):
            data={"subtitles":[{"id":"legenda","lang":"pob","label":"Português Brasil","url":server_url+"/video.srt"}]}
        elif path=="/video.srt":
            assert not self.headers.get("X-Kai-Test")
            data="1\n00:00:00,000 --> 00:00:40,000\nLegendas do addon\n\n".encode()
            mime="text/plain"
        elif path=="/video.mkv" and self.headers.get("X-Kai-Test")=="fixture-only":
            data=video
            mime="video/x-matroska"
        else:
            self.send_error(403)
            return
        if not isinstance(data,bytes):
            data=json.dumps(data).encode()
        self.send_response(200)
        self.send_header("Content-Type",mime)
        self.send_header("Content-Length",str(len(data)))
        self.end_headers()
        try:self.wfile.write(data)
        except (ConnectionResetError,BrokenPipeError):pass

def snap(h,name):
    if directory:=os.getenv("KAI_ADDON_CAPTURE"):
        capture(h,str(Path(directory)/(name+".png")))

def cues():
    """Deixas pedidas desde a última leitura."""
    path=Path(os.environ["KAI_SOUND_LOG"])
    lines=path.read_text("utf8").split() if path.exists() else []
    fresh=lines[cues.read:]
    cues.read=len(lines)
    return fresh
cues.read=0
def heard(*names):
    got=cues()
    assert got[-len(names):]==list(names),(got,names)

def test(h,base):
    time.sleep(0.55)
    u.SetWindowPos(h,0,0,0,1050,680,0x16)
    time.sleep(0.5)
    snap(h,"home")
    # O visor alterna normal, baixo e mudo. No mudo nada toca.
    level=base/"Kai Native/som.json"
    cues()
    for n in (1,0):
        click(h,*L.voice())
        wait(lambda:level.exists() and level.read_text()==str(n),f"Volume dos sons não foi para {n}")
    assert cues()==["toggle-liga"]
    snap(h,"mute")
    click(h,*L.voice())
    wait(lambda:level.read_text()=="2","Volume dos sons não voltou")
    library=base/"Kai Native/library.json"
    if direct:
        snap(h,"manage")
        assert "/manifest.json" not in requests
        click(h,L.left+min(980,L.width)-60,L.body+77)
    wait(lambda:library.exists() and json.loads(library.read_text("utf8")).get("installed"),"Install failed")
    if not direct:
        click(h,*L.addons())
    time.sleep(.35)
    snap(h,"installed")
    assert json.loads(library.read_text("utf8"))["installed"][0]["manifest"]["id"]==manifest["id"]
    if direct:
        click(h,*L.option(1,True))
        snap(h,"official")
    key(h,27)
    click(h,*L.addons())
    click(h,*L.option(0,True))
    snap(h,"collections")
    click(h,*L.option(0))
    wait(lambda:"/catalog/film/cinema.json" in requests,"Catalog missing")
    time.sleep(.3)
    snap(h,"catalog")
    click(h,*L.card(0))
    time.sleep(.45)
    snap(h,"episodes")
    heard("open","tap","open","open-leve")
    click(h,*L.release(0,True))
    time.sleep(.4)
    snap(h,"streams")
    heard("tap","open","success-leve")
    click(h,*L.tab(1))
    snap(h,"torrentonly")
    taste=lambda:json.loads((base/"Kai Native/filtros.json").read_text("utf8"))
    assert taste()["include"]==[["Tipo","Torrent"]]
    heard("select")
    click(h,*L.tab(0))
    # Esc fecha só o menu. A lista continua aberta atrás dele.
    click(h,*L.menu())
    snap(h,"menu")
    key(h,27)
    time.sleep(.3)
    assert u.IsWindow(h),"Escape com menu aberto derrubou o app"
    heard("select","open-leve","close-leve")
    if direct:
        click(h,L.left+160,L.body+58)
        for digit in "2160":
            scan=u.MapVirtualKeyW(ord(digit),0) << 16
            u.PostMessageW(h,0x100,ord(digit),scan|1)
            u.PostMessageW(h,0x101,ord(digit),scan|0xc0000001)
            time.sleep(.09)
        time.sleep(.4)
        snap(h,"slug")
        assert "type" in cues()
        # Keep the media path local even if Windows ignored synthetic text input.
        click(h,*L.tab(2))
    else:
        click(h,*L.every())
        snap(h,"panel")
        click(h,*L.first_filter())
        snap(h,"panel4k")
        click(h,L.left+80,680-23)
        assert taste()["include"]==[["Qualidade","4K"]]
    snap(h,"filtered")
    click(h,*L.release(0))
    host=wait(lambda:u.GetDlgItem(h,5170),"No player")
    wait(lambda:u.IsWindowVisible(host),"No video",10)
    time.sleep(.6)
    cues()
    click(h,L.left+100,300)
    assert not cues(),"Som da interface por cima do filme"
    click(h,857,644)
    time.sleep(1)
    snap(h,"subtitles")
    assert u.IsWindowVisible(host),"A gaveta não pode esconder o filme"
    click(h,800,495)
    wait(lambda:"/video.srt" in requests,"No subtitle download")
    wait(lambda:u.IsWindowVisible(host),"No return to player")
    time.sleep(1.4)
    snap(h,"watch")
    assert any("filename=A.Viagem.S01E01" in path for path in requests)
    # O primeiro Esc fecha a gaveta, o segundo fecha o filme.
    key(h,27)
    assert u.IsWindow(host)
    key(h,27)
    wait(lambda:not u.IsWindow(host),"No return to catalog")
    time.sleep(.3)
    assert "close" in cues()
    assert "fixture-only" not in library.read_text("utf8")
    print("PASS addon catalog, meta, stream, headers and external subtitles",flush=True)

with tempfile.TemporaryDirectory(prefix="kai-addons-",ignore_cleanup_errors=True) as temp:
    base=Path(temp)
    clip=base/"movie.mkv"
    sp.run([ffmpeg,"-v","error","-f","lavfi","-i","testsrc2=s=480x270:r=24","-t","45","-c:v","mpeg4","-q:v","7",clip],check=True)
    video=clip.read_bytes()
    with http.server.ThreadingHTTPServer(("127.0.0.1",0),Fixture) as server:
        server_url=f"http://127.0.0.1:{server.server_port}"
        (base/"Kai Native").mkdir()
        (base/"Kai Native/ajustes.json").write_text(json.dumps({"tray":False,"notify":False,"episodes":False}))
        direct=bool(os.getenv("KAI_MANIFEST_TEST"))
        args=[exe]
        if direct:
            args.append(server_url+"/manifest.json")
        else:
            (base/"Kai Native/library.json").write_text(json.dumps({"addons":[server_url+"/manifest.json"]}))
        threading.Thread(target=server.serve_forever,daemon=True).start()
        si=sp.STARTUPINFO()
        si.dwFlags |= sp.STARTF_USESHOWWINDOW
        with sp.Popen(args,cwd=temp,env=dict(os.environ,LOCALAPPDATA=temp,USERPROFILE=temp,SLINT_SCALE_FACTOR="1"),startupinfo=si) as proc:
            try:
                h=wait(lambda:next((h for h,p in windows() if p==proc.pid and u.IsWindowVisible(h) and u.GetWindowTextLengthW(h)),0),"No Kai window",25)
                test(h,base)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                server.shutdown()
