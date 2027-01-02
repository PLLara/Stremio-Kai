"""Recorta e reduz as peças geradas (fundo transparente) para native/assets/locadora.
Uso: py -3 pecas.py <pasta das peças> <pasta de saída>"""
import sys, os
from PIL import Image, ImageEnhance
src, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
def abre(n):
    m = Image.open(os.path.join(src, n + '.png')).convert('RGBA')
    b = m.getchannel('A').point(lambda v: 255 if v > 24 else 0).getbbox()
    return m.crop(b)
def salva(m, n):
    m.save(os.path.join(out, n + '.png'), optimize=True); print(n, m.size, os.path.getsize(os.path.join(out, n + '.png'))//1024, 'KB')
# nome: altura final (largura proporcional)
ALTURAS = {'fita':150,'fita-ativa':150,'botao-amarelo':96,'botao-escuro':96,'linha':140,'painel':480,
           'estante':520,'papel':80,'prateleira':52,'visor':110,'tecla':128,'tecla-play':128,'adesivo':560,'estojo':480}
faltam = []
for n, h in ALTURAS.items():
    if not os.path.exists(os.path.join(src, n + '.png')): faltam.append(n); continue
    m = abre(n); salva(m.resize((round(m.width*h/m.height), h), Image.LANCZOS), n)
if os.path.exists(os.path.join(src, 'tubo.png')):
    m = abre('tubo'); w, h = m.size
    m = m.crop((round(w*.055), round(h*.16), round(w*.945), round(h*.86)))
    salva(m.resize((round(m.width*64/m.height), 64), Image.LANCZOS), 'tubo')
else: faltam.append('tubo')
for n, tam in (('capa-reserva', (320, 480)), ('fundo', (1600, 900))):
    p = os.path.join(src, n + '.png')
    if not os.path.exists(p): faltam.append(n); continue
    m = Image.open(p).convert('RGB'); r = max(tam[0]/m.width, tam[1]/m.height)
    m = m.resize((round(m.width*r), round(m.height*r)), Image.LANCZOS)
    x, y = (m.width-tam[0])//2, (m.height-tam[1])//2
    m.crop((x, y, x+tam[0], y+tam[1])).save(os.path.join(out, n + '.jpg'), quality=88); print(n, tam)
print('faltam:', faltam)
