use crate::{App, Event, mpv, post, sistema};
use slint::{
    ComponentHandle,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
            keyboard::{Key, ModifiersState, NamedKey},
            window::{CursorIcon, ResizeDirection, Window},
        },
    },
};
use std::{
    cell::{Cell, RefCell},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// O cursor sobre a janela, para a barra do filme aparecer e sumir.
#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub inside: bool,
    pub pressed: bool,
    pub moved: Option<Instant>,
}
thread_local! {
    static VIEW: RefCell<Option<slint::Weak<App>>> = const { RefCell::new(None) };
    static POINTER: Cell<Pointer> = const { Cell::new(Pointer { x: 0., y: 0., inside: false, pressed: false, moved: None }) };
}
static FOCUSED: AtomicBool = AtomicBool::new(true);

pub fn pointer() -> Pointer {
    POINTER.with(Cell::get)
}
pub fn view() -> Option<App> {
    VIEW.with(|v| v.borrow().as_ref().and_then(slint::Weak::upgrade))
}
pub fn with_window<T>(f: impl FnOnce(&Window) -> T) -> Option<T> {
    view()?.window().with_winit_window(f)
}
pub fn redraw() {
    if let Some(app) = view() {
        app.window().request_redraw();
    }
}
/// Verdadeiro quando a janela principal está na frente.
pub fn focused() -> bool {
    FOCUSED.load(Ordering::Relaxed)
}
/// Último recurso, quando nem a janela abriu.
pub fn fatal(text: &str) {
    eprintln!("{text}");
    sistema::notify("DESGRAÇAFLIX", text);
}
pub fn attach_when_ready(weak: slint::Weak<App>, attempts: u8) {
    slint::Timer::single_shot(Duration::from_millis(10), move || {
        let Some(app) = weak.upgrade() else { return };
        if app.window().has_winit_window() {
            attach(&app);
        } else if attempts > 1 {
            attach_when_ready(weak, attempts - 1);
        } else {
            // Sem acesso à janela, fica a moldura do sistema.
            post(Event::Attached);
        }
    });
}
fn attach(app: &App) {
    VIEW.with(|v| v.replace(Some(app.as_weak())));
    app.set_integrated(true);
    app.on_window_command(|button| {
        with_window(|w| match button {
            0 => w.set_minimized(true),
            1 => w.set_maximized(!w.is_maximized()),
            _ => post(Event::Exit),
        });
    });
    let (size, show) = (app.as_weak(), app.as_weak());
    mpv::install(
        app.window(),
        mpv::Place::Main,
        || mpv::display(view()?.window()),
        move || {
            let app = size.upgrade()?;
            let scale = app.window().scale_factor();
            let px = |n: f32| (n * scale).round().max(1.) as u32;
            app.get_playing()
                .then(|| (px(app.get_film_width()), px(app.get_film_height())))
        },
        move |image| {
            if let Some(app) = show.upgrade() {
                app.set_film(image);
            }
        },
    );
    watch(app);
    post(Event::Attached);
}

pub fn border(x: f32, y: f32, width: f32, height: f32, grip: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    match (x < grip, x >= width - grip, y < grip, y >= height - grip) {
        (true, _, true, _) => Some(NorthWest),
        (_, true, true, _) => Some(NorthEast),
        (true, _, _, true) => Some(SouthWest),
        (_, true, _, true) => Some(SouthEast),
        (true, _, _, _) => Some(West),
        (_, true, _, _) => Some(East),
        (_, _, true, _) => Some(North),
        (_, _, _, true) => Some(South),
        _ => None,
    }
}
pub fn cursor(edge: Option<ResizeDirection>) -> CursorIcon {
    edge.map_or(CursorIcon::Default, CursorIcon::from)
}
/// Escala do monitor vezes a escolha da pessoa. O Slint recalcula tudo a partir daí.
pub fn rescale(app: &App, zoom: f32) {
    let Some((base, size)) = app
        .window()
        .with_winit_window(|w| (w.scale_factor() as f32, w.inner_size()))
    else {
        return;
    };
    // A mesma variável que o Slint respeita.
    let base = std::env::var("SLINT_SCALE_FACTOR")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(base);
    let scale_factor = base * zoom;
    if size.width < 1 || (app.window().scale_factor() - scale_factor).abs() < 0.001 {
        return;
    }
    let window = app.window();
    window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
    window.dispatch_event(slint::platform::WindowEvent::Resized {
        size: slint::LogicalSize::new(
            size.width as f32 / scale_factor,
            size.height as f32 / scale_factor,
        ),
    });
    window.request_redraw();
}

