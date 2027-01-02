//! Player suspenso: uma janela pequena, sempre por cima, que recebe a mesma superfície do vídeo.
//! O MPV não reinicia. A faixa de baixo é desenhada com GDI, sem outra janela do Slint.
use crate::{Event, ajustes::Place, post, sistema::wide};
use std::{cell::RefCell, ptr};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::WM_MOUSELEAVE, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

struct Mini {
    hwnd: HWND,
    surface: HWND,
    title: String,
    paused: bool,
    part: f32,
    next: bool,
    hot: i32,
    down: i32,
}
thread_local! { static MINI: RefCell<Option<Mini>> = const { RefCell::new(None) }; }

const STRIP: i32 = 40;
const RATIO: f32 = 16. / 9.;
const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
/// Os botões, da esquerda para a direita, com o desenho da fonte de símbolos do Windows.
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Pause,
    Next,
    Dock,
    Close,
}
fn px(h: HWND, n: i32) -> i32 {
    n * unsafe { GetDpiForWindow(h) }.max(96) as i32 / 96
}
fn size(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(h, &mut r);
    }
    (r.right, r.bottom)
}
/// Onde cada botão fica na faixa.
fn buttons(width: i32, strip: i32, next: bool) -> Vec<(Button, i32)> {
    let mut list = vec![(Button::Pause, 0)];
    if next {
        list.push((Button::Next, strip));
    }
    list.push((Button::Dock, width - 2 * strip));
    list.push((Button::Close, width - strip));
    list
}
fn hit(h: HWND, x: i32, y: i32) -> Option<Button> {
    let (w, height) = size(h);
    let strip = px(h, STRIP);
    if y < height - strip || y >= height {
        return None;
    }
    let next = MINI.with(|m| m.borrow().as_ref().is_some_and(|m| m.next));
    buttons(w, strip, next)
        .into_iter()
        .find(|(_, at)| x >= *at && x < at + strip)
        .map(|(b, _)| b)
}
/// Altura da janela para o vídeo ficar em 16:9.
fn tall(width: i32, strip: i32) -> i32 {
    (width as f32 / RATIO).round() as i32 + strip
}

