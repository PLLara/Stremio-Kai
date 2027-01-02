//! A moldura fora do Windows. Num computador o aplicativo desenha a própria barra de título e pede ao
//! sistema para mover e esticar a janela. No Android não há moldura.
#[cfg(target_os = "android")]
mod parte {
    use crate::App;
    pub fn focused() -> bool {
        true
    }
    pub fn attach_when_ready(_: slint::Weak<App>, _: u8) {
        crate::post(crate::Event::Attached);
    }
    pub fn fatal(text: &str) {
        eprintln!("{text}");
    }
}
#[cfg(not(target_os = "android"))]
#[path = "frame_mesa.rs"]
mod parte;
pub use parte::*;

pub fn animations_enabled() -> bool {
    true
}
