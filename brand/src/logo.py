"""Logo DESGRAÇAFLIX: New Rocker (OFL) deformada, com chifres, espinhos e raízes. Gera a versão cheia e a curta."""
import math,sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.recordingPen import DecomposingRecordingPen
from shapely.geometry import Polygon,Point,LineString
from shapely.ops import unary_union
from shapely.affinity import scale as esc,translate
here=Path(__file__).parent
f=TTFont(here/"NewRocker.ttf");gs=f.getGlyphSet();cm=f.getBestCmap();EM=f["head"].unitsPerEm
def contornos(ch):
    p=DecomposingRecordingPen(gs);gs[cm[ord(ch)]].draw(p);out=[];cur=[];at=(0,0);N=9
    for op,a in p.value:
        if op=="moveTo":cur=[a[0]];at=a[0]
        elif op=="lineTo":cur.append(a[0]);at=a[0]
        elif op=="qCurveTo":
            pts=list(a)
            for i in range(len(pts)-1):
                c=pts[i];e=pts[i+1] if i==len(pts)-2 else ((pts[i][0]+pts[i+1][0])/2,(pts[i][1]+pts[i+1][1])/2)
                for k in range(1,N+1):
                    t=k/N;cur.append(((1-t)**2*at[0]+2*t*(1-t)*c[0]+t*t*e[0],(1-t)**2*at[1]+2*t*(1-t)*c[1]+t*t*e[1]))
                at=e
        elif op=="curveTo":
            b,c,e=a
            for k in range(1,N+1):
                t=k/N;cur.append(tuple((1-t)**3*at[j]+3*t*(1-t)**2*b[j]+3*t*t*(1-t)*c[j]+t**3*e[j] for j in(0,1)))
            at=e
        elif op in("closePath","endPath"):
            if len(cur)>2:out.append(cur)
    return out
def letra(ch):
    g=None
    for c in sorted((Polygon(c).buffer(0) for c in contornos(ch)),key=lambda q:-q.area):
        g=c if g is None else (g.difference(c) if g.contains(c.representative_point()) else g.union(c))
    return g
def lamina(p0,p1,p2,p3,w,n=34,pot=1.0,abre=.55):
    """curva cúbica que termina em ponta. `abre` alarga a raiz, como um espinho de verdade"""
    L=[];R=[]
    for k in range(n+1):
        t=k/n;u=1-t
        x=u**3*p0[0]+3*t*u*u*p1[0]+3*t*t*u*p2[0]+t**3*p3[0];y=u**3*p0[1]+3*t*u*u*p1[1]+3*t*t*u*p2[1]+t**3*p3[1]
        dx=3*u*u*(p1[0]-p0[0])+6*u*t*(p2[0]-p1[0])+3*t*t*(p3[0]-p2[0]);dy=3*u*u*(p1[1]-p0[1])+6*u*t*(p2[1]-p1[1])+3*t*t*(p3[1]-p2[1])
        m=math.hypot(dx,dy) or 1;r=w/2*(u**pot*(1+abre*max(0,1-t/.28)**2));L.append((x-dy/m*r,y+dx/m*r));R.append((x+dy/m*r,y-dx/m*r))
    return Polygon(L+R[::-1]).buffer(0)
def traco(P,W,n=26):
    """traço contínuo por vários arcos cúbicos (P = ponto inicial + trios) com largura variável W por nó"""
    e=[];d=[];arcos=(len(P)-1)//3
    for a in range(arcos):
        p0,p1,p2,p3=P[a*3:a*3+4]
        for k in range(n+1):
            t=k/n;u=1-t;s=t*t*(3-2*t);r=(W[a]*(1-s)+W[a+1]*s)/2
            x,y=(u**3*p0[i]+3*t*u*u*p1[i]+3*t*t*u*p2[i]+t**3*p3[i] for i in(0,1))
            dx,dy=(3*u*u*(p1[i]-p0[i])+6*u*t*(p2[i]-p1[i])+3*t*t*(p3[i]-p2[i]) for i in(0,1));q=math.hypot(dx,dy) or 1
            e.append((x-dy/q*r,y+dx/q*r));d.append((x+dy/q*r,y-dx/q*r))
    return unary_union([Polygon([e[k],e[k+1],d[k+1],d[k]]).buffer(1) for k in range(len(e)-1)]).buffer(3).buffer(-3)
def cedilha(m,b,k=1):
    p=lambda x,y:(m+x*k,b+y*k)
    g=traco([p(20,70),p(14,10),p(-16,-60),p(-40,-118),p(80,-92),p(236,-130),p(214,-264),p(190,-410),p(-60,-470),p(-310,-330)],[100,84,126,3])
    # o canto do gancho vira farpa, e as costas ganham um esporão
    return unary_union([g,lamina(p(24,-104),p(-30,-110),p(-80,-128),p(-138,-182),84*k,abre=.3),lamina(p(176,-190),p(240,-190),p(284,-160),p(318,-76),64*k,abre=.6)])
def espelha(g,cx):return esc(g,-1,1,origin=(cx,0))
def dentro(g,topo):
    """ponto extremo da letra, recuado para o meio da haste"""
    a,b,c,d=g.bounds;y=d-34 if topo else b+34
    corte=g.intersection(LineString([(a-9,y),(c+9,y)]));partes=[q for q in getattr(corte,"geoms",[corte]) if q.length>8]
    q=max(partes,key=lambda q:q.length);x0,_,x1,_=q.bounds
    return q,x0,x1,y
