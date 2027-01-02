//! Keep the Windows frame styles for resizing, snapping, system menus and shortcuts.
//! Slint paints the entire client area, including the caption and its controls.
use crate::{App, Event, post, sistema};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;
use std::{cell::RefCell, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::SystemServices::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

thread_local! { static VIEW: RefCell<Option<slint::Weak<App>>> = const { RefCell::new(None) }; }

/// Verdadeiro quando alguma janela deste app está na frente.
pub fn focused() -> bool {
    let mut owner = 0;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
            windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow(),
            &mut owner,
        );
    }
    owner == std::process::id()
}
/// Último recurso, quando nem a janela abriu.
pub fn fatal(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide.as_ptr(),
            windows_sys::core::w!("DESGRAÇAFLIX"),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn animations_enabled() -> bool {
    let mut enabled = 1i32;
    // SPI_GETCLIENTAREAANIMATION writes a BOOL to the supplied buffer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

pub fn attach_when_ready(weak: slint::Weak<App>, attempts: u8) {
    slint::Timer::single_shot(std::time::Duration::from_millis(10), move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        if let Err(error) = attach(&app) {
            if attempts > 1 {
                attach_when_ready(weak, attempts - 1);
            } else {
                eprintln!("Falha na integração com a janela: {error}");
            }
        }
    });
}

fn attach(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.window().window_handle();
    let RawWindowHandle::Win32(h) = handle.window_handle()?.as_raw() else {
        return Err("Janela Win32 indisponível".into());
    };
    let hwnd = h.hwnd.get() as HWND;
    VIEW.with(|v| v.replace(Some(app.as_weak())));
    // SAFETY: The subclass and all access to the weak UI handle live on the UI thread.
    unsafe {
        if SetWindowSubclass(hwnd, Some(frame_proc), 1, 0) == 0 {
            return Err("Falha ao configurar a barra de título".into());
        }
        let dark = 1u32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as _,
            (&dark as *const u32).cast(),
            4,
        );
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        // Use the same embedded resource for Explorer, Alt+Tab and the taskbar.
        let module = GetWindowLongPtrW(hwnd, GWLP_HINSTANCE) as HINSTANCE;
        for (slot, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetricsForDpi(metric, GetDpiForWindow(hwnd));
            let icon = LoadImageW(module, 1usize as _, IMAGE_ICON, size, size, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, slot as _, icon as _);
            }
        }
    }
    sistema::attach(hwnd);
    app.set_integrated(true);
    post(Event::Attached);
    app.on_window_command(move |button| unsafe {
        let command = match button {
            0 => SC_MINIMIZE,
            1 if IsZoomed(hwnd) != 0 => SC_RESTORE,
            1 => SC_MAXIMIZE,
            _ => SC_CLOSE,
        };
        PostMessageW(hwnd, WM_SYSCOMMAND, command as _, 0);
    });
    Ok(())
}

/// Escala do monitor vezes a escolha da pessoa. O Slint recalcula tudo a partir daí.
pub fn rescale(app: &App, zoom: f32) {
    let hwnd = sistema::window();
    if hwnd.is_null() {
        return;
    }
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect) };
    // A mesma variável que o Slint respeita.
    let base = std::env::var("SLINT_SCALE_FACTOR")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or_else(|| unsafe { GetDpiForWindow(hwnd) } as f32 / 96.);
    let scale_factor = base * zoom;
    if rect.right < 1 || (app.window().scale_factor() - scale_factor).abs() < 0.001 {
        return;
    }
    let window = app.window();
    window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
    window.dispatch_event(slint::platform::WindowEvent::Resized {
        size: slint::LogicalSize::new(
            rect.right as f32 / scale_factor,
            rect.bottom as f32 / scale_factor,
        ),
    });
    window.request_redraw();
}

