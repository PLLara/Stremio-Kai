//! O que o sistema oferece fora da janela. No Android parte disso vem do próprio aparelho, e nos
//! computadores com Linux vem dos serviços do ambiente, pelo D-Bus.
#[cfg(target_os = "android")]
#[path = "sistema_android.rs"]
mod parte;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod parte;
#[cfg(not(any(target_os = "android", target_os = "linux")))]
#[path = "sistema_vazio.rs"]
mod parte;
pub use parte::*;

#[cfg(mesa)]
mod janela {
    use crate::{ajustes::Place, frame::with_window};
    use slint::winit_030::winit::dpi::{PhysicalPosition, PhysicalSize};

    pub fn hide() {
        with_window(|w| w.set_visible(false));
    }
    pub fn show() {
        with_window(|w| {
            w.set_visible(true);
            w.set_minimized(false);
            w.focus_window();
        });
        crate::frame::redraw();
    }
    thread_local! {
        /// O último tamanho fora da tela toda, para onde a janela volta ao restaurar.
        static NORMAL: std::cell::Cell<Option<Place>> = const { std::cell::Cell::new(None) };
    }
    /// A janela principal. No Windows é um número do sistema, e aqui só existe uma.
    pub struct Main;
    pub fn window() -> Main {
        Main
    }
    pub fn place(_: Main) -> Option<Place> {
        let now = with_window(|w| {
            let at = w.outer_position().unwrap_or_default();
            let size = w.inner_size();
            Place {
                x: at.x,
                y: at.y,
                width: size.width as i32,
                height: size.height as i32,
                maximized: w.is_maximized(),
            }
        })?;
        if !now.maximized {
            NORMAL.with(|n| n.set(Some(now)));
            return Some(now);
        }
        Some(NORMAL.with(|n| n.get()).map_or(now, |n| Place {
            maximized: true,
            ..n
        }))
    }
    pub fn put(_: Main, place: Place) {
        if place.width < 200 || place.height < 120 {
            return;
        }
        with_window(|w| {
            // O monitor de antes pode não existir mais.
            let known = w.available_monitors().any(|m| {
                let (at, size) = (m.position(), m.size());
                place.x + place.width / 2 > at.x
                    && place.x + place.width / 2 < at.x + size.width as i32
                    && place.y >= at.y - 20
                    && place.y < at.y + size.height as i32
            });
            let _ =
                w.request_inner_size(PhysicalSize::new(place.width as u32, place.height as u32));
            if known {
                w.set_outer_position(PhysicalPosition::new(place.x, place.y));
            }
            if place.maximized {
                w.set_maximized(true);
            }
        });
        NORMAL.with(|n| n.set(Some(place)));
    }
}
#[cfg(mesa)]
pub use janela::*;
