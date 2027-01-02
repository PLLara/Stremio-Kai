"""Mesmas contas de src/ui.rs, para os testes clicarem pelo nome da peça."""
import atexit
import math
import os
from pathlib import Path
import tempfile

# Durante os testes o app anota as deixas de som neste arquivo e fica em silêncio.
if "KAI_SOUND_LOG" not in os.environ:
    log = Path(tempfile.gettempdir())/f"kai-sons-{os.getpid()}.txt"
    log.unlink(missing_ok=True)
    os.environ["KAI_SOUND_LOG"] = str(log)
    atexit.register(log.unlink, missing_ok=True)

class Layout:
    def __init__(self, w, h, hero=False, recent=0):
        self.w, self.h = w, h
        self.s = s = min(1.25, max(.62, min(w/1672, h/941)))
        self.top = max(54, 72*s)
        self.cell = max(46, 56*s)
        self.rail = 186 if w < 900 else 376*s
        self.q = self.rail/376
        self.row = max(41, min(70*self.q, (h-self.top-40)/6-8))
        self.pad = max(20, 60*s)
        self.gap = max(14, 20*s)
        usable = w-self.rail-2*self.pad
        self.columns = max(3, min(10, math.floor((usable+self.gap)/max(128, 196*s))))
        self.cw = (usable+self.gap)/self.columns-self.gap
        self.ch = self.cw*1.27+46
        self.pitch = self.ch+34
        self.hw = min(640, max(300, (h-self.top)*.42))
        self.head = self.hw+26 if hero else 96+44*s
        self.tiles = self.head+(self.pitch+22 if recent and hero else 0)

    def tape(self, i):
        """0 Início, 1 Filmes, 2 Séries, 3 Minha lista, 8 Animes, 9 Ajustes."""
        i = {3: 4, 8: 3, 9: 5}.get(i, i)
        return self.rail/2, self.top+50*self.q+(i+.5)*self.row

    def card(self, i):
        x = self.rail+self.pad+(i % self.columns)*(self.cw+self.gap)+self.cw/2
        y = self.top+self.tiles+(i//self.columns)*self.pitch+(self.ch-46)*.7
        return x, y

    def slip(self, i, saved=False):
        """Vídeo baixado em Minha lista, sem transferência ativa. Com títulos salvos o seletor ocupa uma linha."""
        usable = self.w-self.rail-2*self.pad
        across = 2 if usable >= 1100 else 1
        x = self.rail+self.pad+(i % across)*((usable-self.gap)/2+self.gap)+200
        return x, self.top+self.head+(54 if saved and usable < 900 else 0)+40+138*(i//across)+30

    def recent(self, i=0):
        return self.rail+self.pad+i*(self.cw+self.gap)+self.cw/2, self.top+self.hw+26+(self.ch-46)*.7

    def caption(self, kind):
        """0 minimizar, 1 maximizar, 2 fechar."""
        return self.w-6-3*self.cell+(kind+.5)*self.cell, (self.top-3)/2

    def addons(self):
        edge = self.w-6-3*self.cell
        return (edge-29 if self.w < 820 else edge-34*self.s-40), (self.top-3)/2

    # Telas internas
    @property
    def left(self): return self.rail+max(20, 44*self.s)
    @property
    def width(self): return self.w-self.rail-2*max(20, 44*self.s)
    @property
    def body(self): return self.top+max(18, 30*self.s)+max(46, 64*self.s)+4

    def release(self, i, episode=False):
        tall = 100 if episode else 82 if self.width > 610 else 96
        return self.left+self.width*.5, self.body+(96 if episode else 190)+tall*(i+.45)

    def option(self, i, field=False):
        return self.left+120, self.body+(116 if field else 54)+61*i+26

    # Barra de filtros das fontes, em janela de 1050 de largura.
    def tab(self, i):
        """0 Tudo, 1 Torrent, 2 Vídeo direto."""
        return self.left+(45, 140, 250)[i], self.body+112

    def menu(self):
        """Primeiro menu de grupo, Qualidade."""
        return self.left+386, self.body+112

    def every(self):
        """Botão que abre todos os filtros."""
        return self.left+self.width-24, self.body+112

    def first_filter(self):
        """Primeira opção do painel completo."""
        return self.left+44, self.body+284

    def voice(self):
        """Volume dos sons, no visor do videocassete, com a janela em 1050x680."""
        return 182, 595
