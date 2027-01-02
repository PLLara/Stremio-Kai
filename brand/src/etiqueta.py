"""Gera Etiqueta-800.ttf: Barlow ExtraBold estreitada para lombadas, chapas e botões."""
import sys
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen
src, out, k = sys.argv[1], sys.argv[2], float(sys.argv[3])
f = TTFont(src); gs = f.getGlyphSet(); new = {}
for n in f.getGlyphOrder():
    p = TTGlyphPen(None)
    from fontTools.pens.recordingPen import DecomposingRecordingPen
    r = DecomposingRecordingPen(gs); gs[n].draw(r); r.replay(TransformPen(p, (k, 0, 0, 1, 0, 0)))
    new[n] = p.glyph()
for n, g in new.items():
    f['glyf'][n] = g
for n, (w, l) in list(f['hmtx'].metrics.items()):
    f['hmtx'].metrics[n] = (round(w*k), round(l*k))
for t in ('GPOS', 'GSUB', 'GDEF', 'kern', 'fpgm', 'prep', 'cvt ', 'gasp', 'hdmx', 'VDMX', 'LTSH', 'DSIG'):
    if t in f: del f[t]
for r in f['name'].names:
    if r.nameID in (1, 16): r.string = 'Etiqueta'
    elif r.nameID in (2, 17): r.string = 'Bold'
    elif r.nameID == 4: r.string = 'Etiqueta Bold'
    elif r.nameID == 6: r.string = 'Etiqueta-Bold'
    elif r.nameID == 3: r.string = 'Etiqueta-Bold;derivada de Barlow'
f['OS/2'].usWeightClass = 700
f.save(out)