fn watch(app: &App) {
    let weak = app.as_weak();
    let mut keys = ModifiersState::empty();
    let mut edged = false;
    let mut last: Option<Instant> = None;
    app.window().on_winit_window_event(move |window, event| {
        let Some(app) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let scale = window.scale_factor();
        let size = window.size().to_logical(scale);
        let p = pointer();
        // Em tela cheia ou ocupando tudo não há borda para puxar.
        let free = !app.get_cinema() && !app.get_zoomed();
        let edge = |x, y| {
            free.then(|| border(x, y, size.width, size.height, 5.))
                .flatten()
        };
        match event {
            WindowEvent::ModifiersChanged(m) => keys = m.state(),
            WindowEvent::Focused(yes) => FOCUSED.store(*yes, Ordering::Relaxed),
            WindowEvent::Resized(_) => {
                if let Some(big) = window.with_winit_window(Window::is_maximized) {
                    app.set_zoomed(big);
                }
            }
            // Outro monitor, outra escala. O Slint acerta a dele, e a da pessoa volta por cima.
            WindowEvent::ScaleFactorChanged { .. } => post(Event::Scale),
            WindowEvent::DroppedFile(path) => {
                post(Event::Arg(path.to_string_lossy().into_owned()));
                return EventResult::PreventDefault;
            }
            WindowEvent::CursorLeft { .. } => {
                POINTER.with(|c| c.set(Pointer { inside: false, ..p }));
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32 / scale, position.y as f32 / scale);
                if (x, y) != (p.x, p.y) || !p.inside {
                    POINTER.with(|c| {
                        c.set(Pointer {
                            x,
                            y,
                            inside: true,
                            moved: Some(Instant::now()),
                            ..p
                        })
                    });
                }
                let over = edge(x, y);
                // O Slint só troca o cursor quando muda de item, então a borda devolve o que pegou.
                if over.is_some() || edged {
                    window.with_winit_window(|w| w.set_cursor(cursor(over)));
                    edged = over.is_some();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                if *button == MouseButton::Left {
                    POINTER.with(|c| c.set(Pointer { pressed: down, ..p }));
                }
                if !down || app.get_cinema() {
                    return EventResult::Propagate;
                }
                if *button == MouseButton::Left
                    && let Some(way) = edge(p.x, p.y)
                {
                    window.with_winit_window(|w| w.drag_resize_window(way));
                    return EventResult::PreventDefault;
                }
                // O 2 é a barra de título, na mesma conta que o Windows usa.
                if app.invoke_hit_test(p.x, p.y) != 2 {
                    return EventResult::Propagate;
                }
                match button {
                    MouseButton::Left => {
                        let twice = last
                            .replace(Instant::now())
                            .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                        if twice {
                            last = None;
                            app.invoke_window_command(1);
                        } else {
                            window.with_winit_window(|w| w.drag_window());
                        }
                        POINTER.with(|c| {
                            c.set(Pointer {
                                pressed: false,
                                ..p
                            })
                        });
                    }
                    MouseButton::Right => {
                        window.with_winit_window(|w| {
                            w.show_window_menu(slint::winit_030::winit::dpi::LogicalPosition::new(
                                p.x * scale / w.scale_factor() as f32,
                                p.y * scale / w.scale_factor() as f32,
                            ));
                        });
                    }
                    _ => return EventResult::Propagate,
                }
                return EventResult::PreventDefault;
            }
            // Sobre o filme e os controles a roda muda o volume.
            WindowEvent::MouseWheel { delta, .. }
                if app.get_playing() && app.get_panel().is_empty() && app.get_side() == 0 =>
            {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y > 0.,
                    MouseScrollDelta::PixelDelta(d) => d.y > 0.,
                };
                app.invoke_control(if up { "louder" } else { "quieter" }.into(), 0.);
                return EventResult::PreventDefault;
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && press(&app, event, keys) =>
            {
                return EventResult::PreventDefault;
            }
            _ => (),
        }
        EventResult::Propagate
    });
}
/// As mesmas teclas do Windows. Falso quando ela é do item com foco.
fn press(app: &App, e: &KeyEvent, held: ModifiersState) -> bool {
    use NamedKey as N;
    let named = match &e.logical_key {
        Key::Named(n) => Some(*n),
        _ => None,
    };
    let letter = match &e.logical_key {
        Key::Character(c) => c.to_lowercase(),
        _ => String::new(),
    };
    let media = match named {
        Some(N::MediaPlayPause | N::MediaPlay | N::MediaPause) => "pause",
        Some(N::MediaStop) => "back",
        Some(N::MediaTrackNext) => "next",
        Some(N::MediaTrackPrevious) => "previous",
        Some(N::MediaFastForward) => "forward",
        Some(N::MediaRewind) => "rewind",
        Some(N::BrowserBack) => {
            post(Event::Back);
            return true;
        }
        _ => "",
    };
    if !media.is_empty() {
        post(Event::Control(media.into(), 0.));
        return true;
    }
    let arrows = matches!(
        named,
        Some(N::ArrowLeft | N::ArrowRight | N::ArrowUp | N::ArrowDown)
    );
    let clear = app.get_panel().is_empty();
    // Com a gaveta aberta estas teclas andam por ela. As letras continuam valendo.
    let moves = arrows || matches!(named, Some(N::Escape | N::Space | N::Enter | N::Tab));
    if app.get_playing() && clear && (app.get_side() == 0 || !moves) {
        let action = match (named, letter.as_str()) {
            (Some(N::Escape), _) => "escape",
            (Some(N::Space), _) => "pause",
            (Some(N::ArrowLeft), _) => "rewind",
            (Some(N::ArrowRight), _) => "forward",
            (Some(N::ArrowUp), _) => "louder",
            (Some(N::ArrowDown), _) => "quieter",
            (Some(N::F11), _) | (_, "f") => "fullscreen",
            (Some(N::Enter), _) => "skip",
            (Some(N::Tab), _) => "stats",
            (_, "m") => "mute",
            (_, "j") => "subtitles",
            (_, "a") => "audio",
            (_, "#") => "cycle-audio",
            (_, "o") => "options",
            (_, "n") => "next",
            (_, "b") => "previous",
            (_, "i") => "mini",
            (_, "s") => "shot",
            (_, "q") => "back",
            (_, ".") => "frame",
            (_, "[") => "slower",
            (_, "]") => "faster",
            (_, "d") if held.control_key() => "download",
            _ => "",
        };
        if !action.is_empty() {
            if !e.repeat || arrows {
                app.invoke_control(action.into(), 0.);
            }
            return true;
        }
    }
    if named == Some(N::Escape) && !clear && !app.get_menu_open() {
        app.invoke_dismiss();
        return true;
    }
    if named == Some(N::Escape) && app.get_side() > 0 {
        post(Event::Back);
        return true;
    }
    if named == Some(N::F1) {
        post(Event::Set(crate::ajustes::Key::Keys));
        return true;
    }
    if arrows && crate::foco::lost(app) {
        use crate::foco::Way::*;
        crate::foco::go(
            app,
            match named {
                Some(N::ArrowLeft) => Left,
                Some(N::ArrowUp) => Up,
                Some(N::ArrowRight) => Right,
                _ => Down,
            },
        );
        return true;
    }
    if letter == "k" && held.control_key() && clear {
        app.invoke_focus_search();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grips_cover_the_edges_only() {
        use ResizeDirection::*;
        for (x, y, expected) in [
            (0., 0., Some(NorthWest)),
            (879., 579., Some(SouthEast)),
            (2., 300., Some(West)),
            (400., 1., Some(North)),
            (5., 5., None),
            (440., 290., None),
        ] {
            assert_eq!(border(x, y, 880., 580., 5.), expected);
        }
    }
}
