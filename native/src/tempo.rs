//! O que qualquer player informa à interface.
#[derive(Default)]
pub struct Status {
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f32,
    pub muted: bool,
    pub buffering: bool,
}

/// Uma faixa de áudio ou de legenda, como o MPV descreve.
#[derive(Clone, Default, Debug, serde::Deserialize)]
#[serde(default)]
#[cfg_attr(not(win), allow(dead_code))]
pub struct Track {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub lang: String,
    pub title: String,
    pub codec: String,
    pub selected: bool,
    pub external: bool,
    #[serde(rename = "demux-channel-count")]
    pub channels: u32,
}
/// Nome do idioma em português, ou o próprio código.
pub fn tongue(code: &str) -> String {
    let code = code.to_lowercase();
    match code.as_str() {
        "pt-br" | "pob" | "pb" | "ptbr" => "Português (Brasil)",
        "pt" | "por" | "pt-pt" => "Português",
        "en" | "eng" | "en-us" | "en-gb" => "Inglês",
        "es" | "spa" | "es-es" => "Espanhol",
        "es-419" | "lat" | "es-mx" => "Espanhol latino",
        "ja" | "jpn" | "jp" => "Japonês",
        "fr" | "fre" | "fra" => "Francês",
        "de" | "ger" | "deu" => "Alemão",
        "it" | "ita" => "Italiano",
        "ko" | "kor" => "Coreano",
        "zh" | "chi" | "zho" => "Chinês",
        "ru" | "rus" => "Russo",
        "" | "und" => "Idioma não informado",
        other => return other.to_uppercase(),
    }
    .into()
}

pub fn clock(seconds: f64) -> String {
    let s = seconds as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_time() {
        assert_eq!(clock(0.), "0:00");
        assert_eq!(clock(61.3), "1:01");
        assert_eq!(clock(7385.), "2:03:05");
    }
}
