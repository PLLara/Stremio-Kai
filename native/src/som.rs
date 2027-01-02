//! Sons da interface. As deixas vêm da ruido, tema plastic, renderizadas por brand/src/sons.mjs.
//! Uma linha própria mistura tudo em uma saída só e a fecha quando a interface fica quieta.
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicI32, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

const HZ: usize = 48000;
/// Bloco de 10 ms. Três na fila bastam para não falhar e ainda soar na hora do clique.
const BLOCK: usize = HZ / 100;
/// Uma deixa repetida apaga a anterior neste tempo, em vez de somar.
const REPLACE: usize = HZ / 25;
const IDLE: Duration = Duration::from_secs(2);
const VOICES: usize = 16;

macro_rules! takes {
    ($($name:literal: $($file:literal)+;)+) => {
        /// Nome da deixa e suas variações.
        const CUES: &[(&str, &[&[u8]])] = &[
            $(($name, &[$(include_bytes!(concat!("../assets/sons/", $file, ".wav"))),+])),+
        ];
    };
}
takes! {
    "tap": "tap-1" "tap-2" "tap-3";
    "tap-leve": "tap-leve-1" "tap-leve-2" "tap-leve-3";
    "tap-forte": "tap-forte-1" "tap-forte-2";
    "tap-solta": "tap-solta-1" "tap-solta-2";
    "type": "type-1" "type-2" "type-3" "type-4";
    "type-espaco": "type-espaco-1" "type-espaco-2";
    "type-apaga": "type-apaga-1" "type-apaga-2";
    "type-enter": "type-enter";
    "select": "select-1" "select-2" "select-3";
    "toggle-liga": "toggle-liga-1" "toggle-liga-2";
    "toggle-desliga": "toggle-desliga-1" "toggle-desliga-2";
    "open": "open-1" "open-2";
    "open-leve": "open-leve-1" "open-leve-2";
    "close": "close-1" "close-2";
    "close-leve": "close-leve-1" "close-leve-2";
    "success-leve": "success-leve";
    "success": "success";
    "success-forte": "success-forte";
    "warning": "warning";
    "warning-leve": "warning-leve";
    "error": "error";
    "notify": "notify";
}

static LINE: OnceLock<Sender<usize>> = OnceLock::new();
/// 0 mudo, 1 baixo, 2 normal.
static LEVEL: AtomicI32 = AtomicI32::new(2);

pub fn start(level: i32) {
    set_level(level);
    let (tx, rx) = channel();
    if LINE.set(tx).is_ok() {
        std::thread::Builder::new()
            .name("sons".into())
            .spawn(move || run(rx))
            .ok();
    }
}
pub fn set_level(level: i32) {
    LEVEL.store(level.clamp(0, 2), Ordering::Relaxed);
}
fn send(cue: usize, name: &str) {
    // Os testes conferem as deixas por este arquivo, sem tocar nada.
    if let Some(path) = std::env::var_os("KAI_SOUND_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
        {
            let _ = writeln!(f, "{name}");
        }
        return;
    }
    if let Some(line) = LINE.get() {
        let _ = line.send(cue);
    }
}
pub fn play(name: &str) {
    if LEVEL.load(Ordering::Relaxed) == 0 {
        return;
    }
    if let Some(i) = CUES.iter().position(|c| c.0 == name) {
        send(i, name);
    }
}
struct Voice {
    pcm: &'static [u8],
    family: &'static str,
    at: usize,
    /// Quadros que faltam e duração total do apagamento.
    fade: Option<(usize, usize)>,
}
impl Voice {
    fn new(cue: usize, take: usize) -> Self {
        let (name, takes) = CUES[cue];
        Self {
            // Cabeçalho WAV fixo de 44 bytes, gravado por sons.mjs.
            pcm: &takes[take % takes.len()][44..],
            family: name.split('-').next().unwrap_or(name),
            at: 0,
            fade: None,
        }
    }
    fn quit(&mut self, frames: usize) {
        self.fade.get_or_insert((frames, frames));
    }
    /// Próxima amostra, ou nada quando a voz termina.
    fn next(&mut self) -> Option<f32> {
        if self.at >= self.pcm.len() / 2 {
            return None;
        }
        let i = self.at * 2;
        let mut v = i16::from_le_bytes([self.pcm[i], self.pcm[i + 1]]) as f32;
        self.at += 1;
        if let Some((left, total)) = &mut self.fade {
            if *left == 0 {
                return None;
            }
            *left -= 1;
            v *= (*left as f32 / *total as f32).powi(2);
        }
        Some(v)
    }
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
    last: Vec<(usize, Instant)>,
    turn: usize,
    gain: f32,
}
impl Mixer {
    fn take(&mut self, cue: usize, now: Instant) {
        let voice = Voice::new(cue, self.turn);
        let gap = Duration::from_millis(if voice.family == "type" { 35 } else { 20 });
        self.last.retain(|(_, t)| now.duration_since(*t) < gap);
        if self.last.iter().any(|(c, _)| *c == cue) {
            return;
        }
        self.last.push((cue, now));
        self.turn += 1;
        for v in self.voices.iter_mut().filter(|v| v.family == voice.family) {
            v.quit(REPLACE);
        }
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        self.voices.push(voice);
    }
    fn mix(&mut self, out: &mut [i16], level: i32) {
        let target = [0., 0.4, 1.][level.clamp(0, 2) as usize];
        for frame in out {
            self.gain += (target - self.gain) * 0.004;
            let mut sum = 0.;
            self.voices.retain_mut(|v| match v.next() {
                Some(s) => {
                    sum += s;
                    true
                }
                None => false,
            });
            *frame = (sum * self.gain).clamp(-32767., 32767.) as i16;
        }
    }
}

