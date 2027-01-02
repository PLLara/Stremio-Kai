//! Controle de videogame. Quem lê o aparelho muda com o sistema.
use crate::{App, foco};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
#[path = "controle_win.rs"]
mod porta;
#[cfg(target_os = "linux")]
#[path = "portatil/controle_linux.rs"]
mod porta;
#[cfg(not(any(windows, target_os = "linux")))]
mod porta {
    pub struct Port;
    impl Port {
        pub fn find() -> Option<Self> {
            None
        }
        pub fn read(&mut self) -> Option<u32> {
            None
        }
    }
}

/// Cada botão vale um bit. As primeiras quatro direções repetem enquanto seguradas.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Pad {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
    Sheet,
    Options,
    Before,
    After,
    Menu,
    View,
    PageUp,
    PageDown,
}
const ALL: [Pad; 14] = [
    Pad::Up,
    Pad::Down,
    Pad::Left,
    Pad::Right,
    Pad::Ok,
    Pad::Back,
    Pad::Sheet,
    Pad::Options,
    Pad::Before,
    Pad::After,
    Pad::Menu,
    Pad::View,
    Pad::PageUp,
    Pad::PageDown,
];
const fn bit(p: Pad) -> u32 {
    1 << p as u32
}
static ON: AtomicBool = AtomicBool::new(true);
pub fn enable(on: bool) {
    ON.store(on, Ordering::Relaxed);
}
/// Direção de um analógico, com folga no centro.
fn stick(x: f32, y: f32) -> u32 {
    if x.abs().max(y.abs()) < 0.55 {
        0
    } else if x.abs() > y.abs() {
        bit(if x > 0. { Pad::Right } else { Pad::Left })
    } else {
        bit(if y > 0. { Pad::Up } else { Pad::Down })
    }
}
/// Transforma botões segurados em toques, com repetição só nas direções.
#[derive(Default)]
struct Repeat {
    old: u32,
    next: Option<Instant>,
}
impl Repeat {
    fn step(&mut self, now: u32, at: Instant) -> u32 {
        const WAYS: u32 = 0b1111;
        let mut fire = now & !self.old;
        if fire & WAYS != 0 {
            self.next = Some(at + Duration::from_millis(380));
        } else if now & WAYS == 0 {
            self.next = None;
        } else if self.next.is_some_and(|t| at >= t) {
            fire |= now & WAYS;
            self.next = Some(at + Duration::from_millis(95));
        }
        self.old = now;
        fire
    }
}
pub fn start(app: slint::Weak<App>) {
    thread::spawn(move || {
        let mut known: Option<porta::Port> = None;
        let mut keys = Repeat::default();
        loop {
            if !ON.load(Ordering::Relaxed) {
                known = None;
                thread::sleep(Duration::from_secs(1));
                continue;
            }
            // Perguntar por uma porta vazia custa caro. Sem controle, só a cada três segundos.
            let Some(port) = &mut known else {
                known = porta::Port::find();
                if known.is_none() {
                    thread::sleep(Duration::from_secs(3));
                }
                continue;
            };
            let Some(state) = port.read() else {
                known = None;
                continue;
            };
            // Com outro programa na frente o controle é dele.
            let fire = if crate::frame::focused() {
                keys.step(state, Instant::now())
            } else {
                keys.old = state;
                0
            };
            for p in ALL {
                if fire & bit(p) != 0 {
                    let _ = app.upgrade_in_event_loop(move |app| foco::pad(&app, p));
                }
            }
            thread::sleep(Duration::from_millis(12));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_directions_repeat_and_buttons_do_not() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut r = Repeat::default();
        let (down, ok) = (bit(Pad::Down), bit(Pad::Ok));
        assert_eq!(r.step(down | ok, at(0)), down | ok);
        assert_eq!(r.step(down | ok, at(200)), 0);
        assert_eq!(r.step(down | ok, at(390)), down);
        assert_eq!(r.step(down | ok, at(400)), 0);
        assert_eq!(r.step(down, at(490)), down);
        assert_eq!(r.step(0, at(500)), 0);
        assert_eq!(r.step(ok, at(510)), ok);
    }
    #[test]
    fn sticks_have_a_dead_zone() {
        assert_eq!(stick(0.3, -0.4), 0);
        assert_eq!(stick(0.9, 0.2), bit(Pad::Right));
        assert_eq!(stick(0.1, 0.8), bit(Pad::Up));
        assert_eq!(stick(-0.2, -0.8), bit(Pad::Down));
    }
}
