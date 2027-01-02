"""Measure actual Slint render callbacks during a local Windows wheel sequence."""
from test_player import u, exe, windows, wait, capture, click, key
import json, os, statistics, subprocess as sp, time, tempfile
from pathlib import Path
from layout_locadora import Layout

def snapshot(h, name):
    if out:=os.environ.get('KAI_ADDON_CAPTURE'):
        capture(h,str(Path(out)/(name+".png")))

with tempfile.TemporaryDirectory(prefix="kai-motion-",ignore_cleanup_errors=True) as tmp:
    profile=Path(tmp)/"Kai Native"
    profile.mkdir()
    (profile/"ajustes.json").write_text(json.dumps({"tray":False,"notify":False,"episodes":False}))
    si=sp.STARTUPINFO()
    si.dwFlags |= sp.STARTF_USESHOWWINDOW
    with sp.Popen([exe],env=dict(os.environ,USERPROFILE=tmp,LOCALAPPDATA=tmp,SLINT_SCALE_FACTOR="1",KAI_PERF=str(profile/"scroll-trace.json")),startupinfo=si) as proc:
        try:
            h=wait(lambda:next((h for h,p in windows() if p==proc.pid and u.IsWindowVisible(h) and u.GetWindowTextLengthW(h)),0),"No app")
            time.sleep(.6)
            u.SetWindowPos(h,0,0,0,1440,900,0x16)
            wait(lambda:(profile/"movie.json").exists(),"No Cinemeta",15)
            time.sleep(3)
            snapshot(h,"cinema")
            click(h,*Layout(1440,900,hero=True).card(0))
            snapshot(h,"details")
            u.PostMessageW(h,0x20a,(-120 & 65535)<<16,610|(500<<16))
            time.sleep(.32)
            key(h,27)
            u.PostMessageW(h,0x200,0,610|(500<<16))
            time.sleep(.3)
            for sign in [-1,1]:
                for i in range(13):
                    u.PostMessageW(h,0x20a,(sign*120 & 65535)<<16,610|(500<<16))
                    time.sleep(.052)
                time.sleep(.45)
                if sign==-1:snapshot(h,"scroll")
            u.SetWindowPos(h,0,0,0,610,560,0x16)
            time.sleep(.7)
            snapshot(h,"small")
            u.PostMessageW(h,0x10,0,0)
            proc.wait(timeout=4)
            trace=[(end,pos) for _,end,pos,*_ in json.loads((profile/"scroll-trace.json").read_text())["frames"]]
            # Include the full interval between visible position changes (including
            # nonmoving frames and stalls). Exclude only the deliberate pause at the turn.
            moving=[(t,q) for (b,p),(t,q) in zip(trace,trace[1:]) if abs(q-p)>.0001]
            assert moving,"No scroll data"
            pivot=min(range(len(moving)),key=lambda i:moving[i][1])
            assert abs(moving[pivot][1]+1248)<4, f"Unexpected wheel travel or modal scroll leak {moving[pivot]}"
            changes=[(t-b)/1000 for run in [moving[:pivot+1],moving[pivot+1:]] for (b,_),(t,_) in zip(run,run[1:])]
            print("renders",len(trace),"scrolling frames",len(changes),"range",min([x[1] for x in trace],default=0))
            assert len(changes)>25 and min(p for _,p in trace)<-380 and abs(trace[-1][1])<3
            print("1440x900 mean fps",round(1000/statistics.mean(changes),1),"median ms",round(statistics.median(changes),2),"p95 ms",round(statistics.quantiles(changes,n=20)[18],2))
            if os.environ.get("KAI_HIGH_REFRESH"):
                assert statistics.mean(changes)<1000/60 and statistics.quantiles(changes,n=20)[18]<33.34
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