fn run(orders: Receiver<usize>) {
    #[cfg(win)]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
        };
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
    let mut mixer = Mixer::default();
    let mut device: Option<Device> = None;
    loop {
        if mixer.voices.is_empty() {
            // Parado: dorme até a próxima deixa e devolve a saída de áudio depois de um tempo.
            let cue = if device.is_some() {
                orders.recv_timeout(IDLE)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match cue {
                Ok(c) => mixer.take(c, Instant::now()),
                Err(RecvTimeoutError::Timeout) => device = None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        while let Ok(o) = orders.try_recv() {
            mixer.take(o, Instant::now());
        }
        if mixer.voices.is_empty() {
            continue;
        }
        if device.is_none() {
            device = Device::open();
            mixer.gain = [0., 0.4, 1.][LEVEL.load(Ordering::Relaxed) as usize];
        }
        // Sem placa de som, ou se ela sumiu, a deixa se perde e a próxima tenta de novo.
        if !device
            .as_mut()
            .is_some_and(|d| d.feed(|out| mixer.mix(out, LEVEL.load(Ordering::Relaxed))))
        {
            device = None;
            mixer.voices.clear();
        }
    }
}

#[cfg(win)]
#[path = "som_win.rs"]
mod saida;
#[cfg(target_os = "android")]
#[path = "portatil/som_android.rs"]
mod saida;
#[cfg(target_os = "linux")]
#[path = "portatil/som_linux.rs"]
mod saida;
/// Sem saída própria nesta plataforma, as deixas são descartadas.
#[cfg(not(any(win, target_os = "android", target_os = "linux")))]
mod saida {
    pub struct Device;
    impl Device {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn feed(&mut self, _: impl FnMut(&mut [i16])) -> bool {
            false
        }
    }
}
use saida::Device;

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(name: &str) -> usize {
        CUES.iter().position(|c| c.0 == name).unwrap()
    }
    fn peak(m: &mut Mixer, blocks: usize) -> i32 {
        let mut out = [0i16; BLOCK];
        (0..blocks)
            .map(|_| {
                m.mix(&mut out, 2);
                out.iter().map(|s| (*s as i32).abs()).max().unwrap()
            })
            .max()
            .unwrap()
    }
    #[test]
    fn files_are_plain_48k_mono() {
        for (name, takes) in CUES {
            for wav in *takes {
                assert_eq!(&wav[..4], b"RIFF", "{name}");
                assert_eq!(&wav[20..24], [1, 0, 1, 0], "{name}");
                assert_eq!(&wav[24..28], 48000u32.to_le_bytes(), "{name}");
                assert_eq!(
                    wav.len() - 44,
                    u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize
                );
            }
        }
    }
    #[test]
    fn replaces_limits_and_ends() {
        let (mut m, t) = (
            Mixer {
                gain: 1.,
                ..Default::default()
            },
            Instant::now(),
        );
        m.take(cue("tap"), t);
        m.take(cue("tap"), t);
        assert_eq!(m.voices.len(), 1, "rajada vira um toque só");
        m.take(cue("tap-leve"), t + Duration::from_millis(30));
        assert!(m.voices[0].fade.is_some() && m.voices[1].fade.is_none());
        assert!(peak(&mut m, 20) > 300);
        assert!(m.voices.is_empty());
        assert_eq!(peak(&mut m, 1), 0);
    }
    #[test]
    #[ignore = "usa a placa de som"]
    fn device_accepts_audio() {
        let mut d = Device::open().expect("sem saída de áudio");
        let t = Instant::now();
        for _ in 0..30 {
            assert!(d.feed(|b| b.fill(0)));
        }
        let ms = t.elapsed().as_millis();
        assert!((200..900).contains(&ms), "{ms} ms para 300 ms de som");
    }
}
