//! Os controles de Xbox falam XInput. Os outros, como os de PlayStation, aparecem para o Windows como
//! joystick comum.
use super::{Pad, bit, stick};
use windows_sys::Win32::{Media::Multimedia::*, UI::Input::XboxController::*};

/// Um controle encontrado: se fala XInput, e em que porta.
pub struct Port(bool, u32);
impl Port {
    pub fn find() -> Option<Self> {
        (0..4)
            .find(|i| xbox(*i).is_some())
            .map(|i| Self(true, i))
            .or_else(|| {
                (0..4)
                    .find(|i| joystick(*i).is_some())
                    .map(|i| Self(false, i))
            })
    }
    /// Os botões seguros agora, ou nada quando o controle saiu.
    pub fn read(&mut self) -> Option<u32> {
        if self.0 {
            xbox(self.1)
        } else {
            joystick(self.1)
        }
    }
}
fn xbox(i: u32) -> Option<u32> {
    let mut s = XINPUT_STATE::default();
    if unsafe { XInputGetState(i, &mut s) } != 0 {
        return None;
    }
    let g = s.Gamepad;
    let mut out = stick(
        f32::from(g.sThumbLX) / 32767.,
        f32::from(g.sThumbLY) / 32767.,
    );
    for (mask, pad) in [
        (XINPUT_GAMEPAD_DPAD_UP, Pad::Up),
        (XINPUT_GAMEPAD_DPAD_DOWN, Pad::Down),
        (XINPUT_GAMEPAD_DPAD_LEFT, Pad::Left),
        (XINPUT_GAMEPAD_DPAD_RIGHT, Pad::Right),
        (XINPUT_GAMEPAD_A, Pad::Ok),
        (XINPUT_GAMEPAD_B, Pad::Back),
        (XINPUT_GAMEPAD_X, Pad::Sheet),
        (XINPUT_GAMEPAD_Y, Pad::Options),
        (XINPUT_GAMEPAD_LEFT_SHOULDER, Pad::Before),
        (XINPUT_GAMEPAD_RIGHT_SHOULDER, Pad::After),
        (XINPUT_GAMEPAD_START, Pad::Menu),
        (XINPUT_GAMEPAD_BACK, Pad::View),
    ] {
        if g.wButtons & mask != 0 {
            out |= bit(pad);
        }
    }
    if g.bLeftTrigger > 100 {
        out |= bit(Pad::PageUp);
    }
    if g.bRightTrigger > 100 {
        out |= bit(Pad::PageDown);
    }
    Some(out)
}
/// Joystick comum, na ordem de botões dos controles de PlayStation.
fn joystick(i: u32) -> Option<u32> {
    let mut j = JOYINFOEX {
        dwSize: size_of::<JOYINFOEX>() as u32,
        dwFlags: (JOY_RETURNX
            | JOY_RETURNY
            | JOY_RETURNPOV
            | JOY_RETURNBUTTONS
            | JOY_RETURNCENTERED) as u32,
        ..Default::default()
    };
    if unsafe { joyGetPosEx(i, &mut j) } != 0 {
        return None;
    }
    let axis = |v: u32| (v as f32 - 32767.) / 32767.;
    let mut out = stick(axis(j.dwXpos), -axis(j.dwYpos));
    if j.dwPOV < 36000 {
        out |= bit(match (j.dwPOV + 4500) / 9000 % 4 {
            0 => Pad::Up,
            1 => Pad::Right,
            2 => Pad::Down,
            _ => Pad::Left,
        });
    }
    for (n, pad) in [
        (0, Pad::Sheet),
        (1, Pad::Ok),
        (2, Pad::Back),
        (3, Pad::Options),
        (4, Pad::Before),
        (5, Pad::After),
        (6, Pad::PageUp),
        (7, Pad::PageDown),
        (8, Pad::View),
        (9, Pad::Menu),
    ] {
        if j.dwButtons & (1 << n) != 0 {
            out |= bit(pad);
        }
    }
    Some(out)
}