pub fn border(x: i32, y: i32, width: i32, height: i32, grip: i32) -> Option<u32> {
    match (x < grip, x >= width - grip, y < grip, y >= height - grip) {
        (true, _, true, _) => Some(HTTOPLEFT),
        (_, true, true, _) => Some(HTTOPRIGHT),
        (true, _, _, true) => Some(HTBOTTOMLEFT),
        (_, true, _, true) => Some(HTBOTTOMRIGHT),
        (true, _, _, _) => Some(HTLEFT),
        (_, true, _, _) => Some(HTRIGHT),
        (_, _, true, _) => Some(HTTOP),
        (_, _, _, true) => Some(HTBOTTOM),
        _ => None,
    }
}

/// Teclas de mídia do teclado, do fone ou de um controle remoto.
pub fn media_key(lp: LPARAM) -> bool {
    let action = match (lp >> 16) as u32 & 0xfff {
        APPCOMMAND_MEDIA_PLAY_PAUSE | APPCOMMAND_MEDIA_PLAY | APPCOMMAND_MEDIA_PAUSE => "pause",
        APPCOMMAND_MEDIA_STOP => "back",
        APPCOMMAND_MEDIA_NEXTTRACK => "next",
        APPCOMMAND_MEDIA_PREVIOUSTRACK => "previous",
        APPCOMMAND_MEDIA_FAST_FORWARD => "forward",
        APPCOMMAND_MEDIA_REWIND => "rewind",
        APPCOMMAND_BROWSER_BACKWARD => {
            post(Event::Back);
            return true;
        }
        _ => return false,
    };
    post(Event::Control(action.into(), 0.));
    true
}

