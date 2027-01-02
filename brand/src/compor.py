"""Monta ícones, plateia e miniaturas a partir dos sprites da forja. uso: compor.py pasta-da-forja"""
import sys
from pathlib import Path
from PIL import Image
F=Path(sys.argv[1]);P=Path(__file__).resolve().parents[1]/"png";P.mkdir(exist_ok=True)
for v in P.glob("*"):
    if v.name!="adesivo.png":v.unlink()  # o adesivo é a arte original
L=Image.LANCZOS;ab=lambda n:Image.open(F/f"{n}.png").convert("RGBA")
fonte=Image.open(Path(__file__).with_name("icone.png")).convert("RGBA")
def icone(saida,k,lado=512):
    c=fonte.copy();c.thumbnail((int(lado*k),)*2,L);b=Image.new("RGBA",(lado,lado));b.alpha_composite(c,((lado-c.width)//2,(lado-c.height)//2));b.save(P/saida)
icone("icone.png",.98);icone("icone-p.png",1);icone("icone-64.png",1,128)
Image.open(F/"malha.jpg").resize((960,600),L).save(P/"malha.jpg",quality=88)
W,H=1600,330;T=236;m=Image.new("RGBA",(W,H))
for l in range(3):
    for c in range(14):
        i=l*17+c;t=int(T*(1+.10*((i*29)%7)/7));q=ab(f"m{(i*3+l)%8}").resize((t,t),L)
        if l==0:q=Image.blend(Image.new("RGBA",q.size),q,1)
        x=int((c-.5+(l%2)*.5)*T*.60-t/2+((i*37)%19-9));y=int(20+l*T*.42+((i*53)%23-11)-t*.02)
        m.alpha_composite(q,(max(x,0),y),(max(-x,0),0,t,min(t,H-y))) if x<W and x+t>0 and y<H else None
m.save(P/"multidao.png")
for n in("feliz","rindo","baixando","dormindo","surpresa","lista"):ab("p-"+n).resize((320,320),L).save(P/f"p-{n}.png")
for n in(0,1,2,3,4,6):ab(f"rail-{n}").resize((112,112),L).save(P/f"rail-{n}.png")
