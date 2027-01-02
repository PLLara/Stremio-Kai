//! A gaveta ao lado do filme: faixas de áudio, legendas e ajustes do vídeo.
use crate::{
    Event, State, Waited, addons, catalog, post, sistema,
    tempo::{Track, tongue},
    ui::SideRow,
};
use serde_json::json;
use slint::{ModelRc, VecModel};
use std::{
    thread,
    time::{Duration, Instant},
};
use stremio_core::types::resource::Subtitles;

#[derive(Clone, Copy, PartialEq)]
pub enum Tune {
    Speed,
    SubDelay,
    SubSize,
    SubPos,
    AudioDelay,
    Picture,
    Night,
    Sleep,
    Decoder,
}
/// O que cada linha faz.
pub enum Act {
    Audio(Track),
    Sub(Option<Track>),
    Online(Box<Subtitles>),
    Step(Tune),
    Do(&'static str),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Sleep {
    Off,
    At(Instant, u32),
    End,
}
/// Vale para o vídeo aberto. O que é permanente fica em `Prefs`.
pub struct Tuning {
    pub speed: f64,
    pub sub_delay: f64,
    pub sub_size: i32,
    pub sub_pos: i32,
    pub audio_delay: f64,
    pub picture: usize,
    pub night: bool,
    pub software: bool,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            speed: 1.,
            sub_delay: 0.,
            sub_size: 100,
            sub_pos: 100,
            audio_delay: 0.,
            picture: 0,
            night: false,
            software: false,
        }
    }
}
const SPEEDS: [f64; 9] = [0.5, 0.75, 0.9, 1., 1.1, 1.25, 1.5, 1.75, 2.];
const PICTURES: [(&str, f64, &str); 5] = [
    ("Original", 0., "no"),
    ("Preencher", 1., "no"),
    ("16:9", 0., "16:9"),
    ("4:3", 0., "4:3"),
    ("21:9", 0., "21:9"),
];
const SLEEPS: [u32; 5] = [0, 15, 30, 45, 60];

