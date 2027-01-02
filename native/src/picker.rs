//! The view holds original action IDs. A filter never changes the playback queue.
use crate::{
    catalog::{Choice, Entry, Source},
    ui::{FilterGroup, FilterOption, Release},
};
use regex::Regex;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::{cmp::Reverse, rc::Rc, sync::LazyLock};

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Grupos do painel, na ordem da tela. Lista vazia: as opções vêm dos resultados, da mais comum à mais rara.
const GROUPS: [(&str, &[&str]); 16] = [
    (
        "Qualidade",
        &["4K", "1440p", "1080p", "720p", "480p ou menos"],
    ),
    (
        "Idioma",
        &[
            "PT-BR",
            "Português",
            "Dual ou multi",
            "Com legendas",
            "Inglês",
            "Espanhol",
            "Latino",
            "Italiano",
            "Francês",
            "Alemão",
            "Japonês",
            "Coreano",
            "Chinês",
            "Russo",
            "Ucraniano",
            "Polonês",
            "Tcheco",
            "Húngaro",
            "Turco",
            "Hindi",
        ],
    ),
    (
        "Tamanho",
        &[
            "Até 2 GB",
            "2 a 5 GB",
            "5 a 10 GB",
            "10 a 20 GB",
            "Mais de 20 GB",
        ],
    ),
    ("Seeds", &["10+", "50+", "100+", "500+"]),
    (
        "Fonte",
        &[
            "Remux",
            "BluRay",
            "WEB-DL",
            "WEBRip",
            "HDTV",
            "DVD",
            "Gravado no cinema",
        ],
    ),
    (
        "Imagem",
        &["Dolby Vision", "HDR10+", "HDR", "10 bits", "3D"],
    ),
    ("Codec", &["HEVC", "AV1", "H.264", "VP9", "XviD"]),
    (
        "Som",
        &[
            "Atmos",
            "TrueHD",
            "DTS-HD",
            "DTS",
            "Dolby Digital+",
            "Dolby Digital",
            "AAC",
            "FLAC",
            "Opus",
            "MP3",
        ],
    ),
    ("Canais", &["7.1", "5.1", "2.0"]),
    ("Tipo", &["Torrent", "Vídeo direto", "Navegador"]),
    (
        "Versão",
        &[
            "Estendida",
            "Sem cortes",
            "Do diretor",
            "IMAX",
            "Remasterizada",
            "Repack ou Proper",
        ],
    ),
    ("Conteúdo", &["Episódio avulso", "Temporada completa"]),
    ("Plataforma", &[]),
    ("Addon", &[]),
    ("Site", &[]),
    ("Grupo", &[]),
];
const QUALITY: usize = 0;
const LANGUAGE: usize = 1;
const SIZES: usize = 2;
const SEEDS: usize = 3;
const SOURCE: usize = 4;
const PICTURE: usize = 5;
const CODEC: usize = 6;
const SOUND: usize = 7;
const CHANNELS: usize = 8;
const KIND: usize = 9;
const EDITION: usize = 10;
const CONTENT: usize = 11;
const PLATFORM: usize = 12;
const ADDON: usize = 13;
const SITE: usize = 14;
const TEAM: usize = 15;
/// Grupos abertos mostram no máximo estas opções.
const LONGEST: usize = 40;

pub const SORTS: [&str; 6] = [
    "Ordem dos addons",
    "Mais seeds",
    "Maior arquivo",
    "Menor arquivo",
    "Melhor qualidade",
    "Português primeiro",
];
/// Primeiras etiquetas da faixa acima da lista. Depois delas vêm as mais comuns da lista.
const QUICK: [(usize, &str); 7] = [
    (QUALITY, "4K"),
    (QUALITY, "1080p"),
    (LANGUAGE, "Português"),
    (LANGUAGE, "Dual ou multi"),
    (SEEDS, "100+"),
    (SIZES, "Até 2 GB"),
    (SOURCE, "WEB-DL"),
];
/// Quantas etiquetas cabem na faixa.
const STRIP: usize = 16;

/// O que fica guardado entre episódios e entre aberturas do app.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Taste {
    pub include: Vec<(String, String)>,
    pub exclude: Vec<(String, String)>,
    pub sort: usize,
}

/// Ano, episódio ou resolução: antes disso o nome ainda é o título da obra.
fn marker(t: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (t.len() == 4 && digits(t) && (t.starts_with("19") || t.starts_with("20")))
        || t == "4k"
        || t.strip_suffix(['p', 'i'])
            .is_some_and(|n| n.len() >= 3 && digits(n))
        || t.strip_prefix('s')
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
}

