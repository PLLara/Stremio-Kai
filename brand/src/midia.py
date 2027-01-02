"""Leva os sprites da forja para a página. uso: midia.py pasta-da-forja site/media"""
import sys
from pathlib import Path
from PIL import Image
F, M = map(Path, sys.argv[1:3])
def leva(origem, destino, lado, q=84):
    Image.open(F / f"{origem}.png").convert("RGBA").resize((lado, lado), Image.LANCZOS).save(M / f"{destino}.webp", quality=q, method=4)
leva("corpo", "capeta", 1000)
for c in ("feliz", "baixando", "rindo", "surpresa"): leva("f-" + c, "f-" + c, 1000)
for k in "abe":
    for i in range(8): leva(f"{k}{i}", f"{k}{i}", 380)
for n in ("inicio", "downloads", "player", "legendas", "addons", "lista"): leva("g-" + n, "g-" + n, 600)
leva("p-surpresa", "p-surpresa", 320)
