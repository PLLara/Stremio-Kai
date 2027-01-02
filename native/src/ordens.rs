//! O que qualquer MPV entende, seja o processo à parte do Windows ou o embutido dos outros sistemas.
use crate::{
    Event, Status,
    ajustes::{self, Prefs},
    post,
    tempo::Track,
};
use serde_json::{Value, json};
use std::{
    fs::File,
    hash::{BuildHasher, RandomState},
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Erros do MPV que a pessoa precisa ver.
pub const FAILURES: [&str; 2] = [
    "O player não conseguiu ler esta legenda.",
    "Não foi possível salvar a imagem.",
];
/// Opções que dependem das preferências.
pub fn setup(volume: f32, prefs: &Prefs, tracks: &(String, String)) -> Vec<(&'static str, String)> {
    let order = |kept: &str, liked: &str| {
        [kept, ajustes::codes(liked)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut out = vec![
        ("volume", volume.to_string()),
        ("volume-max", if prefs.boost { "150" } else { "100" }.into()),
        ("sub-scale", (f64::from(prefs.sub_size) / 100.).to_string()),
        ("sub-pos", prefs.sub_pos.to_string()),
    ];
    let audio = order(&tracks.0, &prefs.audio);
    if !audio.is_empty() {
        out.push(("alang", audio.to_string()));
    }
    // A escolha feita nesta série vale mais que a preferência geral.
    let off = if tracks.1.is_empty() {
        prefs.subs == "no"
    } else {
        tracks.1 == "no"
    };
    if off {
        out.push(("sid", "no".into()));
    } else {
        let subs = order(&tracks.1, if prefs.subs == "no" { "" } else { &prefs.subs });
        if !subs.is_empty() {
            out.push(("slang", subs.to_string()));
            out.push(("subs-with-matching-audio", "forced".into()));
        }
    }
    out
}

pub fn subtitle(path: &Path, label: &str, lang: &str) -> Value {
    json!(["osd-msg", "sub-add", path, "select", label, lang])
}

/// Ordens para o MPV. `set` só aceita texto, e quem recebe número é `set_property`.
pub fn command(action: &str, value: f32) -> Option<Value> {
    Some(match action {
        "back" => json!(["quit"]),
        "pause" => json!(["cycle", "pause"]),
        "mute" => json!(["cycle", "mute"]),
        "louder" => json!(["osd-msg", "add", "volume", 5]),
        "quieter" => json!(["osd-msg", "add", "volume", -5]),
        "volume" => json!(["set_property", "volume", value.clamp(0., 150.)]),
        "seek" => json!(["seek", value.clamp(0., 1.) * 100., "absolute-percent+exact"]),
        "forward" => json!([
            "seek",
            if value > 0. { value } else { 10. },
            "relative+exact"
        ]),
        "rewind" => json!([
            "seek",
            if value > 0. { -value } else { -10. },
            "relative+exact"
        ]),
        "cycle-audio" => json!(["osd-msg", "cycle", "audio"]),
        "cycle-sub" => json!(["osd-msg", "cycle", "sub"]),
        "skip" => json!(["add", "chapter", 1]),
        "frame" => json!(["frame-step"]),
        "stats" => json!(["script-binding", "stats/display-stats-toggle"]),
        _ => return None,
    })
}

/// Número do pedido. Zero é para quem não precisa saber se deu errado.
pub fn ticket(failure: Option<&'static str>) -> usize {
    failure
        .and_then(|f| FAILURES.iter().position(|x| *x == f))
        .map_or(0, |i| i + 1)
}
/// O MPV recusou o pedido com este número.
pub fn refused(id: u64) {
    if let Some(text) = FAILURES.get((id as usize).wrapping_sub(1)) {
        post(Event::Refused(text));
    }
}
/// Guarda a legenda baixada num arquivo que o MPV consiga abrir.
pub fn subtitle_file(data: &[u8]) -> io::Result<PathBuf> {
    let extension = if data.windows(9).any(|w| w == b"Dialogue:") {
        "ass"
    } else if data.starts_with(b"WEBVTT") {
        "vtt"
    } else {
        "srt"
    };
    let path = std::env::temp_dir().join(format!(
        "kai-{:016x}.{extension}",
        RandomState::new().hash_one(data.len())
    ));
    File::create_new(&path)?.write_all(data)?;
    Ok(path)
}
/// Um aviso do player.lua. Verdadeiro quando o vídeo está passando.
pub fn message(a: &[&str]) -> bool {
    let text = |i: usize| a.get(i).copied().unwrap_or_default();
    if text(0) != "kai-player" || text(1).is_empty() {
        return false;
    }
    let action = text(1);
    if action == "finished" || action == "dropped" {
        post(Event::Finished(action == "finished"));
    } else if action == "tracks" {
        post(Event::Tracks(
            serde_json::from_str::<Vec<Track>>(text(2)).unwrap_or_default(),
        ));
    } else if action == "chapters" {
        let list: Vec<Value> = serde_json::from_str(text(2)).unwrap_or_default();
        post(Event::Chapters(
            list.iter()
                .map(|c| {
                    (
                        c["time"].as_f64().unwrap_or_default(),
                        c["title"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect(),
        ));
    } else if action == "network" {
        post(Event::Network(
            serde_json::from_str(text(2)).unwrap_or_default(),
        ));
    } else if action == "status" {
        let number = |i: usize| {
            text(i)
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .unwrap_or_default()
        };
        post(Event::Playback(Status {
            position: number(2),
            duration: number(3),
            paused: text(4) == "yes",
            volume: number(5) as f32,
            muted: text(6) == "yes",
            buffering: text(7) == "yes",
        }));
        return true;
    } else {
        post(Event::Control(action.into(), 0.));
    }
    false
}
