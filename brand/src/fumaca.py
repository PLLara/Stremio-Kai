"""Fundo infernal: ruído com o domínio torcido, preto em cima e brasa embaixo. uso: fumaca.py saida.jpg largura altura semente"""
import sys,numpy as np
from PIL import Image,ImageFilter
out,w,h,sem=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]);rng=np.random.default_rng(sem)
def ruido(cel):
    g=rng.random((cel+3,int(cel*w/h)+3)).astype("f4");im=Image.fromarray(g);k=h/cel
    im=im.resize((int(g.shape[1]*k),int(g.shape[0]*k)),Image.BICUBIC);return np.asarray(im)[int(k):int(k)+h,int(k):int(k)+w]
def fbm(c,o=5):return sum(ruido(c*2**i)*.5**i for i in range(o))/sum(.5**i for i in range(o))
def amostra(a,dx,dy):
    Y,X=np.mgrid[0:h,0:w];return a[np.clip(Y+dy,0,h-1).astype(int),np.clip(X+dx,0,w-1).astype(int)]
a=fbm(3);b=fbm(3);c=fbm(4,6);f=amostra(c,(a-.5)*w*.42,(b-.5)*h*.75)
Y,X=np.mgrid[0:h,0:w]/np.array([h,w]).reshape(2,1,1)
cr=1-np.abs(2*f-1);v=np.clip((f-.36)*2.0,0,1)*.55+np.clip(cr-.72,0,1)*2.0*.62
v*=np.clip((Y-.12)/.88,0,1)**1.55*1.45+.05
P=[(0,(9,6,7)),(.16,(26,9,10)),(.36,(82,14,12)),(.60,(176,38,10)),(.82,(255,100,26)),(1.05,(255,196,96))]
rgb=np.stack([np.interp(v,[p[0] for p in P],[p[1][i] for p in P]) for i in range(3)],-1)
rgb+=rng.normal(0,1.6,rgb.shape)
Image.fromarray(np.clip(rgb,0,255).astype("u1")).filter(ImageFilter.GaussianBlur(h/420)).save(out,quality=88)
