//! Player suspenso: uma segunda janela do Slint, pequena e por cima das outras.
use super::mpv;
use crate::{Event, Mini, ajustes::Place, frame, post};
use slint::{
    ComponentHandle,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
            event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
            keyboard::{Key, NamedKey},
        },
    },
};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

thread_local! { static MINI: RefCell<Option<Mini>> = const { RefCell::new(None) }; }
const STRIP: f32 = 40.;
const RATIO: f32 = 16. / 9.;
/// Altura da janela para o vídeo ficar em 16:9.
fn tall(width: f32) -> f32 {
    (width / RATIO).round() + STRIP
}
fn mini() -> Option<Mini> {
    MINI.with(|m| m.borrow().as_ref().map(ComponentHandle::clone_strong))
}

pub fn open(title: &str, next: bool, place: Option<Place>) -> bool {
    close();
    let Ok(m) = Mini::new() else {
        return false;
    };
    m.set_name(title.into());
    m.set_has_next(next);
    m.on_control(|name| post(Event::Control(name.to_string(), 0.)));
    let (weak, sized, shown) = (m.as_weak(), m.as_weak(), m.as_weak());
    mpv::install(
        m.window(),
        mpv::Place::Mini,
        move || mpv::display(weak.upgrade()?.window()),
        move || {
            let m = sized.upgrade()?;
            let s = m.window().size();
            let strip = (STRIP * m.window().scale_factor()).round() as u32;
            Some((s.width, s.height.saturating_sub(strip)))
        },
        move |image| {
            if let Some(m) = shown.upgrade() {
                m.set_film(image);
            }
        },
    );
    watch(&m);
    if m.show().is_err() {
        return false;
    }
    MINI.with(|x| x.replace(Some(m.clone_strong())));
    settle(m.as_weak(), place, 20);
    true
}
/// A janela do sistema só existe um pouco depois de `show`.
fn settle(weak: slint::Weak<Mini>, place: Option<Place>, tries: u8) {
    slint::Timer::single_shot(Duration::from_millis(10), move || {
        let Some(m) = weak.upgrade() else { return };
        let scale = m.window().scale_factor();
        let done = m.window().with_winit_window(|w| {
            let place = place.filter(|p| {
                // O monitor onde ela ficou pode não existir mais.
                w.available_monitors().any(|s| {
                    let (at, size) = (s.position(), s.size());
                    p.x + p.width > at.x
                        && p.x < at.x + size.width as i32
                        && p.y + p.height > at.y
                        && p.y < at.y + size.height as i32
                })
            });
            let width = place.map_or(460., |p| (p.width as f32 / scale).clamp(280., 1400.));
            let size = PhysicalSize::new(
                (width * scale).round() as u32,
                (tall(width) * scale).round() as u32,
            );
            let _ = w.request_inner_size(size);
            w.set_min_inner_size(Some(LogicalSize::new(280., tall(280.))));
            let corner = w.current_monitor().map(|s| {
                let gap = (18. * scale) as i32;
                // Quase todo ambiente tem uma barra de um lado. A folga embaixo passa por cima dela.
                let bar = (48. * scale) as i32;
                PhysicalPosition::new(
                    s.position().x + s.size().width as i32 - size.width as i32 - gap,
                    s.position().y + s.size().height as i32 - size.height as i32 - gap - bar,
                )
            });
            let at = place.map(|p| PhysicalPosition::new(p.x, p.y)).or(corner);
            if let Some(at) = at {
                w.set_outer_position(at);
            }
        });
        if done.is_none() && tries > 0 {
            settle(m.as_weak(), place, tries - 1);
        }
    });
}
fn watch(m: &Mini) {
    let weak = m.as_weak();
    let mut at = (0f32, 0f32);
    let mut last: Option<Instant> = None;
    let trim = slint::Timer::default();
    m.window().on_winit_window_event(move |window, event| {
        let Some(m) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let scale = window.scale_factor();
        let size = window.size().to_logical(scale);
        let edge = frame::border(at.0, at.1, size.width, size.height, 6.);
        let control = |name: &str| post(Event::Control(name.into(), 0.));
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                at = (position.x as f32 / scale, position.y as f32 / scale);
                window.with_winit_window(|w| {
                    w.set_cursor(frame::cursor(frame::border(
                        at.0,
                        at.1,
                        size.width,
                        size.height,
                        6.,
                    )));
                });
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(way) = edge {
                    window.with_winit_window(|w| w.drag_resize_window(way));
                    return EventResult::PreventDefault;
                }
                if !m.invoke_over_button(at.0, at.1) {
                    if last
                        .replace(Instant::now())
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(400))
                    {
                        control("dock");
                    } else {
                        window.with_winit_window(|w| w.drag_window());
                    }
                    return EventResult::PreventDefault;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y > 0.,
                    MouseScrollDelta::PixelDelta(p) => p.y > 0.,
                };
                control(if up { "louder" } else { "quieter" });
                return EventResult::PreventDefault;
            }
            WindowEvent::Resized(_) => {
                // O vídeo volta a 16:9 quando a pessoa para de puxar a borda.
                let weak = m.as_weak();
                trim.start(
                    slint::TimerMode::SingleShot,
                    Duration::from_millis(250),
                    move || {
                        let Some(m) = weak.upgrade() else { return };
                        let s = m.window().size().to_logical(m.window().scale_factor());
                        if (s.height - tall(s.width)).abs() > 1.5 {
                            m.window().with_winit_window(|w| {
                                let _ =
                                    w.request_inner_size(LogicalSize::new(s.width, tall(s.width)));
                            });
                        }
                    },
                );
            }
            WindowEvent::CloseRequested => {
                control("back");
                return EventResult::PreventDefault;
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                let action = match logical_key {
                    Key::Named(NamedKey::Space | NamedKey::MediaPlayPause) => "pause",
                    Key::Named(NamedKey::ArrowLeft) => "rewind",
                    Key::Named(NamedKey::ArrowRight) => "forward",
                    Key::Named(NamedKey::ArrowUp) => "louder",
                    Key::Named(NamedKey::ArrowDown) => "quieter",
                    Key::Named(NamedKey::Enter | NamedKey::Escape) => "dock",
                    Key::Character(c) if c.eq_ignore_ascii_case("m") => "mute",
                    Key::Character(c) if c.eq_ignore_ascii_case("i") => "dock",
                    _ => return EventResult::Propagate,
                };
                control(action);
                return EventResult::PreventDefault;
            }
            _ => (),
        }
        EventResult::Propagate
    });
}
#[cfg_attr(feature = "portatil", allow(dead_code))]
pub fn is_open() -> bool {
    MINI.with(|m| m.borrow().is_some())
}
pub fn redraw() {
    if let Some(m) = mini() {
        m.window().request_redraw();
    }
}
pub fn place() -> Option<Place> {
    let m = mini()?;
    m.window()
        .with_winit_window(|w| {
            let (at, size) = (w.outer_position().ok()?, w.inner_size());
            Some(Place {
                x: at.x,
                y: at.y,
                width: size.width as i32,
                height: size.height as i32,
                maximized: false,
            })
        })
        .flatten()
}
/// Esconder a janela também solta o desenho do MPV, ainda com o OpenGL dela ativo.
pub fn close() {
    if let Some(m) = MINI.with(|m| m.take()) {
        let _ = m.hide();
    }
}
pub fn update(paused: bool, part: f32) {
    if let Some(m) = mini() {
        m.set_paused(paused);
        m.set_part(part.clamp(0., 1.));
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn video_keeps_its_shape() {
        assert_eq!(super::tall(480.), 310.);
    }
}
