//! Controles pelo `/dev/input/js*`, que os ambientes liberam para quem está na frente da máquina.
use super::{Pad, bit, stick};
use std::{
    fs::File,
    io::{ErrorKind, Read},
    os::unix::fs::OpenOptionsExt,
};

pub struct Port {
    file: File,
    sony: bool,
    buttons: u32,
    axes: [f32; 8],
}
/// Nos controles da Sony o triângulo e o quadrado trocam de lugar com X e Y.
const SONY: [&str; 4] = ["sony", "playstation", "dualsense", "dualshock"];
/// Sensores de movimento aparecem como joystick, mas não têm botões.
fn plays(name: &str) -> bool {
    !["motion", "accelerometer", "touchpad"]
        .iter()
        .any(|w| name.contains(w))
}
impl Port {
    pub fn find() -> Option<Self> {
        (0..8).find_map(|i| {
            let name = std::fs::read_to_string(format!("/sys/class/input/js{i}/device/name"))
                .unwrap_or_default()
                .to_lowercase();
            if !plays(&name) {
                return None;
            }
            let file = File::options()
                .read(true)
                .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
                .open(format!("/dev/input/js{i}"))
                .ok()?;
            Some(Self {
                file,
                sony: name == "wireless controller" || SONY.iter().any(|w| name.contains(w)),
                buttons: 0,
                // Os gatilhos descansam no mínimo. Os outros eixos, no meio.
                axes: [0., 0., -1., 0., 0., -1., 0., 0.],
            })
        })
    }
    pub fn read(&mut self) -> Option<u32> {
        let mut event = [0; 8];
        loop {
            match self.file.read(&mut event) {
                Ok(8) => self.take(event),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Some(self.state()),
                Err(e) if e.kind() == ErrorKind::Interrupted => (),
                _ => return None,
            }
        }
    }
    /// Quatro bytes de hora, dois de valor, um de tipo e um de número.
    fn take(&mut self, e: [u8; 8]) {
        let value = i16::from_le_bytes([e[4], e[5]]);
        let n = e[7] as usize;
        // O bit alto só diz que é o estado inicial.
        match e[6] & 0x7f {
            1 if n < 32 => {
                self.buttons = self.buttons & !(1 << n) | u32::from(value != 0) << n;
            }
            2 if n < self.axes.len() => self.axes[n] = f32::from(value) / 32767.,
            _ => (),
        }
    }
    fn state(&self) -> u32 {
        let a = self.axes;
        let mut out = stick(a[0], -a[1]) | stick(a[6], -a[7]);
        let (third, fourth) = if self.sony {
            (Pad::Options, Pad::Sheet)
        } else {
            (Pad::Sheet, Pad::Options)
        };
        // Do nono em diante a Sony põe os gatilhos antes, também como botões.
        let (view, menu) = if self.sony { (8, 9) } else { (6, 7) };
        for (n, pad) in [
            (0, Pad::Ok),
            (1, Pad::Back),
            (2, third),
            (3, fourth),
            (4, Pad::Before),
            (5, Pad::After),
            (view, Pad::View),
            (menu, Pad::Menu),
        ] {
            if self.buttons & (1 << n) != 0 {
                out |= bit(pad);
            }
        }
        if a[2] > -0.2 {
            out |= bit(Pad::PageUp);
        }
        if a[5] > -0.2 {
            out |= bit(Pad::PageDown);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pad(sony: bool) -> Port {
        Port {
            file: File::open("/dev/null").unwrap(),
            sony,
            buttons: 0,
            axes: [0., 0., -1., 0., 0., -1., 0., 0.],
        }
    }
    fn event(value: i16, kind: u8, n: u8) -> [u8; 8] {
        let [a, b] = value.to_le_bytes();
        [0, 0, 0, 0, a, b, kind, n]
    }
    #[test]
    fn buttons_and_axes_become_moves() {
        let mut p = pad(false);
        assert_eq!(p.state(), 0);
        p.take(event(1, 0x81, 0));
        assert_eq!(p.state(), bit(Pad::Ok));
        p.take(event(0, 1, 0));
        p.take(event(-32767, 2, 7));
        assert_eq!(p.state(), bit(Pad::Up));
        p.take(event(0, 2, 7));
        p.take(event(32767, 2, 5));
        assert_eq!(p.state(), bit(Pad::PageDown));
    }
    #[test]
    fn sony_swaps_square_and_triangle() {
        let (mut x, mut s) = (pad(false), pad(true));
        for p in [&mut x, &mut s] {
            p.take(event(1, 1, 3));
        }
        assert_eq!(x.state(), bit(Pad::Options));
        assert_eq!(s.state(), bit(Pad::Sheet));
    }
}
