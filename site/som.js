// Som da página. Os toques são os mesmos arquivos do app; fogo, trovão, fita e coro nascem aqui, sem arquivo.
const Som = (() => {
  const AMOSTRAS = ['tap-1', 'tap-2', 'tap-leve-1', 'tap-leve-2', 'select-1', 'select-2', 'select-3', 'open-1', 'open-2', 'close-1', 'error', 'notify', 'success-forte', 'success', 'toggle-liga-1', 'toggle-desliga-1', 'type-1', 'tap-forte-1'];
  const AMBIENTES = ['fogo', 'grave', 'motor', 'chiado'];
  let c, saida, eco, ruido, ligado = false; const amostra = {}, leito = {}, alvo = {}, ultimo = {};

  function criar() {
    c = new AudioContext();
    const teto = c.createDynamicsCompressor(); teto.threshold.value = -14; teto.ratio.value = 6; teto.connect(c.destination);
    saida = c.createGain(); saida.gain.value = 0; saida.connect(teto);
    // Dois segundos de ruído servem para tudo; a sala é ruído que morre aos poucos.
    const n = c.sampleRate * 2; ruido = c.createBuffer(1, n, c.sampleRate);
    const d = ruido.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1;
    const sala = c.createBuffer(2, c.sampleRate * 2.2, c.sampleRate);
    for (let k = 0; k < 2; k++) { const s = sala.getChannelData(k); for (let i = 0; i < s.length; i++) s[i] = (Math.random() * 2 - 1) * (1 - i / s.length) ** 3.2; }
    eco = c.createConvolver(); eco.buffer = sala; const volta = c.createGain(); volta.gain.value = 0.5; eco.connect(volta).connect(saida);
    for (const a of AMBIENTES) { leito[a] = c.createGain(); leito[a].gain.value = 0; leito[a].connect(saida); alvo[a] = 0; }

    liga(filtro('lowpass', 380, 0.6, leito.fogo), 1.1);                       // corpo do fogo
    liga(filtro('bandpass', 3200, 0.5, leito.chiado), 0.5);                   // televisão fora do ar
    liga(filtro('lowpass', 240, 0.7, leito.motor), 0.5);                      // fita rodando
    for (const f of [41.2, 41.7, 61.8]) onda('sawtooth', f, filtro('lowpass', 130, 2, leito.grave), 0.35);
    onda('triangle', 99, leito.motor, 0.12);
    estalar();
    for (const n of AMOSTRAS) fetch(`sons/${n}.wav`).then(r => r.arrayBuffer()).then(b => c.decodeAudioData(b)).then(b => { amostra[n] = b; }).catch(() => {});
  }
  const filtro = (type, f, q, para) => { const x = c.createBiquadFilter(); x.type = type; x.frequency.value = f; x.Q.value = q; x.connect(para); return x; };
  function liga(para, vol) { const s = c.createBufferSource(), g = c.createGain(); s.buffer = ruido; s.loop = true; g.gain.value = vol; s.connect(g).connect(para); s.start(); }
  function onda(type, f, para, vol) { const o = c.createOscillator(), g = c.createGain(); o.type = type; o.frequency.value = f; g.gain.value = vol; o.connect(g).connect(para); o.start(); return o; }
  /** Um toque curto de ruído ou de onda, com ataque e queda. */
  function golpe({ tipo = 'ruido', de = 400, ate = de, dur = 0.2, vol = 0.3, ataque = 0.004, q = 1, corte = 'bandpass', em = 0, sala = 0.25 }) {
    const t = c.currentTime + em, g = c.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + ataque); g.gain.exponentialRampToValueAtTime(0.0001, t + ataque + dur);
    let s;
    if (tipo === 'ruido') { s = c.createBufferSource(); s.buffer = ruido; s.loop = true; const f = c.createBiquadFilter(); f.type = corte; f.Q.value = q; f.frequency.setValueAtTime(de, t); f.frequency.exponentialRampToValueAtTime(ate, t + ataque + dur); s.connect(f).connect(g); s.start(t, Math.random()); }
    else { s = c.createOscillator(); s.type = tipo; s.frequency.setValueAtTime(de, t); s.frequency.exponentialRampToValueAtTime(ate, t + ataque + dur); s.connect(g); s.start(t); }
    s.stop(t + ataque + dur + 0.05); g.connect(saida); if (sala) { const e = c.createGain(); e.gain.value = sala; g.connect(e).connect(eco); }
  }
  function estalar() {
    if (ligado && alvo.fogo > 0.05 && c.state === 'running') golpe({ de: 1800 + Math.random() * 4200, dur: 0.012 + Math.random() * 0.03, vol: alvo.fogo * (0.05 + Math.random() * 0.2), q: 2.5, sala: 0.1 });
    setTimeout(estalar, 40 + Math.random() * 240);
  }
  const pronto = () => ligado && c.state === 'running' && !document.hidden;
  const raro = (nome, ms) => { const t = performance.now(); if (t - (ultimo[nome] || -1e9) < ms) return false; ultimo[nome] = t; return true; };

  const EFEITOS = {
    estouro: (k = 0) => { golpe({ tipo: 'sine', de: 340 + k * 520, ate: 90, dur: 0.07, vol: 0.2, sala: 0.15 }); golpe({ de: 2600, dur: 0.018, vol: 0.16, q: 0.8, sala: 0 }); },
    coracao: () => { for (const [em, v] of [[0, 0.8], [0.24, 0.55], [1, 0.8], [1.24, 0.55]]) golpe({ tipo: 'sine', de: 62, ate: 34, dur: 0.2, vol: v, em }); },
    apaga: () => { golpe({ tipo: 'sawtooth', de: 260, ate: 22, dur: 1, vol: 0.2 }); golpe({ de: 5200, ate: 300, dur: 0.16, vol: 0.3 }); EFEITOS.trovao(0.25); },
    tv: () => { golpe({ tipo: 'sine', de: 9000, ate: 180, dur: 0.28, vol: 0.09 }); golpe({ de: 3400, ate: 500, dur: 0.2, vol: 0.28 }); golpe({ tipo: 'sine', de: 90, ate: 40, dur: 0.22, vol: 0.5 }); },
    trovao: (em = 0) => { golpe({ corte: 'lowpass', de: 900, ate: 50, dur: 2.8, vol: 0.9, ataque: 0.02, em, sala: 0.5 }); golpe({ corte: 'lowpass', de: 320, ate: 40, dur: 1.9, vol: 0.6, ataque: 0.1, em: em + 0.5, sala: 0.5 }); },
    chama: () => { golpe({ de: 220, ate: 1500, dur: 0.9, vol: 0.5, ataque: 0.25, q: 0.7, sala: 0.5 }); golpe({ tipo: 'sine', de: 48, ate: 92, dur: 0.8, vol: 0.4, ataque: 0.2 }); },
    fita: () => { golpe({ de: 1100, ate: 500, dur: 0.05, vol: 0.5, q: 1.4 }); golpe({ tipo: 'sine', de: 130, ate: 55, dur: 0.1, vol: 0.5 }); golpe({ de: 700, ate: 350, dur: 0.07, vol: 0.5, q: 1.6, em: 0.17 }); golpe({ tipo: 'sine', de: 92, ate: 48, dur: 0.12, vol: 0.5, em: 0.17 }); golpe({ tipo: 'sawtooth', de: 58, ate: 104, dur: 0.5, vol: 0.05, ataque: 0.12, em: 0.26 }); },
    letreiro: () => { for (const em of [0, 0.09, 0.3, 0.36, 0.7]) golpe({ tipo: 'square', de: 120, ate: 118, dur: 0.05 + em * 0.5, vol: 0.06, em }); golpe({ de: 6000, dur: 0.05, vol: 0.14, em: 0.7 }); },
    coro: (base = 98) => { const t = c.currentTime, g = c.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(0.5, t + 1.1); g.gain.exponentialRampToValueAtTime(0.0001, t + 4);
      const boca = [filtro('bandpass', 560, 5, g), filtro('bandpass', 980, 7, g)]; for (const r of [1, 1.189, 1.498, 2, 2.378]) for (const k of [-5, 4]) { const o = c.createOscillator(), v = c.createGain(); o.type = 'sawtooth'; o.frequency.value = base * r; o.detune.value = k + Math.random() * 4; v.gain.value = 0.16; o.connect(v); boca.forEach(b => v.connect(b)); o.start(t); o.stop(t + 4.1); }
      g.connect(saida); g.connect(eco); },
    rosna: () => { const t = c.currentTime, o = c.createOscillator(), m = c.createOscillator(), mg = c.createGain(), g = c.createGain(); o.type = 'sawtooth'; o.frequency.setValueAtTime(92, t); o.frequency.exponentialRampToValueAtTime(52, t + 0.55); m.type = 'square'; m.frequency.value = 27; mg.gain.value = 0.16; g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(0.34, t + 0.05); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.62); m.connect(mg).connect(g.gain); o.connect(filtro('bandpass', 420, 1.6, g)); g.connect(saida); g.connect(eco); for (const x of [o, m]) { x.start(t); x.stop(t + 0.7); } },
    risco: () => { for (let i = 0; i < 4; i++) golpe({ de: 3600 + Math.random() * 2200, dur: 0.05 + Math.random() * 0.06, vol: 0.06, q: 1.6, em: i * 0.085 }); },
    rebobina: () => { golpe({ tipo: 'sawtooth', de: 180, ate: 1900, dur: 1.5, vol: 0.07, ataque: 0.2 }); golpe({ de: 900, ate: 6400, dur: 1.5, vol: 0.2, ataque: 0.2, q: 2 }); EFEITOS.fita(); },
    selo: () => { golpe({ tipo: 'sine', de: 150, ate: 32, dur: 0.5, vol: 1, sala: 0.6 }); EFEITOS.trovao(0.05); EFEITOS.coro(73.4); },
  };

  return {
    get ligado() { return ligado; },
    async alternar(sim = !ligado) {
      if (sim === ligado) return ligado;
      try { if (!c) criar(); await c.resume(); } catch { return false; }
      ligado = sim; saida.gain.setTargetAtTime(sim ? 0.85 : 0, c.currentTime, sim ? 0.2 : 0.08); return ligado;
    },
    ambiente(a) { if (!c) return; for (const k of AMBIENTES) { const v = a[k] || 0; if (Math.abs(v - alvo[k]) > 0.01) { alvo[k] = v; leito[k].gain.setTargetAtTime(v, c.currentTime, 0.25); } } },
    tocar(nome, vol = 0.6, ritmo = 1) { if (!pronto() || !amostra[nome]) return; const s = c.createBufferSource(), g = c.createGain(); s.buffer = amostra[nome]; s.playbackRate.value = ritmo; g.gain.value = vol; s.connect(g).connect(saida); s.start(); },
    efeito(nome, x, ms = 120) { if (pronto() && raro(nome, ms)) EFEITOS[nome](x); },
    /** Tom que sobe enquanto o botão é segurado. Devolve como parar. */
    tensao() {
      if (!pronto()) return () => {};
      const t = c.currentTime, g = c.createGain(), o = [55, 55.6, 82.5].map(f => { const x = c.createOscillator(); x.type = 'sawtooth'; x.frequency.setValueAtTime(f, t); x.frequency.exponentialRampToValueAtTime(f * 3, t + 2); x.connect(filtro('lowpass', 900, 3, g)); x.start(t); return x; });
      g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(0.16, t + 1.8); g.connect(saida); g.connect(eco);
      return () => { const f = c.currentTime; g.gain.cancelScheduledValues(f); g.gain.setTargetAtTime(0, f, 0.06); o.forEach(x => x.stop(f + 0.5)); };
    },
  };
})();
document.addEventListener('visibilitychange', () => Som.ligado && Som.ambiente(document.hidden ? {} : window.clima?.() || {}));