pub fn faster(now: f64, step: i32) -> f64 {
    let i = SPEEDS
        .iter()
        .position(|s| (*s - now).abs() < 0.01)
        .unwrap_or(3) as i32;
    SPEEDS[(i + step).clamp(0, SPEEDS.len() as i32 - 1) as usize]
}
fn number(n: f64) -> String {
    format!("{n:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn row(head: &str, label: String, value: String, kind: i32, picked: bool) -> SideRow {
    SideRow {
        head: head.into(),
        label: label.as_str().into(),
        value: value.as_str().into(),
        kind,
        picked,
    }
}
fn describe(t: &Track) -> (String, String) {
    let name = tongue(&t.lang);
    let title = t.title.trim();
    (
        if title.is_empty() || title.eq_ignore_ascii_case(&name) {
            name
        } else {
            format!("{name} · {title}")
        },
        match (t.kind.as_str(), t.channels) {
            ("audio", 6) => format!("{} 5.1", t.codec.to_uppercase()),
            ("audio", 8) => format!("{} 7.1", t.codec.to_uppercase()),
            ("audio", _) => t.codec.to_uppercase(),
            _ if t.external => "baixada".into(),
            _ => "do arquivo".into(),
        },
    )
}

impl State {
    /// Abre, troca ou fecha. `-1` sempre fecha.
    pub fn side(&mut self, which: i32) {
        let now = self.app.get_side();
        let next = if which == now || which < 0 { 0 } else { which };
        self.app.set_side(next);
        self.fill_side();
        if next > 0 {
            self.app.set_controls_visible(true);
            if next == 2 && !self.online_asked {
                self.ask_subtitles();
            }
        } else {
            self.app.invoke_hold_focus();
        }
        if let Some(p) = &self.player {
            p.relayout(&self.app);
        }
    }
    fn ask_subtitles(&mut self) {
        let Some(p) = &self.player else { return };
        self.online_asked = true;
        let list = addons::usable(&self.descriptors());
        let entry = p.video.entry.clone();
        let film = self.film;
        thread::spawn(move || {
            let subs = addons::subtitles(&entry, &list);
            post(Event::Online(film, subs));
        });
    }
    pub fn fill_side(&mut self) {
        let mut rows = vec![];
        let mut acts = vec![];
        let mut add = |r: SideRow, a: Act| {
            rows.push(r);
            acts.push(a);
        };
        let t = &self.tuning;
        match self.app.get_side() {
            1 => {
                for (i, track) in self.tracks.iter().filter(|t| t.kind == "audio").enumerate() {
                    let (name, more) = describe(track);
                    add(
                        row(
                            if i == 0 { "Faixas" } else { "" },
                            name,
                            more,
                            0,
                            track.selected,
                        ),
                        Act::Audio(track.clone()),
                    );
                }
                if self.tracks.iter().all(|t| t.kind != "audio") {
                    add(
                        row("", "Este vídeo não tem som".into(), String::new(), 2, false),
                        Act::Do(""),
                    );
                }
                add(
                    row(
                        "Som",
                        "Atraso".into(),
                        format!("{} s", number(t.audio_delay)),
                        1,
                        false,
                    ),
                    Act::Step(Tune::AudioDelay),
                );
                add(
                    row(
                        "",
                        "Modo noturno: iguala os volumes".into(),
                        String::new(),
                        0,
                        t.night,
                    ),
                    Act::Step(Tune::Night),
                );
            }
            2 => {
                let on = self.tracks.iter().any(|t| t.kind == "sub" && t.selected);
                add(
                    row("Neste vídeo", "Desligada".into(), String::new(), 0, !on),
                    Act::Sub(None),
                );
                for track in self.tracks.iter().filter(|t| t.kind == "sub") {
                    let (name, more) = describe(track);
                    add(
                        row("", name, more, 0, track.selected),
                        Act::Sub(Some(track.clone())),
                    );
                }
                add(
                    row("", "Abrir do computador…".into(), String::new(), 2, false),
                    Act::Do("sub-file"),
                );
                add(
                    row(
                        "Aparência",
                        "Atraso".into(),
                        format!("{} s", number(t.sub_delay)),
                        1,
                        false,
                    ),
                    Act::Step(Tune::SubDelay),
                );
                add(
                    row("", "Tamanho".into(), format!("{}%", t.sub_size), 1, false),
                    Act::Step(Tune::SubSize),
                );
                add(
                    row(
                        "",
                        "Altura".into(),
                        format!("{}%", 100 - t.sub_pos),
                        1,
                        false,
                    ),
                    Act::Step(Tune::SubPos),
                );
                if self.online.is_empty() {
                    let text = if self.online_done {
                        "Nenhum addon achou legenda"
                    } else {
                        "Procurando nos addons…"
                    };
                    add(
                        row("Dos addons", text.into(), String::new(), 2, false),
                        Act::Do(""),
                    );
                }
                for (i, s) in self.online.iter().enumerate() {
                    add(
                        row(
                            if i == 0 { "Dos addons" } else { "" },
                            tongue(&s.lang),
                            s.label
                                .clone()
                                .unwrap_or_else(|| s.id.clone())
                                .chars()
                                .take(26)
                                .collect(),
                            0,
                            self.online_now.as_deref() == Some(s.url.as_str()),
                        ),
                        Act::Online(Box::new(s.clone())),
                    );
                }
            }
            3 => {
                add(
                    row(
                        "Vídeo",
                        "Velocidade".into(),
                        format!("{}×", number(t.speed)),
                        1,
                        false,
                    ),
                    Act::Step(Tune::Speed),
                );
                add(
                    row("", "Imagem".into(), PICTURES[t.picture].0.into(), 1, false),
                    Act::Step(Tune::Picture),
                );
                add(
                    row(
                        "",
                        "Usar a placa de vídeo".into(),
                        String::new(),
                        0,
                        !t.software,
                    ),
                    Act::Step(Tune::Decoder),
                );
                let sleep = match self.sleep {
                    Sleep::Off => "Não".into(),
                    Sleep::At(_, m) => format!("{m} min"),
                    Sleep::End => "No fim".into(),
                };
                add(
                    row("Hora de dormir", "Parar o vídeo".into(), sleep, 1, false),
                    Act::Step(Tune::Sleep),
                );
                if self.previous.is_some() {
                    add(
                        row("Mais", "Episódio anterior".into(), "B".into(), 2, false),
                        Act::Do("previous"),
                    );
                }
                if self.next.is_some() {
                    add(
                        row(
                            if self.previous.is_none() { "Mais" } else { "" },
                            "Próximo episódio".into(),
                            "N".into(),
                            2,
                            false,
                        ),
                        Act::Do("next"),
                    );
                }
                let head = if self.previous.is_none() && self.next.is_none() {
                    "Mais"
                } else {
                    ""
                };
                add(
                    row(head, "Trocar de fonte".into(), String::new(), 2, false),
                    Act::Do("sources"),
                );
                add(
                    row("", "Faixas de áudio".into(), "A".into(), 2, false),
                    Act::Do("audio"),
                );
                add(
                    row("", "Salvar esta imagem".into(), "S".into(), 2, false),
                    Act::Do("shot"),
                );
                add(
                    row("", "Informações do vídeo".into(), "Tab".into(), 2, false),
                    Act::Do("stats"),
                );
                for (i, (at, name)) in self.chapters.iter().enumerate() {
                    add(
                        row(
                            if i == 0 { "Capítulos" } else { "" },
                            if name.is_empty() {
                                format!("Capítulo {}", i + 1)
                            } else {
                                name.clone()
                            },
                            crate::clock(*at),
                            2,
                            false,
                        ),
                        Act::Do("chapter"),
                    );
                }
            }
            _ => (),
        }
        // Mesmas linhas: troca no lugar, para o foco ficar onde está.
        use slint::Model;
        let model = self.app.get_side_rows();
        if model.row_count() == rows.len() && !rows.is_empty() {
            for (i, r) in rows.into_iter().enumerate() {
                if model.row_data(i).as_ref() != Some(&r) {
                    model.set_row_data(i, r);
                }
            }
        } else {
            self.app.set_side_rows(ModelRc::new(VecModel::from(rows)));
        }
        self.side_acts = acts;
    }
    pub fn act_side(&mut self, i: usize, way: i32) {
        let Some(act) = self.side_acts.get(i) else {
            return;
        };
        let keep = |s: &mut State, audio: Option<String>, sub: Option<String>| {
            let Some(p) = &s.player else { return };
            let e = &p.video.entry;
            // Num episódio, a escolha vale para a série toda.
            if e.season.is_some() && !e.id.is_empty() {
                let old = s.lib.tracks.entry(e.id.clone()).or_default();
                if let Some(a) = audio {
                    old.0 = a;
                }
                if let Some(t) = sub {
                    old.1 = t;
                }
            }
        };
        match act {
            Act::Audio(t) => {
                let (id, lang) = (t.id, t.lang.clone());
                self.order(json!(["set_property", "aid", id]));
                keep(self, Some(lang), None);
            }
            Act::Sub(t) => {
                let t = t.clone();
                self.online_now = None;
                match &t {
                    Some(t) => self.order(json!(["set_property", "sid", t.id])),
                    None => self.order(json!(["set", "sid", "no"])),
                }
                keep(self, None, Some(t.map_or("no".into(), |t| t.lang)));
                self.fill_side();
            }
            Act::Online(s) => {
                let s = s.clone();
                self.online_now = Some(s.url.to_string());
                self.tell("Carregando legenda…");
                let film = self.film;
                thread::spawn(move || {
                    let data = catalog::get(s.url.as_str(), 6_000_000).and_then(|data| {
                        if data.windows(3).any(|w| w == b"-->")
                            || data.windows(9).any(|w| w == b"Dialogue:")
                        {
                            Ok((data, s.lang, s.label.unwrap_or(s.id)))
                        } else {
                            Err("Formato de legenda incompatível.".into())
                        }
                    });
                    post(Event::SubData(film, data));
                });
                self.fill_side();
            }
            Act::Step(t) => self.tune(*t, way),
            Act::Do("chapter") => {
                let first = self
                    .side_acts
                    .iter()
                    .position(|a| matches!(a, Act::Do("chapter")))
                    .unwrap_or(0);
                if let Some((at, _)) = self.chapters.get(i - first) {
                    self.order(json!(["seek", at, "absolute+exact"]));
                }
            }
            Act::Do("sub-file") => {
                thread::spawn(|| {
                    let file = sistema::pick_file(
                        "Escolha a legenda",
                        &["Legendas", "*.srt;*.ass;*.ssa;*.vtt"],
                        None,
                    );
                    post(Event::File(Waited::Subtitle, file));
                });
            }
            Act::Do(action) => {
                if !action.is_empty() {
                    post(Event::Control((*action).into(), 0.));
                }
            }
        }
    }
    pub fn order(&self, command: serde_json::Value) {
        if let Some(p) = &self.player {
            p.order(command, None);
        }
    }
    /// Mensagem curta por cima do vídeo.
    pub fn tell(&self, text: &str) {
        self.order(json!(["show-text", text, 2500]));
    }
    pub fn tune(&mut self, what: Tune, way: i32) {
        let t = &mut self.tuning;
        let d = f64::from(way.signum());
        let cents = |n: f64| (n * 100.).round() / 100.;
        match what {
            Tune::Speed => {
                t.speed = faster(t.speed, way.signum());
                let (v, text) = (t.speed, format!("Velocidade {}×", number(t.speed)));
                self.order(json!(["set_property", "speed", v]));
                self.tell(&text);
            }
            Tune::SubDelay => {
                t.sub_delay = cents(t.sub_delay + 0.1 * d);
                let v = t.sub_delay;
                self.order(json!(["set_property", "sub-delay", v]));
            }
            Tune::AudioDelay => {
                t.audio_delay = cents(t.audio_delay + 0.05 * d);
                let v = t.audio_delay;
                self.order(json!(["set_property", "audio-delay", v]));
            }
            Tune::SubSize => {
                t.sub_size = (t.sub_size + 10 * way.signum()).clamp(50, 250);
                self.prefs.sub_size = t.sub_size;
                let v = f64::from(t.sub_size) / 100.;
                self.order(json!(["set_property", "sub-scale", v]));
                self.save_prefs();
            }
            Tune::SubPos => {
                t.sub_pos = (t.sub_pos - 5 * way.signum()).clamp(40, 100);
                self.prefs.sub_pos = t.sub_pos;
                let v = t.sub_pos;
                self.order(json!(["set_property", "sub-pos", v]));
                self.save_prefs();
            }
            Tune::Picture => {
                let n = PICTURES.len() as i32;
                t.picture = (t.picture as i32 + way.signum()).rem_euclid(n) as usize;
                let (_, pan, aspect) = PICTURES[t.picture];
                self.order(json!(["set_property", "panscan", pan]));
                self.order(json!(["set", "video-aspect-override", aspect]));
            }
            Tune::Night => {
                t.night ^= true;
                let filter = if t.night {
                    "lavfi=[dynaudnorm=f=250:g=7:p=0.6:m=8]"
                } else {
                    ""
                };
                self.order(json!(["set", "af", filter]));
            }
            Tune::Decoder => {
                t.software ^= true;
                let v = if t.software { "no" } else { "auto-safe" };
                self.order(json!(["set", "hwdec", v]));
            }
            Tune::Sleep => {
                // Não, minutos, e por último o fim do vídeo.
                let now = match self.sleep {
                    Sleep::Off => 0,
                    Sleep::At(_, m) => SLEEPS.iter().position(|s| *s == m).unwrap_or(0),
                    Sleep::End => SLEEPS.len(),
                } as i32;
                let i = (now + way.signum()).rem_euclid(SLEEPS.len() as i32 + 1) as usize;
                self.sleep = match SLEEPS.get(i) {
                    None => Sleep::End,
                    Some(0) => Sleep::Off,
                    Some(m) => {
                        Sleep::At(Instant::now() + Duration::from_secs(u64::from(*m) * 60), *m)
                    }
                };
            }
        }
        self.fill_side();
    }
    /// O idioma escolhido antes nesta série.
    pub fn kept_tracks(&self, id: &str) -> (String, String) {
        self.lib.tracks.get(id).cloned().unwrap_or_default()
    }
}
/// O nome do capítulo diz que é abertura, recapitulação ou créditos.
pub fn skippable(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    let is = |list: &[&str]| {
        list.iter()
            .any(|w| n == *w || n.starts_with(&format!("{w} ")))
    };
    if is(&[
        "op",
        "opening",
        "intro",
        "introduction",
        "abertura",
        "opening credits",
        "main title",
    ]) {
        Some("Pular abertura")
    } else if is(&[
        "recap",
        "previously",
        "anteriormente",
        "resumo",
        "previously on",
    ]) {
        Some("Pular resumo")
    } else if is(&[
        "ed",
        "ending",
        "credits",
        "end credits",
        "créditos",
        "encerramento",
        "outro",
    ]) {
        Some("Pular créditos")
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chapters_that_can_be_skipped() {
        assert_eq!(skippable("Opening"), Some("Pular abertura"));
        assert_eq!(skippable("OP"), Some("Pular abertura"));
        assert_eq!(skippable("End Credits"), Some("Pular créditos"));
        assert_eq!(skippable("Operação resgate"), None);
        assert_eq!(skippable("Chapter 01"), None);
    }
    #[test]
    fn speed_steps_stay_in_range() {
        assert_eq!(faster(1., 1), 1.1);
        assert_eq!(faster(2., 1), 2.);
        assert_eq!(faster(0.5, -1), 0.5);
        assert_eq!(number(1.25), "1,25");
        assert_eq!(number(1.), "1");
        assert_eq!(number(-0.1), "-0,1");
    }
}