pub fn open(surface: HWND, title: &str, next: bool, place: Option<Place>) -> bool {
    close_window();
    unsafe {
        let module = GetModuleHandleW(ptr::null());
        let class = w!("DesgracaflixMini");
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(mini_proc),
            hInstance: module,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        });
        let mut screen = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut screen as *mut RECT).cast(), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            wide(title).as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            screen.left,
            screen.top,
            480,
            310,
            ptr::null_mut(),
            ptr::null_mut(),
            module,
            ptr::null(),
        );
        if hwnd.is_null() {
            return false;
        }
        let strip = px(hwnd, STRIP);
        let (mut x, mut y, mut width) = (0, 0, px(hwnd, 460));
        let mut known = false;
        if let Some(p) = place {
            (x, y, width) = (p.x, p.y, p.width.clamp(px(hwnd, 280), px(hwnd, 1400)));
            let r = RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + tall(width, strip),
            };
            // O monitor onde ela ficou pode não existir mais.
            known = !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null();
        }
        if !known {
            x = screen.right - width - px(hwnd, 18);
            y = screen.bottom - tall(width, strip) - px(hwnd, 18);
        }
        let round = 2u32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&round as *const u32).cast(),
            4,
        );
        MINI.with(|m| {
            m.replace(Some(Mini {
                hwnd,
                surface,
                title: title.into(),
                paused: false,
                part: 0.,
                next,
                hot: -1,
                down: -1,
            }))
        });
        // Desligada, a superfície deixa os cliques passarem para esta janela.
        EnableWindow(surface, 0);
        if SetParent(surface, hwnd).is_null() {
            EnableWindow(surface, 1);
            close_window();
            return false;
        }
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            tall(width, strip),
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        arrange(hwnd);
        ShowWindow(surface, SW_SHOWNA);
    }
    true
}
pub fn is_open() -> bool {
    MINI.with(|m| m.borrow().is_some())
}
pub fn place() -> Option<Place> {
    let h = MINI.with(|m| m.borrow().as_ref().map(|m| m.hwnd))?;
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(h, &mut r);
    }
    Some(Place {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
        maximized: false,
    })
}
/// Devolve a superfície para a janela principal e fecha a pequena.
pub fn close(parent: HWND) {
    if let Some(surface) = MINI.with(|m| m.borrow().as_ref().map(|m| m.surface)) {
        unsafe {
            ShowWindow(surface, SW_HIDE);
            SetParent(surface, parent);
            EnableWindow(surface, 1);
        }
    }
    close_window();
}
fn close_window() {
    if let Some(m) = MINI.with(|m| m.take()) {
        unsafe {
            DestroyWindow(m.hwnd);
        }
    }
}
pub fn update(paused: bool, part: f32) {
    let changed = MINI.with(|m| {
        let mut m = m.borrow_mut();
        let m = m.as_mut()?;
        let old = (m.part * 1000.) as i32;
        let same = m.paused == paused && old == (part * 1000.) as i32;
        (m.paused, m.part) = (paused, part);
        (!same).then_some(m.hwnd)
    });
    if let Some(h) = changed {
        redraw(h);
    }
}
fn redraw(h: HWND) {
    let (w, height) = size(h);
    let r = RECT {
        left: 0,
        top: height - px(h, STRIP),
        right: w,
        bottom: height,
    };
    unsafe {
        InvalidateRect(h, &r, 0);
    }
}
fn arrange(h: HWND) {
    let surface = MINI.with(|m| m.borrow().as_ref().map(|m| m.surface));
    let (w, height) = size(h);
    if let Some(s) = surface {
        unsafe {
            SetWindowPos(
                s,
                ptr::null_mut(),
                0,
                0,
                w.max(1),
                (height - px(h, STRIP)).max(1),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
    unsafe {
        InvalidateRect(h, ptr::null(), 0);
    }
}
fn paint(h: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        let (w, height) = size(h);
        let strip = px(h, STRIP);
        let back = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, w, strip);
        let old = SelectObject(back, bitmap);
        let fill = |r: RECT, c: u32| {
            let b = CreateSolidBrush(c);
            FillRect(back, &r, b);
            DeleteObject(b);
        };
        let area = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        fill(area(0, 0, w, strip), rgb(12, 14, 16));
        SetBkMode(back, TRANSPARENT as _);
        let font = |name: *const u16, points: i32, weight: i32| {
            CreateFontW(
                -px(h, points),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                OUT_DEFAULT_PRECIS as _,
                CLIP_DEFAULT_PRECIS as _,
                CLEARTYPE_QUALITY as _,
                0,
                name,
            )
        };
        let symbols = font(w!("Segoe MDL2 Assets"), 15, 400);
        let words = font(w!("Segoe UI"), 13, 600);
        MINI.with(|m| {
            let m = m.borrow();
            let Some(m) = m.as_ref() else { return };
            fill(area(0, 0, w, px(h, 3)), rgb(42, 39, 34));
            fill(
                area(0, 0, (w as f32 * m.part.clamp(0., 1.)) as i32, px(h, 3)),
                rgb(87, 199, 182),
            );
            for (i, (b, x)) in buttons(w, strip, m.next).into_iter().enumerate() {
                let hot = m.hot == i as i32;
                if hot {
                    fill(
                        area(x, px(h, 3), x + strip, strip),
                        if b == Button::Close {
                            rgb(211, 34, 44)
                        } else {
                            rgb(43, 42, 34)
                        },
                    );
                }
                SelectObject(back, symbols);
                SetTextColor(
                    back,
                    if b == Button::Pause || (hot && b != Button::Close) {
                        rgb(244, 208, 63)
                    } else {
                        rgb(239, 228, 207)
                    },
                );
                let glyph = match b {
                    Button::Pause if m.paused => 0xe768u16,
                    Button::Pause => 0xe769,
                    Button::Next => 0xe893,
                    Button::Dock => 0xe73f,
                    Button::Close => 0xe8bb,
                };
                let mut r = area(x, px(h, 3), x + strip, strip);
                DrawTextW(
                    back,
                    &glyph,
                    1,
                    &mut r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
            SelectObject(back, words);
            SetTextColor(back, rgb(239, 228, 207));
            let left = strip * if m.next { 2 } else { 1 } + px(h, 6);
            let mut r = area(left, px(h, 3), w - 2 * strip - px(h, 6), strip);
            let text: Vec<u16> = m.title.encode_utf16().collect();
            DrawTextW(
                back,
                text.as_ptr(),
                text.len() as i32,
                &mut r,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        });
        BitBlt(dc, 0, height - strip, w, strip, back, 0, 0, SRCCOPY);
        // Preto atrás do vídeo enquanto a superfície muda de tamanho.
        let black = area(0, 0, w, height - strip);
        FillRect(dc, &black, GetStockObject(BLACK_BRUSH) as _);
        SelectObject(back, old);
        for o in [bitmap as HGDIOBJ, symbols as _, words as _] {
            DeleteObject(o);
        }
        DeleteDC(back);
        EndPaint(h, &ps);
    }
}
fn press(b: Button) {
    match b {
        Button::Pause => post(Event::Control("pause".into(), 0.)),
        Button::Next => post(Event::Control("next".into(), 0.)),
        Button::Dock => post(Event::Control("dock".into(), 0.)),
        Button::Close => post(Event::Control("back".into(), 0.)),
    }
}
fn point(lp: LPARAM) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}
fn index(h: HWND, x: i32, y: i32) -> i32 {
    let next = MINI.with(|m| m.borrow().as_ref().is_some_and(|m| m.next));
    hit(h, x, y)
        .and_then(|b| {
            buttons(size(h).0, px(h, STRIP), next)
                .iter()
                .position(|(c, _)| *c == b)
        })
        .map_or(-1, |i| i as i32)
}
unsafe extern "system" fn mini_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: o Windows chama isto no fio da interface, com parâmetros válidos para esta janela.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => return 0,
            WM_NCACTIVATE => return 1,
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                paint(h);
                return 0;
            }
            WM_SIZE => arrange(h),
            WM_GETMINMAXINFO => {
                let info = &mut *(lp as *mut MINMAXINFO);
                let w = px(h, 280);
                info.ptMinTrackSize = POINT {
                    x: w,
                    y: tall(w, px(h, STRIP)),
                };
                return 0;
            }
            WM_SIZING => {
                let r = &mut *(lp as *mut RECT);
                let strip = px(h, STRIP);
                let edge = wp as u32;
                if matches!(edge, WMSZ_TOP | WMSZ_BOTTOM) {
                    r.right = r.left + ((r.bottom - r.top - strip) as f32 * RATIO) as i32;
                } else {
                    let height = tall(r.right - r.left, strip);
                    if matches!(edge, WMSZ_TOPLEFT | WMSZ_TOPRIGHT) {
                        r.top = r.bottom - height;
                    } else {
                        r.bottom = r.top + height;
                    }
                }
                return 1;
            }
            WM_NCHITTEST => {
                let (x, y) = point(lp);
                let mut p = POINT { x, y };
                ScreenToClient(h, &mut p);
                let (w, height) = size(h);
                if let Some(code) = crate::frame::border(p.x, p.y, w, height, px(h, 6)) {
                    return code as _;
                }
                return if hit(h, p.x, p.y).is_some() {
                    HTCLIENT
                } else {
                    HTCAPTION
                } as _;
            }
            WM_NCLBUTTONDBLCLK => {
                press(Button::Dock);
                return 0;
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => {
                let (x, y) = point(lp);
                let at = index(h, x, y);
                let fire = MINI.with(|m| {
                    let mut m = m.borrow_mut();
                    let m = m.as_mut()?;
                    let moved = m.hot != at;
                    m.hot = at;
                    if moved {
                        redraw(h);
                    }
                    match msg {
                        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => m.down = at,
                        WM_LBUTTONUP => {
                            let same = at >= 0 && m.down == at;
                            m.down = -1;
                            return same.then_some(());
                        }
                        _ => (),
                    }
                    None
                });
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                if fire.is_some()
                    && let Some(b) = hit(h, x, y)
                {
                    press(b);
                }
                return 0;
            }
            WM_MOUSELEAVE => {
                MINI.with(|m| {
                    if let Some(m) = m.borrow_mut().as_mut() {
                        m.hot = -1;
                    }
                });
                redraw(h);
                return 0;
            }
            WM_MOUSEWHEEL => {
                let up = (wp >> 16) as i16 > 0;
                post(Event::Control(
                    if up { "louder" } else { "quieter" }.into(),
                    0.,
                ));
                return 0;
            }
            WM_KEYDOWN => {
                let action = match wp as u16 {
                    VK_SPACE => "pause",
                    VK_LEFT => "rewind",
                    VK_RIGHT => "forward",
                    VK_UP => "louder",
                    VK_DOWN => "quieter",
                    0x4d => "mute",
                    VK_RETURN | VK_ESCAPE | 0x49 => "dock",
                    _ => "",
                };
                if !action.is_empty() {
                    post(Event::Control(action.into(), 0.));
                }
                return 0;
            }
            WM_APPCOMMAND => {
                if crate::frame::media_key(lp) {
                    return 1;
                }
            }
            WM_CLOSE => {
                press(Button::Close);
                return 0;
            }
            _ => (),
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strip_buttons_do_not_overlap() {
        for (width, next) in [(280, true), (280, false), (900, true)] {
            let list = buttons(width, 40, next);
            assert_eq!(list.len(), if next { 4 } else { 3 });
            assert!(list.windows(2).all(|p| p[0].1 + 40 <= p[1].1));
            assert_eq!(list.last().unwrap().1 + 40, width);
        }
        assert_eq!(tall(480, 40), 310);
    }
}