/// Lê as marcas de uma versão. `label` é o texto do addon e `file` o nome do arquivo.
struct Reader {
    raw: String,
    all: String,
    tail: String,
}
impl Reader {
    fn new(label: &str, file: &str) -> Self {
        let words = |s: &str| {
            normalize(s)
                .replace("dts hd", "dtshd")
                .split(' ')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let (a, b) = (words(label), words(file));
        // O texto do addon repete a resolução antes do título, então ali vale a última marca.
        let from = |w: &[String], at: Option<usize>| at.map_or(String::new(), |i| w[i..].join(" "));
        let tail = format!(
            " {} | {} ",
            from(&a, a.iter().rposition(|t| marker(t))),
            from(&b, b.iter().position(|t| marker(t)))
        );
        Self {
            raw: format!("{label} {file}"),
            all: format!(" {} | {} ", a.join(" "), b.join(" ")),
            tail,
        }
    }
    fn has(&self, tags: &[&str]) -> bool {
        tags.iter().any(|t| self.all.contains(&format!(" {t} ")))
    }
    /// Para palavras que também aparecem em títulos.
    fn late(&self, tags: &[&str]) -> bool {
        tags.iter().any(|t| self.tail.contains(&format!(" {t} ")))
    }
    fn starts(&self, tags: &[&str]) -> bool {
        tags.iter().any(|t| self.all.contains(&format!(" {t}")))
    }
    fn flag(&self, flags: &[&str]) -> bool {
        flags.iter().any(|f| self.raw.contains(f))
    }
}

/// O que aparece na linha, sem a imagem, para ser montado fora do fio da interface.
#[derive(Default)]
pub struct Face {
    original: i32,
    title: SharedString,
    summary: SharedString,
    extra: SharedString,
    badge: SharedString,
    torrent: bool,
    lang: SharedString,
    size: SharedString,
    codec: SharedString,
    seeds: SharedString,
    origin: SharedString,
    provider: SharedString,
    seen: bool,
    watched: f32,
}
impl Face {
    fn release(&self, thumb: Option<&slint::Image>) -> Release {
        Release {
            original: self.original,
            title: self.title.clone(),
            summary: self.summary.clone(),
            extra: self.extra.clone(),
            badge: self.badge.clone(),
            torrent: self.torrent,
            thumb: thumb.cloned().unwrap_or_default(),
            pictured: thumb.is_some(),
            lang: self.lang.clone(),
            size: self.size.clone(),
            codec: self.codec.clone(),
            seeds: self.seeds.clone(),
            origin: self.origin.clone(),
            provider: self.provider.clone(),
            seen: self.seen,
            watched: self.watched,
        }
    }
}
pub struct Row {
    view: Face,
    pub group: String,
    key: String,
    marks: Vec<(usize, String)>,
    tags: Vec<usize>,
    gigas: f64,
    peers: u32,
    rank: u8,
}

/// O que lembrar da fonte escolhida, para achar a parecida no próximo episódio.
#[derive(Clone, Default)]
pub struct Want {
    provider: String,
    group: Option<String>,
    rank: u8,
    torrent: bool,
    tongues: Vec<String>,
}
impl Want {
    pub fn of(c: &Choice, row: &Row) -> Self {
        Self {
            provider: c.provider.clone(),
            group: c.hints.binge_group.clone(),
            rank: row.rank,
            torrent: matches!(c.source, Source::Torrent { .. }),
            tongues: row.tongues(),
        }
    }
    /// A fonte mais parecida. Sem o mesmo addon nem o mesmo grupo, a pessoa escolhe.
    pub fn best(&self, list: &[Choice], rows: &[Row]) -> Option<usize> {
        let points = |c: &Choice, r: &Row| {
            let now = Self::of(c, r);
            if matches!(c.source, Source::External(_)) {
                return 0;
            }
            let same = self.group.is_some() && now.group == self.group;
            if !same && now.provider != self.provider {
                return 0;
            }
            1 + 100 * i32::from(same)
                + 20 * i32::from(now.rank == self.rank)
                + 10 * i32::from(now.tongues == self.tongues)
                + 5 * i32::from(now.torrent == self.torrent)
        };
        let mut best = (0, None);
        for (i, (c, r)) in list.iter().zip(rows).enumerate() {
            let n = points(c, r);
            // Em empate vale a ordem do addon.
            if n > best.0 {
                best = (n, Some(i));
            }
        }
        best.1
    }
}
impl Row {
    fn tongues(&self) -> Vec<String> {
        self.marks
            .iter()
            .filter(|(g, _)| *g == LANGUAGE)
            .map(|(_, l)| l.clone())
            .collect()
    }
    /// Marca o episódio como visto, ou até onde foi.
    pub fn progress(mut self, seen: bool, part: f32) -> Self {
        (self.view.seen, self.view.watched) = (seen, if seen { 0. } else { part });
        self
    }
    pub fn set_seen(&mut self, seen: bool) {
        (self.view.seen, self.view.watched) = (seen, 0.);
    }
    /// Lê todas as fontes de uma vez, dividindo o trabalho entre alguns núcleos.
    pub fn streams(list: &[Choice], series: bool) -> Vec<Self> {
        let size = list.len().div_ceil(4).max(24);
        std::thread::scope(|s| {
            let parts = list
                .chunks(size)
                .enumerate()
                .map(|(n, part)| {
                    s.spawn(move || {
                        part.iter()
                            .enumerate()
                            .map(|(i, c)| Self::stream(n * size + i, c, series))
                            .collect::<Vec<_>>()
                    })
                })
                .collect::<Vec<_>>();
            parts
                .into_iter()
                .flat_map(|p| p.join().unwrap_or_default())
                .collect()
        })
    }
    fn marked(&self, group: usize, label: &str) -> bool {
        self.marks.iter().any(|(g, l)| *g == group && l == label)
    }
    pub fn episode(i: usize, e: &Entry) -> Self {
        let group = e
            .season
            .map(|n| {
                if n == 0 {
                    "Especiais".into()
                } else {
                    format!("Temporada {n}")
                }
            })
            .unwrap_or_default();
        let title = if e.info.is_empty() || e.season.is_none() {
            &e.name
        } else {
            &e.info
        };
        let badge = match (e.season, e.number) {
            (Some(s), Some(n)) => format!("S{s:02}E{n:02}"),
            _ => format!("{:02}", i + 1),
        };
        let summary = [e.airdate.as_str(), e.plot.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("   ·   ");
        Self {
            key: normalize(&format!("{group} {badge} {title} {} {}", e.episode, e.name)),
            group,
            marks: vec![],
            tags: vec![],
            gigas: 0.,
            peers: 0,
            rank: 0,
            view: Face {
                original: i as i32,
                badge: badge.into(),
                title: title.as_str().into(),
                summary: summary.into(),
                ..Default::default()
            },
        }
    }
    pub fn stream(i: usize, c: &Choice, series: bool) -> Self {
        static SIZE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)\b(\d+(?:[.,]\d+)?)\s*([gmt])i?b\b").unwrap());
        static PEERS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)(?:👤|👥|🌱|seed(?:er)?s?[: ]*)\s*(\d+)").unwrap());
        static SPEAKERS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?:^|[^0-9])(7[. ]1|5[. ]1|2[. ]0)(?:[^0-9]|$)").unwrap()
        });
        static TRACKER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"⚙\u{fe0f}?\s*([\p{L}\d][\p{L}\d.\-]*)").unwrap());
        static CREW: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?:-\s?([A-Za-z0-9]{2,18})|\[([A-Za-z0-9][A-Za-z0-9 ._-]{1,18})\])$")
                .unwrap()
        });

        let torrent = matches!(c.source, Source::Torrent { .. });
        let (kind, tile) = match c.source {
            Source::Torrent { .. } => ("Torrent", "P2P"),
            Source::External(_) => ("Navegador", "Web"),
            _ => ("Vídeo direto", "Direto"),
        };
        let file = c.hints.filename.as_deref().unwrap_or_default();
        let stem = file
            .rsplit_once('.')
            .filter(|(_, x)| {
                (2..=4).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .map_or(file, |(s, _)| s);
        let r = Reader::new(&c.label, stem);
        let mut marks: Vec<(usize, String)> = vec![(KIND, kind.into())];
        let mut mark = |yes: bool, g: usize, l: &str| {
            if yes {
                marks.push((g, l.to_owned()));
            }
        };

        let (quality, rank) = if r.has(&["2160", "2160p", "4k", "uhd"]) {
            ("4K", 5)
        } else if r.has(&["1440p", "2k"]) {
            ("1440p", 4)
        } else if r.has(&["1080", "1080p", "fhd", "fullhd", "full hd", "1080i"]) {
            ("1080p", 3)
        } else if r.has(&["720p", "720"]) {
            ("720p", 2)
        } else if r.has(&["576p", "480p", "360p", "240p"]) {
            ("480p ou menos", 1)
        } else if r.has(&["hd"]) {
            ("720p", 2)
        } else if r.has(&["sd"]) {
            ("480p ou menos", 1)
        } else {
            ("", 0)
        };
        mark(rank > 0, QUALITY, quality);

        let site = TRACKER.captures(&r.raw).map(|m| m[1].to_owned());
        let brazilian_site = site.as_deref().is_some_and(|s| {
            ["comando", "bludv", "micoleaodublado"]
                .contains(&normalize(s).replace(' ', "").as_str())
        });
        let pt_br = r.has(&[
            "ptbr",
            "pt br",
            "pob",
            "portugues brasil",
            "portugues brasileiro",
            "brazilian portuguese",
            "dublado",
            "dublagem",
            "nacional",
        ]) || r.flag(&["🇧🇷"])
            || brazilian_site;
        let pt = pt_br || r.has(&["portuguese", "portugues"]) || r.flag(&["🇵🇹"]);
        mark(pt_br, LANGUAGE, "PT-BR");
        mark(pt, LANGUAGE, "Português");
        let dual = r.has(&["dual audio", "multi audio", "audio dual"])
            || r.late(&["dual", "multi", "multi5", "multi7"]);
        mark(dual, LANGUAGE, "Dual ou multi");
        mark(
            r.has(&[
                "legendado",
                "multi subs",
                "multisubs",
                "multi sub",
                "msubs",
                "esub",
                "esubs",
            ]) || r.late(&["subs", "vostfr", "legendas"]),
            LANGUAGE,
            "Com legendas",
        );
        let mut spoken: Vec<&str> = vec![];
        for (label, code, flags, words) in [
            ("Inglês", "ENG", &["🇬🇧", "🇺🇸"][..], &["eng", "english"][..]),
            (
                "Espanhol",
                "ESP",
                &["🇪🇸"],
                &["esp", "spa", "spanish", "castellano"],
            ),
            ("Latino", "LAT", &["🇲🇽"], &["latino", "lat"]),
            ("Italiano", "ITA", &["🇮🇹"], &["ita", "italian"]),
            (
                "Francês",
                "FRA",
                &["🇫🇷"],
                &["fre", "fra", "french", "truefrench", "vff", "vfq", "vf2"],
            ),
            ("Alemão", "GER", &["🇩🇪"], &["ger", "deu", "german"]),
            ("Japonês", "JPN", &["🇯🇵"], &["jpn", "jap", "japanese"]),
            ("Coreano", "KOR", &["🇰🇷"], &["kor", "korean"]),
            (
                "Chinês",
                "CHI",
                &["🇨🇳", "🇹🇼"],
                &["chi", "chs", "cht", "chinese", "mandarin"],
            ),
            ("Russo", "RUS", &["🇷🇺"], &["rus", "russian"]),
            ("Ucraniano", "UKR", &["🇺🇦"], &["ukr", "ukrainian"]),
            ("Polonês", "POL", &["🇵🇱"], &["pol", "polish", "lektor"]),
            ("Tcheco", "CZE", &["🇨🇿"], &["cze", "czech"]),
            ("Húngaro", "HUN", &["🇭🇺"], &["hun", "hungarian"]),
            ("Turco", "TUR", &["🇹🇷"], &["tur", "turkish"]),
            ("Hindi", "HIN", &["🇮🇳"], &["hin", "hindi"]),
        ] {
            if r.flag(flags) || r.late(words) {
                mark(true, LANGUAGE, label);
                spoken.push(code);
            }
        }
        let lang = if pt_br {
            "PT-BR".into()
        } else if pt {
            "PT".into()
        } else if spoken.len() > 2 || (dual && spoken.is_empty()) {
            "Multi".into()
        } else {
            spoken.join(" ")
        };

        let mut gigas = 0.;
        let mut space = String::new();
        if let Some(size) = c.hints.video_size {
            let mb = size as f64 / 1_048_576.;
            gigas = mb / 1024.;
            space = if mb >= 1024. {
                format!("{gigas:.1} GiB")
            } else {
                format!("{mb:.0} MiB")
            };
        } else if let Some(m) = SIZE.captures(&r.raw) {
            space = m[0].to_uppercase();
            gigas = m[1].replace(',', ".").parse::<f64>().unwrap_or(0.)
                * match &m[2] {
                    "t" | "T" => 1024.,
                    "m" | "M" => 1. / 1024.,
                    _ => 1.,
                };
        }
        if gigas > 0. {
            let slot = [2., 5., 10., 20.].iter().filter(|n| gigas > **n).count();
            mark(true, SIZES, GROUPS[SIZES].1[slot]);
        }
        let peers = PEERS
            .captures(&r.raw)
            .and_then(|m| m[1].parse::<u32>().ok());
        for (n, l) in [10, 50, 100, 500].iter().zip(GROUPS[SEEDS].1) {
            mark(peers.is_some_and(|p| p >= *n), SEEDS, l);
        }

        let origin = if r.has(&["remux", "bdremux"]) {
            "Remux"
        } else if r.has(&[
            "cam", "hdcam", "camrip", "hdts", "telesync", "hdtc", "telecine", "dvdscr", "screener",
        ]) || r.late(&["ts", "tc", "scr"])
        {
            "Gravado no cinema"
        } else if r.has(&[
            "bluray", "blu ray", "bdrip", "brrip", "bdmv", "bd25", "bd50",
        ]) {
            "BluRay"
        } else if r.has(&["webrip", "web rip"]) {
            "WEBRip"
        } else if r.has(&["web dl", "webdl"]) || r.late(&["web"]) {
            "WEB-DL"
        } else if r.has(&["hdtv", "pdtv", "tvrip", "hdtvrip"]) {
            "HDTV"
        } else if r.has(&["dvdrip", "dvd", "dvd5", "dvd9"]) {
            "DVD"
        } else {
            ""
        };
        mark(!origin.is_empty(), SOURCE, origin);

        let low = r.raw.to_lowercase();
        let vision = r.has(&["dv", "dovi", "dolby vision"]);
        let plus = low.contains("hdr10+") || r.has(&["hdr10plus", "hdr10p"]);
        let hdr = plus || r.has(&["hdr", "hdr10"]);
        mark(vision, PICTURE, "Dolby Vision");
        mark(plus, PICTURE, "HDR10+");
        mark(hdr, PICTURE, "HDR");
        mark(
            r.has(&["10bit", "10 bit", "10bits", "10 bits"]),
            PICTURE,
            "10 bits",
        );
        mark(r.late(&["3d", "sbs", "hsbs"]), PICTURE, "3D");
        let codec = if r.has(&["hevc", "x265", "h265", "h 265", "x 265"]) {
            "HEVC"
        } else if r.has(&["av1"]) {
            "AV1"
        } else if r.has(&["avc", "x264", "h264", "h 264", "x 264"]) {
            "H.264"
        } else if r.has(&["vp9"]) {
            "VP9"
        } else if r.has(&["xvid", "divx"]) {
            "XviD"
        } else {
            ""
        };
        mark(!codec.is_empty(), CODEC, codec);
        let range = if vision {
            "DV"
        } else if plus {
            "HDR10+"
        } else if hdr {
            "HDR"
        } else {
            ""
        };

        mark(r.has(&["atmos"]) || r.starts(&["ddpa"]), SOUND, "Atmos");
        mark(
            r.starts(&["truehd"]) || r.has(&["true hd"]),
            SOUND,
            "TrueHD",
        );
        let master = r.starts(&["dtshd"]) || r.has(&["dts x", "dtsx", "dts ma"]);
        mark(master, SOUND, "DTS-HD");
        mark(!master && r.has(&["dts", "dts5"]), SOUND, "DTS");
        let better = low.contains("dd+") || r.starts(&["ddp", "eac3"]) || r.has(&["e ac 3"]);
        mark(better, SOUND, "Dolby Digital+");
        mark(
            !better && (r.starts(&["ac3"]) || r.has(&["dd5", "dd51", "dd2", "dd"])),
            SOUND,
            "Dolby Digital",
        );
        mark(
            r.has(&["aac", "aac2", "aac5", "aac20", "aac51"]),
            SOUND,
            "AAC",
        );
        mark(r.has(&["flac"]), SOUND, "FLAC");
        mark(r.has(&["opus"]), SOUND, "Opus");
        mark(r.has(&["mp3"]), SOUND, "MP3");
        // "5.1 GB" não é som em 5.1.
        let quiet = SIZE.replace_all(&r.raw, "|");
        if let Some(m) = SPEAKERS.captures(&quiet) {
            mark(true, CHANNELS, &m[1].replace(' ', "."));
        }

        mark(
            r.late(&["extended", "estendida", "estendido"]),
            EDITION,
            "Estendida",
        );
        mark(
            r.late(&["unrated", "uncut", "uncensored"]),
            EDITION,
            "Sem cortes",
        );
        mark(
            r.has(&["directors cut", "director s cut"]),
            EDITION,
            "Do diretor",
        );
        mark(r.late(&["imax"]), EDITION, "IMAX");
        mark(
            r.has(&["remastered", "remasterizado", "remaster"]),
            EDITION,
            "Remasterizada",
        );
        mark(
            r.late(&["repack", "proper", "rerip"]),
            EDITION,
            "Repack ou Proper",
        );
        if series {
            let words = r.all.split_whitespace().collect::<Vec<_>>();
            let number =
                |s: &str| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
            let follows = |i: usize, p: char| {
                words
                    .get(i + 1)
                    .and_then(|n| n.strip_prefix(p))
                    .is_some_and(number)
            };
            let pack = words.iter().enumerate().any(|(i, w)| {
                (w.strip_prefix('s').is_some_and(number) && !follows(i, 'e'))
                    || (["season", "temporada"].contains(w)
                        && words.get(i + 1).is_some_and(|n| number(n))
                        && !words
                            .get(i + 2)
                            .is_some_and(|n| ["episode", "episodio", "ep"].contains(n)))
            }) || r.has(&["temporada completa", "complete season", "complete series"]);
            mark(true, CONTENT, GROUPS[CONTENT].1[pack as usize]);
        }
        for (label, words) in [
            ("Netflix", &["nf", "netflix"][..]),
            ("Prime Video", &["amzn"]),
            ("HBO Max", &["hmax", "max", "hbo"]),
            ("Disney+", &["dsnp", "dsny"]),
            ("Apple TV+", &["atvp", "aptv"]),
            ("Hulu", &["hulu"]),
            ("Paramount+", &["pmtp"]),
            ("Peacock", &["pcok"]),
            ("Globoplay", &["gplay", "globoplay"]),
            ("Crunchyroll", &["cr", "crunchyroll"]),
        ] {
            mark(r.late(words), PLATFORM, label);
        }
        mark(!c.provider.is_empty(), ADDON, &c.provider);
        if let Some(s) = &site {
            mark(true, SITE, s);
        }
        if let Some(m) = CREW.captures(stem.trim()) {
            let crew = m.get(1).or(m.get(2)).map_or("", |m| m.as_str()).trim();
            let known =
                ["dl", "hd", "rip", "ray", "br", "ma", "x"].contains(&crew.to_lowercase().as_str());
            let number = crew.bytes().all(|b| b.is_ascii_digit());
            mark(!known && !number && !marker(&normalize(crew)), TEAM, crew);
        }

        let mut meta = vec![c.provider.clone(), kind.to_owned(), space.clone()];
        meta.extend(peers.map(|p| format!("{p} seeds")));
        meta.extend([codec, range, origin, &lang].map(str::to_owned));
        meta.retain(|s| !s.is_empty());
        let summary = meta.join("   ·   ");
        let title = if file.is_empty() || matches!(c.source, Source::External(_)) {
            c.label.as_str()
        } else {
            file
        };
        let badge = match rank {
            0 => tile,
            1 => "SD",
            _ => quality,
        };
        let mut key = normalize(&format!(
            "{summary} {} {badge} {}",
            r.raw,
            marks
                .iter()
                .map(|(_, l)| l.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        ));
        if quality == "4K" {
            key.push_str(" 2160p uhd");
        }
        if pt_br {
            key.push_str(" ptbr");
        }
        Self {
            key,
            group: String::new(),
            marks,
            tags: vec![],
            gigas,
            peers: peers.unwrap_or(0),
            rank,
            view: Face {
                original: i as i32,
                title: if title.is_empty() { kind } else { title }.into(),
                summary: summary.into(),
                badge: badge.into(),
                torrent,
                extra: c.label.as_str().into(),
                lang: lang.into(),
                size: space.into(),
                codec: [codec, range]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .into(),
                seeds: peers.map(|p| p.to_string()).unwrap_or_default().into(),
                origin: if origin == "Gravado no cinema" {
                    "Cinema"
                } else {
                    origin
                }
                .into(),
                provider: c.provider.as_str().into(),
                ..Default::default()
            },
        }
    }
}

struct Opt {
    group: usize,
    label: String,
    total: usize,
    /// 0 livre, 1 só estes, 2 sem estes.
    state: i32,
}
#[derive(Default)]
pub struct Index {
    /// Temporadas, na lista de episódios, ou ordenações, na lista de fontes.
    pub groups: Vec<String>,
    pub rows: Vec<Row>,
    options: Vec<Opt>,
    episodes: bool,
    text: String,
    choice: usize,
    asked: std::collections::HashSet<usize>,
    thumbs: std::collections::HashMap<usize, slint::Image>,
    panel: Vec<(usize, Rc<VecModel<FilterOption>>)>,
    /// Todos os grupos, e os mesmos sem o tipo, que já tem a própria barra.
    all: Rc<VecModel<FilterGroup>>,
    bar: Rc<VecModel<FilterGroup>>,
    kinds: Rc<VecModel<FilterOption>>,
    chips: Rc<VecModel<FilterOption>>,
}
/// Troca só as linhas que mudaram, para o foco do teclado não se perder.
fn patch<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    for (i, row) in rows.iter().enumerate() {
        match model.row_data(i) {
            None => model.push(row.clone()),
            Some(old) if old != *row => model.set_row_data(i, row.clone()),
            _ => {}
        }
    }
    while model.row_count() > rows.len() {
        model.remove(model.row_count() - 1);
    }
}
impl Index {
    pub fn new(mut rows: Vec<Row>, episodes: bool, taste: &Taste) -> Self {
        let mut groups: Vec<String> = if episodes {
            vec!["Todas as temporadas".into()]
        } else {
            SORTS.map(str::to_owned).to_vec()
        };
        let mut options: Vec<Opt> = vec![];
        for r in &mut rows {
            if episodes && !r.group.is_empty() && !groups.contains(&r.group) {
                groups.push(r.group.clone());
            }
            for (g, l) in &r.marks {
                let i = options
                    .iter()
                    .position(|o| o.group == *g && o.label.eq_ignore_ascii_case(l))
                    .unwrap_or_else(|| {
                        options.push(Opt {
                            group: *g,
                            label: l.clone(),
                            total: 0,
                            state: 0,
                        });
                        options.len() - 1
                    });
                if !r.tags.contains(&i) {
                    options[i].total += 1;
                    r.tags.push(i);
                }
            }
        }
        for o in &mut options {
            let held = |list: &[(String, String)]| {
                list.iter()
                    .any(|(g, l)| g == GROUPS[o.group].0 && l.eq_ignore_ascii_case(&o.label))
            };
            o.state = if held(&taste.include) {
                1
            } else if held(&taste.exclude) {
                2
            } else {
                0
            };
        }
        let mut index = Self {
            choice: if episodes {
                0
            } else {
                taste.sort.min(SORTS.len() - 1)
            },
            rows,
            groups,
            options,
            episodes,
            ..Default::default()
        };
        index.build();
        index
    }
    fn build(&mut self) {
        for (g, (_, order)) in GROUPS.iter().enumerate() {
            let mut ids = (0..self.options.len())
                .filter(|i| self.options[*i].group == g)
                .collect::<Vec<_>>();
            // Uma opção que vale para tudo não filtra nada.
            if !ids
                .iter()
                .any(|i| self.options[*i].total < self.rows.len() || self.options[*i].state != 0)
            {
                continue;
            }
            ids.sort_by_key(|i| {
                let o = &self.options[*i];
                (
                    order.iter().position(|l| *l == o.label).unwrap_or(99),
                    Reverse(if order.is_empty() { o.total } else { 0 }),
                )
            });
            let mut kept = 0;
            ids.retain(|i| {
                kept += 1;
                kept <= LONGEST || !order.is_empty() || self.options[*i].state != 0
            });
            let model = Rc::new(VecModel::from(
                ids.iter()
                    .map(|i| FilterOption {
                        id: *i as i32,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>(),
            ));
            self.panel.push((g, model));
        }
        self.refresh();
    }
    pub fn panel(&self) -> ModelRc<FilterGroup> {
        ModelRc::from(self.all.clone())
    }
    pub fn bar(&self) -> ModelRc<FilterGroup> {
        ModelRc::from(self.bar.clone())
    }
    pub fn kinds(&self) -> ModelRc<FilterOption> {
        ModelRc::from(self.kinds.clone())
    }
    /// O interruptor "Em português". Sem nenhuma versão assim, o id é -1.
    pub fn portuguese(&self) -> FilterOption {
        self.options
            .iter()
            .position(|o| o.group == LANGUAGE && o.label == "Português")
            .map_or(
                FilterOption {
                    id: -1,
                    ..Default::default()
                },
                |i| FilterOption {
                    id: i as i32,
                    state: self.options[i].state,
                    ..Default::default()
                },
            )
    }
    pub fn chips(&self) -> ModelRc<FilterOption> {
        ModelRc::from(self.chips.clone())
    }
    /// Quantos filtros estão valendo.
    pub fn active(&self) -> usize {
        self.options.iter().filter(|o| o.state != 0).count()
    }
    pub fn choice(&self) -> usize {
        self.choice
    }
    /// Filtros lembrados que não existem nesta lista. Eles não escondem nada.
    pub fn missing(&self, taste: &Taste) -> Vec<String> {
        taste
            .include
            .iter()
            .chain(&taste.exclude)
            .filter(|(g, l)| {
                !self
                    .options
                    .iter()
                    .any(|o| GROUPS[o.group].0 == g && o.label.eq_ignore_ascii_case(l))
            })
            .map(|(_, l)| l.clone())
            .collect()
    }
    /// Verdadeiro só na primeira vez que a cena do episódio é pedida.
    pub fn ask(&mut self, i: usize) -> bool {
        self.asked.insert(i)
    }
    pub fn still(&mut self, i: usize, image: slint::Image) {
        self.thumbs.insert(i, image);
    }
    /// `skip` ignora as escolhas de um grupo, para contar as alternativas dentro dele.
    /// `on` traz só as opções ligadas: com milhares de fontes, olhar todas a cada tecla pesa.
    fn matches(&self, r: &Row, skip: Option<usize>, on: &[usize]) -> bool {
        if self.episodes && self.choice > 0 && self.groups.get(self.choice) != Some(&r.group) {
            return false;
        }
        if !self.text.split_whitespace().all(|t| r.key.contains(t)) {
            return false;
        }
        let (mut wanted, mut found) = (0u32, 0u32);
        for i in on {
            let o = &self.options[*i];
            let own = r.tags.contains(i);
            match o.state {
                1 if skip != Some(o.group) => {
                    wanted |= 1 << o.group;
                    found |= (own as u32) << o.group;
                }
                2 if own => return false,
                _ => {}
            }
        }
        wanted == found
    }
    fn on(&self) -> Vec<usize> {
        (0..self.options.len())
            .filter(|i| self.options[*i].state != 0)
            .collect()
    }
    fn refresh(&self) {
        let on = self.on();
        let mut counts = vec![0; self.options.len()];
        for g in 0..GROUPS.len() {
            for r in self.rows.iter().filter(|r| self.matches(r, Some(g), &on)) {
                for t in &r.tags {
                    counts[*t] += (self.options[*t].group == g) as i32;
                }
            }
        }
        let view = |i: usize, chip: bool| {
            let o = &self.options[i];
            FilterOption {
                id: i as i32,
                label: if chip && o.group == SEEDS {
                    format!("{} seeds", o.label)
                } else {
                    o.label.clone()
                }
                .into(),
                count: counts[i],
                icon: o.group as i32,
                state: o.state,
            }
        };
        for (_, model) in &self.panel {
            let rows = model.iter().map(|o| view(o.id as usize, false)).collect();
            patch(model, rows);
        }
        let groups = |skip: usize| {
            self.panel
                .iter()
                .filter(|(g, _)| *g != skip)
                .map(|(g, model)| {
                    let on = model.iter().filter(|o| o.state != 0).collect::<Vec<_>>();
                    FilterGroup {
                        title: GROUPS[*g].0.into(),
                        icon: *g as i32,
                        picked: match on.as_slice() {
                            [] => String::new(),
                            [o] if o.state == 1 => o.label.to_string(),
                            [o] => format!("Sem {}", o.label),
                            [o, rest @ ..] => format!("{} +{}", o.label, rest.len()),
                        }
                        .into(),
                        options: ModelRc::from(model.clone()),
                    }
                })
                .collect::<Vec<_>>()
        };
        patch(&self.all, groups(GROUPS.len()));
        patch(&self.bar, groups(KIND));
        let kinds = self.panel.iter().find(|(g, _)| *g == KIND);
        patch(
            &self.kinds,
            kinds.map_or(vec![], |(_, m)| m.iter().collect()),
        );
        let mut chips = (0..self.options.len())
            .filter(|i| self.options[*i].state != 0)
            .collect::<Vec<_>>();
        chips.sort_by_key(|i| (self.options[*i].state, self.options[*i].group));
        let useful = |i: &usize| {
            let o = &self.options[*i];
            o.state == 0 && o.group != KIND && o.total < self.rows.len()
        };
        for (g, l) in QUICK {
            chips.extend(
                (0..self.options.len())
                    .filter(useful)
                    .find(|i| self.options[*i].group == g && self.options[*i].label == l),
            );
        }
        let mut common = (0..self.options.len())
            .filter(useful)
            .filter(|i| !chips.contains(i))
            .collect::<Vec<_>>();
        common.sort_by_key(|i| Reverse(self.options[*i].total));
        common.truncate(STRIP.saturating_sub(chips.len()));
        chips.extend(common);
        patch(
            &self.chips,
            chips.into_iter().map(|i| view(i, true)).collect(),
        );
    }
    pub fn refine(&mut self, text: &str, choice: i32) {
        self.text = normalize(text);
        self.choice = choice.max(0) as usize;
        self.refresh();
    }
    /// Liga ou desliga um filtro. `out` esconde em vez de mostrar.
    pub fn mark(&mut self, i: usize, out: bool, taste: &mut Taste) {
        let Some(o) = self.options.get_mut(i) else {
            return;
        };
        let next = if out { 2 } else { 1 };
        // Um clique comum em um filtro negado só o retira.
        o.state = if o.state == next || (o.state == 2 && !out) {
            0
        } else {
            next
        };
        let own = (GROUPS[o.group].0.to_owned(), o.label.clone());
        for list in [&mut taste.include, &mut taste.exclude] {
            list.retain(|x| x.0 != own.0 || !x.1.eq_ignore_ascii_case(&own.1));
        }
        match o.state {
            1 => taste.include.push(own),
            2 => taste.exclude.push(own),
            _ => {}
        }
        self.refresh();
    }
    /// Deixa só este tipo de fonte. Um índice negativo volta a mostrar todos.
    pub fn only(&mut self, i: i32, taste: &mut Taste) {
        for list in [&mut taste.include, &mut taste.exclude] {
            list.retain(|x| x.0 != GROUPS[KIND].0);
        }
        for (at, o) in self.options.iter_mut().enumerate() {
            if o.group == KIND {
                o.state = (at as i32 == i) as i32;
                if o.state == 1 {
                    taste.include.push((GROUPS[KIND].0.into(), o.label.clone()));
                }
            }
        }
        self.refresh();
    }
    pub fn clear(&mut self, taste: &mut Taste) {
        self.text.clear();
        // Na lista de episódios não há filtro de fonte para limpar.
        if self.episodes {
            self.refresh();
            return;
        }
        taste.include.clear();
        taste.exclude.clear();
        for o in &mut self.options {
            o.state = 0;
        }
        self.text.clear();
        self.refresh();
    }
    pub fn results(&self) -> Vec<Release> {
        let on = self.on();
        let mut rows = self
            .rows
            .iter()
            .filter(|r| self.matches(r, None, &on))
            .collect::<Vec<_>>();
        if !self.episodes {
            let size = |r: &Row| (r.gigas * 1024.) as u64;
            match self.choice {
                1 => rows.sort_by_key(|r| Reverse(r.peers)),
                2 => rows.sort_by_key(|r| Reverse(size(r))),
                3 => rows.sort_by_key(|r| (r.gigas == 0., size(r))),
                4 => rows.sort_by_key(|r| Reverse((r.rank, size(r)))),
                5 => rows.sort_by_key(|r| {
                    (
                        !r.marked(LANGUAGE, "PT-BR"),
                        !r.marked(LANGUAGE, "Português"),
                    )
                }),
                _ => {}
            }
        }
        rows.into_iter()
            .map(|r| r.view.release(self.thumbs.get(&(r.view.original as usize))))
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn next_episode_takes_the_same_kind_of_source() {
        let mut list = vec![
            make("A", "Show S01E02 720p", "Show.S01E02.720p.mkv"),
            make("B", "Show S01E02 1080p", "Show.S01E02.1080p.mkv"),
            make("A", "Show S01E02 1080p", "Show.S01E02.1080p.mkv"),
        ];
        let rows = |l: &[Choice]| Row::streams(l, true);
        let before = [make("A", "Show S01E01 1080p", "Show.S01E01.1080p.mkv")];
        let want = Want::of(&before[0], &rows(&before)[0]);
        assert_eq!(want.best(&list, &rows(&list)), Some(2));
        let mut grouped = want.clone();
        grouped.group = Some("g1".into());
        list[1].hints.binge_group = Some("g1".into());
        assert_eq!(grouped.best(&list, &rows(&list)), Some(1));
        let other = [make("C", "Show S01E02 1080p", "x.mkv")];
        assert_eq!(want.best(&other, &rows(&other)), None);
    }
    fn make(provider: &str, label: &str, file: &str) -> Choice {
        Choice {
            provider: provider.into(),
            label: label.into(),
            source: Source::Torrent {
                hash: "b".repeat(40),
                index: Some(1),
                trackers: vec![],
            },
            hints: stremio_core::types::resource::StreamBehaviorHints {
                filename: Some(file.into()),
                ..Default::default()
            },
            subtitles: vec![],
            include: vec![],
        }
    }
    fn index(list: &[Choice], taste: &Taste) -> Index {
        Index::new(
            list.iter()
                .enumerate()
                .map(|(i, c)| Row::stream(i, c, true))
                .collect(),
            false,
            taste,
        )
    }
    fn id(x: &Index, group: usize, label: &str) -> usize {
        x.options
            .iter()
            .position(|o| o.group == group && o.label == label)
            .unwrap()
    }
    fn ids(x: &Index) -> Vec<i32> {
        x.results().iter().map(|r| r.original).collect()
    }
    fn sample() -> Vec<Choice> {
        vec![
            make(
                "Torrentio",
                "Torrentio 4k DV | HDR · The.Italian.Job.S01E01.2160p.AMZN.WEB-DL 👤 1437 💾 9.38 GB ⚙️ TorrentGalaxy",
                "The.Italian.Job.S01E01.2160p.AMZN.WEB-DL.DDP5.1.Atmos.DV.HDR10+.H.265-EniaHD.mkv",
            ),
            make(
                "Torrentio",
                "Torrentio 1080p · The Italian Job S01 Completa 👤 12 💾 5.1 GB ⚙️ BluDV Dual Audio / 🇵🇹",
                "O.Golpe.S01E01.1080p.BluRay.x264.DUAL-GRP.mkv",
            ),
            make(
                "Comet",
                "720p · The Italian Job 👤 3 💾 900 MB",
                "The.Italian.Job.S01E01.720p.HDTV.ITA.DTS-HD.x264-FOV.mkv",
            ),
        ]
    }
    #[test]
    fn reads_release_names() {
        let list = sample();
        let a = Row::stream(0, &list[0], true);
        for (g, l) in [
            (QUALITY, "4K"),
            (SOURCE, "WEB-DL"),
            (PICTURE, "Dolby Vision"),
            (PICTURE, "HDR10+"),
            (PICTURE, "HDR"),
            (CODEC, "HEVC"),
            (SOUND, "Atmos"),
            (SOUND, "Dolby Digital+"),
            (CHANNELS, "5.1"),
            (PLATFORM, "Prime Video"),
            (SITE, "TorrentGalaxy"),
            (TEAM, "EniaHD"),
            (SEEDS, "500+"),
            (SIZES, "5 a 10 GB"),
            (CONTENT, "Episódio avulso"),
        ] {
            assert!(a.marked(g, l), "{l}: {:?}", a.marks);
        }
        assert!(!a.marked(LANGUAGE, "Italiano"), "título não é idioma");
        let b = Row::stream(1, &list[1], true);
        for (g, l) in [
            (LANGUAGE, "PT-BR"),
            (LANGUAGE, "Português"),
            (LANGUAGE, "Dual ou multi"),
            (CONTENT, "Temporada completa"),
            (SOURCE, "BluRay"),
            (SEEDS, "10+"),
        ] {
            assert!(b.marked(g, l), "{l}: {:?}", b.marks);
        }
        assert!(!b.marked(CHANNELS, "5.1"), "5.1 GB não é som");
        let c = Row::stream(2, &list[2], true);
        assert!(
            c.marked(QUALITY, "720p")
                && c.marked(LANGUAGE, "Italiano")
                && c.marked(SOUND, "DTS-HD")
        );
        assert!(c.marked(SIZES, "Até 2 GB") && !c.marked(SEEDS, "10+"));
        let dub = make("A", "", "Show.S01E02.1080p.English.Dub-GRP");
        assert!(!Row::stream(3, &dub, true).marked(LANGUAGE, "Português"));
    }
    #[test]
    fn combines_counts_and_remembers() {
        let (list, mut taste) = (sample(), Taste::default());
        let mut x = index(&list, &taste);
        assert_eq!(ids(&x), [0, 1, 2]);
        x.mark(id(&x, QUALITY, "4K"), false, &mut taste);
        assert_eq!(ids(&x), [0]);
        // Dentro do grupo soma; a contagem do vizinho não cai a zero.
        let near = id(&x, QUALITY, "1080p") as i32;
        let count = |x: &Index, id| {
            x.panel
                .iter()
                .flat_map(|(_, m)| m.iter())
                .find(|o| o.id == id)
                .unwrap()
                .count
        };
        assert_eq!(count(&x, near), 1);
        assert_eq!(count(&x, id(&x, SOURCE, "BluRay") as i32), 0);
        x.mark(near as usize, false, &mut taste);
        assert_eq!(ids(&x), [0, 1]);
        // Entre grupos restringe, e negar retira.
        x.mark(id(&x, PICTURE, "Dolby Vision"), true, &mut taste);
        assert_eq!(ids(&x), [1]);
        assert_eq!(x.active(), 3);
        // A próxima lista já abre filtrada; o que não existe nela é avisado e não esconde nada.
        let next = index(&list[1..], &taste);
        assert_eq!(ids(&next), [0]);
        assert_eq!(next.missing(&taste), ["4K", "Dolby Vision"]);
        x.mark(id(&x, PICTURE, "Dolby Vision"), false, &mut taste);
        assert_eq!(ids(&x), [0, 1]);
        x.only(id(&x, KIND, "Torrent") as i32, &mut taste);
        assert!(taste.include.contains(&("Tipo".into(), "Torrent".into())));
        x.only(-1, &mut taste);
        assert_eq!(ids(&x), [0, 1]);
        assert_eq!(x.portuguese().state, 0);
        x.clear(&mut taste);
        assert!(ids(&x).len() == 3 && taste.include.is_empty() && taste.exclude.is_empty());
    }
    #[test]
    fn searches_and_sorts() {
        let mut x = index(&sample(), &Taste::default());
        x.refine("s01e01 web-dl 2160p eniahd", 0);
        assert_eq!(ids(&x), [0]);
        x.refine("", 3);
        assert_eq!(ids(&x), [2, 1, 0]);
        x.refine("", 5);
        assert_eq!(ids(&x), [1, 0, 2]);
        x.refine("", 1);
        assert_eq!(ids(&x), [0, 1, 2]);
    }
}
