//! Preferências da pessoa. Um arquivo antigo ou incompleto recebe os valores padrão.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Lugar de uma janela na tela, em pixels físicos.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub maximized: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// O X guarda o aplicativo na bandeja em vez de encerrar.
    pub tray: bool,
    /// Já avisou uma vez que ele continua lá.
    pub told: bool,
    pub notify: bool,
    /// Procura episódios novos das séries da lista.
    pub episodes: bool,
    pub autoplay: bool,
    /// Idiomas preferidos. Vazio usa o que o arquivo marcar.
    pub audio: String,
    pub subs: String,
    pub sub_size: i32,
    pub sub_pos: i32,
    /// Segundos das setas e dos botões de voltar e avançar.
    pub jump: i32,
    /// Deixa o volume passar de 100%.
    pub boost: bool,
    pub folder: Option<PathBuf>,
    /// Retoma a fila de downloads ao abrir.
    pub resume: bool,
    /// Guarda a legenda em português ao lado do vídeo baixado.
    pub keep_subs: bool,
    /// Tamanho da interface, em porcentagem.
    pub zoom: i32,
    pub calm: bool,
    pub pad: bool,
    /// Não guarda o que foi visto nem buscado.
    pub private: bool,
    /// País do ranking de mais populares.
    pub country: String,
    /// Vibração do celular: 0 desligada, 1 leve, 2 normal.
    pub haptics: i32,
    /// Sacudir sorteia um título e, no filme, adia a hora de dormir.
    pub shake: bool,
    /// A capa do destaque acompanha a inclinação.
    pub tilt: bool,
    /// Virar a tela para baixo pausa o filme.
    pub flip: bool,
    /// Downloads esperam uma rede sem cobrança por dados.
    pub wifi_only: bool,
    /// Pede a digital ou a senha do aparelho para entrar.
    pub lock: bool,
    pub window: Option<Place>,
    pub mini: Option<Place>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            tray: true,
            told: false,
            notify: true,
            episodes: true,
            autoplay: true,
            audio: String::new(),
            subs: "pt".into(),
            sub_size: 100,
            sub_pos: 100,
            jump: 10,
            boost: false,
            folder: None,
            resume: true,
            keep_subs: true,
            zoom: 100,
            calm: false,
            pad: true,
            private: false,
            country: "BR".into(),
            haptics: 2,
            shake: true,
            tilt: true,
            flip: true,
            wifi_only: true,
            lock: false,
            window: None,
            mini: None,
        }
    }
}
/// O que cada linha da tela de ajustes muda.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Tray,
    Autostart,
    Notify,
    Episodes,
    Autoplay,
    Audio,
    Subs,
    SubSize,
    SubPos,
    Jump,
    Boost,
    Folder,
    Resume,
    KeepSubs,
    Zoom,
    Calm,
    Sound,
    Pad,
    Private,
    Links,
    Export,
    Import,
    Forget,
    Covers,
    Haptics,
    Shake,
    Tilt,
    Flip,
    WifiOnly,
    Lock,
    Widget,
    Tile,
    Keys,
    About,
}
pub const LANGUAGES: [(&str, &str); 5] = [
    ("", "Do arquivo"),
    ("pt", "Português"),
    ("en", "Inglês"),
    ("es", "Espanhol"),
    ("ja", "Japonês"),
];
/// Os códigos que arquivos e addons usam para o mesmo idioma.
pub fn codes(language: &str) -> &str {
    match language {
        "pt" => "pt-BR,pob,pb,pt,por",
        "en" => "en,eng",
        "es" => "es,spa,es-419,lat",
        "ja" => "ja,jpn",
        other => other,
    }
}
pub fn language(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("Desligada", |(_, name)| name)
}
/// A opção seguinte de uma lista, voltando ao começo.
pub fn after<T: PartialEq + Copy>(list: &[T], now: T) -> T {
    let i = list.iter().position(|x| *x == now).map_or(0, |i| i + 1);
    list[i % list.len()]
}
impl Prefs {
    /// Passa para a próxima opção. Falso quando a linha não guarda uma preferência.
    pub fn turn(&mut self, key: Key) -> bool {
        match key {
            Key::Tray => self.tray ^= true,
            Key::Notify => self.notify ^= true,
            Key::Episodes => self.episodes ^= true,
            Key::Autoplay => self.autoplay ^= true,
            Key::Boost => self.boost ^= true,
            Key::Resume => self.resume ^= true,
            Key::KeepSubs => self.keep_subs ^= true,
            Key::Calm => self.calm ^= true,
            Key::Pad => self.pad ^= true,
            Key::Private => self.private ^= true,
            Key::Haptics => self.haptics = after(&[2, 1, 0], self.haptics),
            Key::Shake => self.shake ^= true,
            Key::Tilt => self.tilt ^= true,
            Key::Flip => self.flip ^= true,
            Key::WifiOnly => self.wifi_only ^= true,
            Key::Lock => self.lock ^= true,
            Key::Audio => {
                let list = LANGUAGES.map(|l| l.0);
                self.audio = after(&list, &*self.audio).into();
            }
            Key::Subs => {
                self.subs = after(&["", "pt", "en", "es", "ja", "no"], &*self.subs).into();
            }
            Key::SubSize => self.sub_size = after(&[80, 100, 125, 150, 180], self.sub_size),
            Key::SubPos => self.sub_pos = after(&[100, 95, 90, 80], self.sub_pos),
            Key::Jump => self.jump = after(&[5, 10, 15, 30], self.jump),
            Key::Zoom => self.zoom = after(&[90, 100, 115, 130, 150], self.zoom),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_files_get_the_defaults() {
        let p: Prefs = serde_json::from_str(r#"{"tray":false}"#).unwrap();
        assert!(!p.tray && p.notify && p.autoplay);
        assert_eq!((p.sub_size, p.subs.as_str()), (100, "pt"));
    }
    #[test]
    fn options_come_back_to_the_start() {
        let mut p = Prefs::default();
        for _ in 0..4 {
            assert!(p.turn(Key::Jump));
        }
        assert_eq!(p.jump, 10);
        for _ in 0..6 {
            p.turn(Key::Subs);
        }
        assert_eq!(p.subs, "pt");
        // Um valor desconhecido volta para a primeira opção.
        p.zoom = 7;
        p.turn(Key::Zoom);
        assert_eq!(p.zoom, 90);
        assert!(!p.turn(Key::About));
        assert_eq!(language("no"), "Desligada");
    }
}
