"""Fontes do app (TTF, com o nome de família que o Slint procura) e do site (WOFF2 só com latim). uso: fontes.py pasta-barlow pasta-app pasta-site"""
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
aqui=Path(__file__).parent;barlow,app,site=map(Path,sys.argv[1:4])
U=[*range(0x20,0x17f),0x2013,0x2014,0x2018,0x2019,0x201c,0x201d,0x2022,0x2026,0x2190,0x2192,0x20ac]
def nomes(t,fam,st):
    n=t["name"]
    for i in(1,2,4,6,16,17,21,22,25):n.removeNames(nameID=i)
    for i,v in((1,fam),(2,st),(4,f"{fam} {st}"),(6,f"{fam.replace(' ','')}-{st}")):n.setName(v,i,3,1,0x409)
def corta(t):
    o=subset.Options();o.layout_features=["*"];o.name_IDs=["*"];o.notdef_outline=True;s=subset.Subsetter(o);s.populate(unicodes=U);s.subset(t)
def aperta(t,a,d):
    # a gótica original reserva 1,48 em por linha: os títulos saíam cortados e com entrelinha enorme
    h,o=t["hhea"],t["OS/2"];h.ascent=o.sTypoAscender=o.usWinAscent=a;h.descent=o.sTypoDescender=-d;o.usWinDescent=d;h.lineGap=o.sTypoLineGap=0
    return t
def grava(abre,fam,st,arq,w2):
    t=abre();nomes(t,fam,st);corta(t);t.save(app/f"{arq}.ttf")
    if w2:t.flavor="woff2";t.save(site/f"{arq}.woff2")
grava(lambda:aperta(instantiateVariableFont(TTFont(aqui/"GrenzeGotisch.ttf"),{"wght":800}),860,250),"Grenze Gotisch","Bold","GrenzeGotisch-800",True)
for a,st,p in(("Medium","Medium",500),("Bold","Bold",700),("ExtraBold","ExtraBold",800)):
    grava(lambda:TTFont(barlow/f"Barlow-{a}.ttf"),"Barlow",st,f"Barlow-{p}",p<800)