unsafe extern "system" fn frame_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 supplies these parameters for this HWND until WM_NCDESTROY.
    unsafe {
        if msg == WM_NCCALCSIZE && lp != 0 {
            // The proposed RECT also occupies the first field of NCCALCSIZE_PARAMS.
            let rect = &mut *(lp as *mut RECT);
            if IsZoomed(hwnd) != 0
                && !VIEW.with(|v| {
                    v.borrow()
                        .as_ref()
                        .and_then(slint::Weak::upgrade)
                        .is_some_and(|a| a.get_cinema())
                })
            {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as _,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST), &mut info) != 0
                {
                    *rect = info.rcWork;
                }
            }
            return 0;
        }
        // Medir pelo WM_PAINT não muda o que o Slint desenha. O aviso de desenho dele descarregaria os caches.
        if msg == WM_PAINT && crate::perf::on() {
            crate::perf::draw_begin();
            let done = DefSubclassProc(hwnd, msg, wp, lp);
            let app = VIEW.with(|v| v.borrow().as_ref().and_then(slint::Weak::upgrade));
            crate::perf::draw_end(app.map_or(0., |a| a.get_scroll_offset()));
            return done;
        }
        if msg == sistema::TRAY {
            match lp as u32 & 0xffff {
                WM_CONTEXTMENU => {
                    if let Some(app) =
                        VIEW.with(|v| v.borrow().as_ref().and_then(slint::Weak::upgrade))
                    {
                        crate::tray_pick(&app, sistema::menu(&crate::tray_rows(&app)));
                    }
                }
                // NIN_SELECT, NIN_KEYSELECT e clique no aviso.
                0x400 | 0x401 => post(Event::Reveal),
                NIN_BALLOONUSERCLICK => post(Event::Notified),
                _ => (),
            }
            return 0;
        }
        if msg == sistema::reborn() && sistema::has_tray() {
            sistema::tray();
        }
        if msg == WM_COPYDATA {
            if let Some(text) = sistema::message(lp) {
                post(Event::Arg(text));
                return 1;
            }
        }
        if msg == WM_DROPFILES {
            for file in sistema::dropped(wp as _) {
                post(Event::Arg(file));
            }
            return 0;
        }
        if msg == WM_APPCOMMAND && media_key(lp) {
            return 1;
        }
        // Outro monitor, outra escala. O Slint acerta a dele, e a da pessoa volta por cima.
        if msg == WM_DPICHANGED {
            post(Event::Scale);
        }
        // O Windows está desligando. Não dá tempo de perguntar nada.
        if msg == WM_ENDSESSION && wp != 0 {
            crate::farewell();
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(frame_proc), id);
            VIEW.with(|v| v.replace(None));
        }
        if matches!(
            msg,
            WM_NCHITTEST
                | WM_MOUSEWHEEL
                | WM_SIZE
                | WM_NCMOUSEMOVE
                | WM_NCMOUSELEAVE
                | WM_KEYDOWN
                | WM_NCLBUTTONDOWN
                | WM_LBUTTONUP
                | WM_NCLBUTTONUP
                | WM_CAPTURECHANGED
        ) && let Some(app) = VIEW.with(|v| v.borrow().as_ref().and_then(slint::Weak::upgrade))
        {
            match msg {
                // Preserve Slint's momentum and high-precision touchpad input. Give a
                // physical wheel notch 96 logical pixels of travel instead of 60.
                WM_MOUSEWHEEL
                    if !app.get_playing() && app.get_panel().is_empty() && wp & 0xffff == 0 =>
                {
                    let delta = (wp >> 16) as i16 as i32;
                    if delta != 0 && delta % 120 == 0 {
                        let scaled = (delta * 8 / 5).clamp(-32768, 32767);
                        return DefSubclassProc(hwnd, msg, (scaled as u16 as usize) << 16, lp);
                    }
                }
                // Sobre os controles a roda muda o volume, como sobre o vídeo.
                WM_MOUSEWHEEL
                    if app.get_playing() && app.get_panel().is_empty() && app.get_side() == 0 =>
                {
                    let up = (wp >> 16) as i16 > 0;
                    app.invoke_control(if up { "louder" } else { "quieter" }.into(), 0.);
                    return 0;
                }
                WM_NCHITTEST => {
                    if app.get_cinema() {
                        return HTCLIENT as _;
                    }
                    let mut point = POINT {
                        x: lp as i16 as i32,
                        y: (lp >> 16) as i16 as i32,
                    };
                    let mut rect = RECT::default();
                    ScreenToClient(hwnd, &mut point);
                    GetClientRect(hwnd, &mut rect);
                    let scale = app.window().scale_factor();
                    if IsZoomed(hwnd) == 0
                        && let Some(hit) = border(
                            point.x,
                            point.y,
                            rect.right,
                            rect.bottom,
                            (5.0 * scale).round() as i32,
                        )
                    {
                        return hit as _;
                    }
                    return app.invoke_hit_test(point.x as f32 / scale, point.y as f32 / scale)
                        as _;
                }
                WM_NCLBUTTONDOWN if wp == HTMAXBUTTON as usize => {
                    SetCapture(hwnd);
                    app.set_max_pressed(true);
                    return 0;
                }
                WM_CAPTURECHANGED => app.set_max_pressed(false),
                WM_LBUTTONUP | WM_NCLBUTTONUP if app.get_max_pressed() => {
                    let mut point = POINT {
                        x: lp as i16 as i32,
                        y: (lp >> 16) as i16 as i32,
                    };
                    if msg == WM_NCLBUTTONUP {
                        ScreenToClient(hwnd, &mut point);
                    }
                    app.set_max_pressed(false);
                    app.set_max_hover(false);
                    if GetCapture() == hwnd {
                        ReleaseCapture();
                    }
                    let scale = app.window().scale_factor();
                    if app.invoke_hit_test(point.x as f32 / scale, point.y as f32 / scale)
                        == HTMAXBUTTON as i32
                    {
                        app.invoke_window_command(1);
                    }
                    return 0;
                }
                WM_SIZE => {
                    app.set_zoomed(IsZoomed(hwnd) != 0);
                    if app.get_playing() {
                        crate::player::layout(&app, hwnd);
                    }
                }
                // Com a gaveta aberta estas teclas andam por ela. As letras continuam valendo.
                WM_KEYDOWN
                    if app.get_playing()
                        && app.get_panel().is_empty()
                        && (app.get_side() == 0
                            || !matches!(
                                wp as u16,
                                VK_ESCAPE
                                    | VK_SPACE
                                    | VK_RETURN
                                    | VK_TAB
                                    | VK_LEFT
                                    | VK_RIGHT
                                    | VK_UP
                                    | VK_DOWN
                            )) =>
                {
                    let action = match wp as u16 {
                        VK_ESCAPE => "escape",
                        VK_SPACE => "pause",
                        VK_LEFT => "rewind",
                        VK_RIGHT => "forward",
                        VK_UP => "louder",
                        VK_DOWN => "quieter",
                        VK_F11 | 0x46 => "fullscreen",
                        0x4d => "mute",
                        0x4a => "subtitles",
                        0x41 => "audio",
                        0x33 if GetKeyState(VK_SHIFT as i32) < 0 => "cycle-audio",
                        0x4f => "options",
                        0x4e => "next",
                        0x42 => "previous",
                        0x49 => "mini",
                        0x53 => "shot",
                        0x51 => "back",
                        VK_RETURN => "skip",
                        VK_TAB => "stats",
                        VK_OEM_PERIOD => "frame",
                        VK_OEM_4 => "slower",
                        VK_OEM_6 => "faster",
                        0x44 if GetKeyState(VK_CONTROL as i32) < 0 => "download",
                        _ => "",
                    };
                    if !action.is_empty() {
                        if lp & (1 << 30) == 0
                            || matches!(wp as u16, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN)
                        {
                            app.invoke_control(action.into(), 0.);
                        }
                        return 0;
                    }
                }
                WM_NCMOUSEMOVE => {
                    let hover = wp == HTMAXBUTTON as usize;
                    if hover && !app.get_max_hover() {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut track);
                    }
                    app.set_max_hover(hover);
                }
                WM_NCMOUSELEAVE => app.set_max_hover(false),
                // Com um menu aberto, o próprio Slint o fecha.
                WM_KEYDOWN
                    if wp == VK_ESCAPE as usize
                        && !app.get_panel().is_empty()
                        && !app.get_menu_open() =>
                {
                    app.invoke_dismiss();
                    return 0;
                }
                // A gaveta do player fecha com Esc, como um painel.
                WM_KEYDOWN if wp == VK_ESCAPE as usize && app.get_side() > 0 => {
                    post(Event::Back);
                    return 0;
                }
                WM_KEYDOWN if wp == VK_F1 as usize => {
                    post(Event::Set(crate::ajustes::Key::Keys));
                    return 0;
                }
                WM_KEYDOWN
                    if matches!(wp as u16, VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN)
                        && crate::foco::lost(&app) =>
                {
                    use crate::foco::Way::*;
                    crate::foco::go(
                        &app,
                        match wp as u16 {
                            VK_LEFT => Left,
                            VK_UP => Up,
                            VK_RIGHT => Right,
                            _ => Down,
                        },
                    );
                    return 0;
                }
                WM_KEYDOWN
                    if wp == 0x4b
                        && GetKeyState(VK_CONTROL as i32) < 0
                        && app.get_panel().is_empty() =>
                {
                    app.invoke_focus_search();
                    return 0;
                }
                _ => (),
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_grips_at_multiple_scales() {
        for scale in [1., 1.25, 1.5, 2.] {
            let (w, h, g) = (
                (880. * scale) as i32,
                (580. * scale) as i32,
                (5. * scale) as i32,
            );
            for (x, y, expected) in [
                (0, 0, HTTOPLEFT),
                (w - 1, 0, HTTOPRIGHT),
                (0, h - 1, HTBOTTOMLEFT),
                (w - 1, h - 1, HTBOTTOMRIGHT),
                (20, 1, HTTOP),
                (2, 30, HTLEFT),
                (w - 1, 50, HTRIGHT),
                (30, h - 1, HTBOTTOM),
            ] {
                assert_eq!(border(x, y, w, h, g), Some(expected));
            }
            assert_eq!(border(g, g, w, h, g), None);
        }
    }
}