def montar(cheio):
    T="DESGRACAFLIX";n=len(T);pecas=[]
    for i,ch in enumerate(T):
        u=(i-(n-1)/2)/((n-1)/2)
        if ch=="L": # o L da fonte se enrola no I e lê como U: haste do I com um pé em lâmina
            g=letra("I");a,b,c,d=g.bounds;m=(a+c)/2;g=g.union(lamina((m-20,b+58),(m+150,b+20),(m+250,b+70),(m+345,b+215),118,pot=.7,abre=.2))
        else:g=letra(ch)
        g=esc(g,(.90 if i<6 else 1.0 if i==6 else 1.17)+.12*abs(u)**3,1.0+(.52 if cheio else .24)*abs(u)**2.4,origin=(0,350))
        if pecas:
            folga=20 if cheio else 34;ant=pecas[-1];g=translate(g,ant.bounds[2]-g.bounds[0]+60,0)
            for _ in range(60):
                d=g.distance(ant)-folga
                if abs(d)<1:break
                g=translate(g,-d*.8,0)
        pecas.append(g)
    cx=(pecas[0].bounds[0]+pecas[-1].bounds[2])/2;E=pecas[0].bounds;ex=[];k=1 if cheio else .34
    def par(*l):
        for e in l:ex.extend([e,espelha(e,cx)])
    if cheio:
        e0,e1,e3=E[0],E[1],E[3]
        par(lamina((e0+190,e3-60),(e0-120,e3-20),(e0-560,e3-120),(e0-470,e3+640),150,pot=.8,abre=.9),   # chifre
            lamina((e0-240,e3-12),(e0-380,e3-90),(e0-560,e3-120),(e0-820,e3+40),72),
            lamina((e0-420,e3+170),(e0-520,e3+160),(e0-600,e3+200),(e0-690,e3+330),52),
            lamina((e0+60,e3-20),(e0+30,e3+120),(e0+70,e3+240),(e0-20,e3+430),74,abre=.15),
            lamina((e0+150,e1+70),(e0-140,e1+10),(e0-360,e1+90),(e0-520,e1-400),140,pot=.85,abre=.9),   # garra
            lamina((e0-240,e1+20),(e0-380,e1+80),(e0-520,e1+110),(e0-760,e1-40),62),
            # raiz: desce da garra, ondula por baixo das letras e aponta para o centro
            lamina((e0-60,e1+20),(e0+420,e1-420),(cx-1500,e1+40),(cx-330,e1-330),118,n=60,pot=.7,abre=.5),
            lamina((e0+560,e1-128),(e0+600,e1-230),(e0+540,e1-330),(e0+470,e1-470),66),
            lamina((e0+1060,e1-118),(e0+1150,e1-200),(e0+1140,e1-330),(e0+1060,e1-430),58),
            lamina((e0+1530,e1-118),(e0+1610,e1-190),(e0+1620,e1-300),(e0+1570,e1-390),46),
            lamina((e0+800,e1-116),(e0+850,e1-40),(e0+850,e1+10),(e0+820,e1+70),40))
    else:
        e0,e1,e3=E[0],E[1],E[3]
        par(lamina((e0+110,e3-40),(e0-60,e3-20),(e0-190,e3-20),(e0-170,e3+190),104,abre=.8),lamina((e0+110,e1+44),(e0-40,e1+20),(e0-130,e1+20),(e0-190,e1-110),84,abre=.8))
    peso=[0,.45,.30,.62,.36,.95,1.3,.95,.36,.62,.40,0]
    for i,g in enumerate(pecas):
        if i in(0,n-1):continue
        lado=0 if i==6 else -1 if i<6 else 1;h=(170+260*peso[i])*k
        if i!=6:
            q,x0,x1,y=dentro(g,True);w=min(x1-x0,120);x=(x1-w*.4 if lado>0 else x0+w*.4) if x1-x0>170 else (x0+x1)/2
            ex.append(lamina((x,y-20),(x,y+h*.35),(x+lado*20,y+h*.6),(x+lado*62*(k if k<1 else 1),y+h+34),w*.62))
        if i not in(5,6,7):
            q,x0,x1,y=dentro(g,False);w=min(x1-x0,110);x=(x0+w*.45 if lado<0 else x1-w*.45) if x1-x0>170 else (x0+x1)/2
            ex.append(lamina((x,y+20),(x,y-h*.3),(x-lado*8,y-h*.5),(x-lado*30,y-h*.8-30),w*.56))
    # Ç: um gancho grosso que desce do meio, abre para a direita e volta em foice para a esquerda.
    # Nada centralizado em cima da letra: ali qualquer enfeite vira acento.
    a,b,c,d=pecas[6].bounds;m=(a+c)/2+6
    ex.append(cedilha(m,b,1.0 if cheio else .86))
    if cheio:ex.append(lamina((a+90,d-30),(a+90,d+110),(a+70,d+190),(a+40,d+330),74))
    return unary_union(pecas+ex).buffer(13).buffer(-13).simplify(1.4)
def svg(g,nome,m=14,cor="#efe4d0"):
    a,b,c,d=g.bounds;P=[]
    for q in(g.geoms if g.geom_type!="Polygon" else [g]):
        if q.area<260:continue
        for r in[q.exterior,*q.interiors]:P.append("M"+"L".join(f"{x-a+m:.0f} {d-y+m:.0f}" for x,y in r.coords[:-1])+"Z")
    w,h=c-a+2*m,d-b+2*m
    (here.parent/nome).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" width="{w/8:.0f}" height="{h/8:.0f}"><path fill="{cor}" fill-rule="evenodd" d="{"".join(P)}"/></svg>')
    print(nome,round(w),round(h),round(w/h,2),(here.parent/nome).stat().st_size)
svg(montar(True),"logo.svg");svg(montar(False),"logo-curto.svg")
