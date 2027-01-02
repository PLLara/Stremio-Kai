use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use stremio_core::types::{
    addon::Descriptor,
    resource::{Stream, StreamBehaviorHints, Subtitles},
};
use url::Url;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TorrentRef {
    pub hash: String,
    pub index: u32,
    pub filename: String,
    // Private tracker URLs can contain tokens. Keep them in memory only.
    #[serde(skip)]
    pub trackers: Vec<String>,
    /// Um link direto. Também pode levar a senha de um serviço pago, então fica só na memória.
    #[serde(skip)]
    pub url: String,
}
impl TorrentRef {
    /// Dá para continuar sem perguntar a fonte de novo.
    pub fn ready(&self) -> bool {
        !self.url.is_empty() || valid_hash(&self.hash)
    }
    pub fn source(&self) -> Source {
        if !self.url.is_empty() {
            return Source::Url(self.url.clone());
        }
        Source::Torrent {
            hash: self.hash.clone(),
            index: Some(self.index),
            trackers: self.trackers.clone(),
        }
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub info: String,
    pub poster: String,
    pub background: String,
    pub plot: String,
    pub genres: String,
    pub people: String,
    pub season: Option<u32>,
    pub number: Option<u32>,
    pub airdate: String,
    pub episode: String,
    pub seconds: u64,
    pub duration: u64,
    pub local: Option<PathBuf>,
    pub pending: Option<TorrentRef>,
    // A biblioteca pode guardar que o magnet é privado, nunca a URL do rastreador.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tracker_only: bool,
    #[serde(skip)]
    pub magnet_trackers: Vec<String>,
    pub provider: String,
    pub default_video: String,
    /// O mesmo vídeo no IMDb. Anime usa outro identificador, que nem todo addon conhece.
    pub also: String,
    // Stream tickets, embedded subtitles and request headers are session-only.
    #[serde(skip)]
    pub inline: Vec<Stream>,
    #[serde(skip)]
    pub videos: Vec<stremio_core::types::resource::Video>,
    #[serde(skip)]
    pub include: Vec<String>,
    #[serde(skip)]
    pub subs: Vec<Subtitles>,
    #[serde(skip)]
    pub hints: StreamBehaviorHints,
}
impl Entry {
    pub fn missing_tracker(&self) -> bool {
        self.tracker_only && self.magnet_trackers.is_empty()
    }

    /// Está no disco, inteiro ou pela metade.
    pub fn offline(&self) -> bool {
        self.local.is_some() || self.pending.is_some()
    }
    pub fn identifier(&self) -> &str {
        if self.episode.is_empty() {
            &self.id
        } else {
            &self.episode
        }
    }

    pub fn stamp(&self) -> String {
        format!("{}|{}", self.kind, self.identifier())
    }
    /// Chave da capa. Fora do IMDb, dois addons podem usar o mesmo identificador.
    pub fn cover(&self) -> String {
        if self.id.starts_with("tt") {
            self.id.clone()
        } else {
            format!("{}|{}", self.id, self.poster)
        }
    }
    /// O episódio só estreia depois de hoje.
    pub fn unaired(&self, today: chrono::NaiveDate) -> bool {
        chrono::NaiveDate::parse_from_str(&self.airdate, "%d/%m/%Y").is_ok_and(|d| d > today)
    }
    /// Nome curto do episódio, como "T2 E3".
    pub fn code(&self) -> String {
        match (self.season, self.number) {
            (Some(s), Some(n)) => format!("T{s} E{n}"),
            _ => String::new(),
        }
    }
    pub fn card_meta(&self) -> String {
        if self.pending.is_some() && self.kind == "torrent" && self.missing_tracker() {
            "Parcial   •   Cole o magnet".into()
        } else if self.pending.is_some() {
            "Parcial   •   Retomar".into()
        } else if self.seconds > 0 {
            format!("Retomar em {}", crate::tempo::clock(self.seconds as f64))
        } else if !self.episode.is_empty() && self.season.is_some() && self.local.is_none() {
            format!("A seguir   •   {}", self.code())
        } else if self.local.is_some() {
            self.info.clone()
        } else {
            let fields: Vec<_> = self.info.split("   •   ").collect();
            fields
                .iter()
                .skip(1)
                .filter(|s| !s.starts_with("IMDb"))
                .copied()
                .collect::<Vec<_>>()
                .join("   •   ")
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub saved: Vec<Entry>,
    pub history: Vec<Entry>,
    pub addons: Vec<String>,
    pub installed: Vec<Descriptor>,
    pub service: bool,
    pub partials: Vec<Entry>,
    /// Volume do player, de 0 a 100. Vazio antes do primeiro ajuste.
    pub volume: Option<f32>,
    /// O que já foi visto até o fim, como `tipo|identificador`.
    pub watched: BTreeSet<String>,
    /// Ficha de cada arquivo baixado, pelo nome dele.
    pub files: BTreeMap<String, Entry>,
    /// Nomes dos parciais esperando a vez.
    pub queue: Vec<String>,
    /// Último episódio avisado de cada série, e o que escrever no cartão dela.
    pub known: BTreeMap<String, String>,
    pub air: BTreeMap<String, String>,
    /// Idioma de áudio e de legenda escolhido em cada série.
    pub tracks: BTreeMap<String, (String, String)>,
    pub searches: Vec<String>,
}
impl Library {
    pub fn seen(&self, e: &Entry) -> bool {
        self.watched.contains(&e.stamp())
    }
    /// Tira um título inteiro de "Continuar assistindo".
    pub fn forget(&mut self, e: &Entry) {
        self.history.retain(|h| h.id != e.id || h.kind != e.kind);
    }
    /// Um cartão por título, com o episódio mais recente.
    pub fn recent(&self, most: usize) -> Vec<Entry> {
        let mut seen = std::collections::HashSet::new();
        self.history
            .iter()
            .filter(|e| seen.insert((&e.kind, &e.id)))
            .take(most)
            .cloned()
            .collect()
    }
}

pub fn local(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "http"
            && matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
            && u.username().is_empty()
            && u.password().is_none()
    })
}
fn web() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .https_only(true)
            .user_agent("Kai-Native/0.4")
            .build()
            .new_agent()
    })
}
fn failed(e: ureq::Error) -> String {
    format!(
        "Falha de conexão ({})",
        match e {
            ureq::Error::StatusCode(c) => c.to_string(),
            _ => "rede".into(),
        }
    )
}
fn body(mut response: ureq::http::Response<ureq::Body>, limit: u64) -> Result<Vec<u8>> {
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| "Resposta incompleta ou grande demais.".into())
}
/// Envia um pedido em JSON a um serviço público.
pub fn post(url: &str, json: &str, limit: u64) -> Result<Vec<u8>> {
    let response = web()
        .post(url)
        .header("Content-Type", "application/json")
        .send(json)
        .map_err(failed)?;
    body(response, limit)
}
pub fn get(url: &str, limit: u64) -> Result<Vec<u8>> {
    if !https(url) && !local(url) {
        return Err("Use um endereço HTTPS válido.".into());
    }
    static LOCAL: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    let agent = if local(url) {
        LOCAL.get_or_init(|| {
            ureq::Agent::config_builder()
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(12)))
                .build()
                .new_agent()
        })
    } else {
        web()
    };
    body(agent.get(url).call().map_err(failed)?, limit)
}
/// O teclado do celular pode começar o link com maiúscula, e o player do Android só aceita minúscula.
pub fn scheme(s: &str) -> std::borrow::Cow<'_, str> {
    if let Some((name, rest)) = s.split_once(':') {
        let low = name.to_ascii_lowercase();
        if low != name && matches!(&*low, "http" | "https" | "magnet" | "stremio") {
            return format!("{low}:{rest}").into();
        }
    }
    s.into()
}
pub fn https(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn manifest(s: &str) -> Result<String> {
    let normalized;
    let s = &*scheme(s);
    let s = if let Some(path) = s.strip_prefix("stremio://") {
        // Um addon do próprio aparelho não tem certificado.
        let here = format!("http://{path}");
        normalized = if local(&here) {
            here
        } else {
            format!("https://{path}")
        };
        &normalized
    } else {
        s
    };
    let u = Url::parse(s).map_err(|_| "Endereço inválido.")?;
    if !(https(s) || local(s))
        || !(u.path().ends_with("/manifest.json") || u.path().ends_with("/stremio/v1"))
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("Use o endereço HTTPS completo terminado em /manifest.json.".into());
    }
    Ok(u.to_string())
}
#[derive(Clone, Debug)]
pub enum Source {
    Torrent {
        hash: String,
        index: Option<u32>,
        trackers: Vec<String>,
    },
    Url(String),
    File(PathBuf),
    External(String),
}
#[derive(Clone)]
pub struct Choice {
    pub provider: String,
    pub label: String,
    pub source: Source,
    pub subtitles: Vec<Subtitles>,
    pub hints: StreamBehaviorHints,
    pub include: Vec<String>,
}
pub fn valid_hash(h: &str) -> bool {
    h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn tracker(s: &str) -> bool {
    s.len() < 1000
        && Url::parse(s)
            .is_ok_and(|u| matches!(u.scheme(), "udp" | "https" | "http") && u.host().is_some())
}
/// Antes dos metadados não sabemos se o torrent é privado. Não consultar a DHT
/// pública para rastreadores locais ou endereços que podem conter chaves de acesso.
#[cfg(any(test, target_os = "android"))]
pub fn public_tracker(u: &Url) -> bool {
    if u.query().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
        || !matches!(u.path().trim_matches('/'), "" | "announce" | "announce.php")
    {
        return false;
    }
    let Some(host) = u.host_str() else {
        return false;
    };
    let name = host
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase();
    // Em URLs UDP o parser também pode devolver um IP como nome de domínio.
    match name.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => {
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified())
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            !(ip.is_loopback()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.is_unspecified()
                || ip.to_ipv4_mapped().is_some())
        }
        Err(_) => name.contains('.') && !name.ends_with(".localhost") && !name.ends_with(".local"),
    }
}
pub fn magnet(input: &str) -> Result<(Entry, Source)> {
    let url = Url::parse(input).map_err(|_| "Link inválido.")?;
    if url.scheme() != "magnet" {
        return Err("Use um magnet BitTorrent.".into());
    }
    let field = |k: &str| {
        url.query_pairs()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default()
    };
    // Um magnet híbrido traz mais de um identificador, em qualquer ordem.
    let hash = url
        .query_pairs()
        .filter(|(k, _)| k == "xt" || k.starts_with("xt."))
        .find_map(|(_, v)| {
            let v = v.to_lowercase();
            v.strip_prefix("urn:btih:").map(str::to_owned)
        })
        .unwrap_or_default();
    if !valid_hash(&hash) {
        return Err("Use um magnet com infoHash hexadecimal de 40 caracteres.".into());
    }
    let name = field("dn");
    let trackers = url
        .query_pairs()
        .filter(|(k, v)| k == "tr" && tracker(v))
        .take(12)
        .map(|(_, v)| v.into_owned())
        .collect();
    Ok((
        Entry {
            id: hash.clone(),
            name: if name.is_empty() {
                format!("Torrent • {}", &hash[..10])
            } else {
                name
            },
            kind: "torrent".into(),
            info: "Torrent".into(),
            ..Default::default()
        },
        Source::Torrent {
            hash,
            index: None,
            trackers,
        },
    ))
}
/// O episódio que vem depois, sem passar de uma temporada para os especiais nem para o futuro.
pub fn following(
    season: &[Entry],
    now: &Entry,
    step: i32,
    today: chrono::NaiveDate,
) -> Option<Entry> {
    let special = now.season == Some(0);
    let mut list: Vec<&Entry> = season
        .iter()
        .filter(|e| e.id == now.id && e.season.is_some() && (e.season == Some(0)) == special)
        .collect();
    list.sort_by_key(|e| (e.season, e.number));
    let i = list
        .iter()
        .position(|e| e.identifier() == now.identifier())?;
    let next = list.get(i.checked_add_signed(step as isize)?)?;
    (!next.unaired(today)).then(|| Entry {
        seconds: 0,
        duration: 0,
        ..(*next).clone()
    })
}
pub fn downloads(folder: &Path, cards: &BTreeMap<String, Entry>) -> Vec<Entry> {
    let mut rows = Vec::new();
    for f in fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = f.path();
        if !p.is_file() || !video(&p) {
            continue;
        }
        if let Ok(m) = f.metadata() {
            let name = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let size = format!("Neste disco   •   {}", bytes(m.len()));
            let file = p.file_name().unwrap_or_default().to_string_lossy();
            if let Some(card) = cards.get(&*file) {
                rows.push((
                    m.modified().ok(),
                    Entry {
                        local: Some(p.clone()),
                        pending: None,
                        info: size,
                        ..card.clone()
                    },
                ));
                continue;
            }
            rows.push((
                m.modified().ok(),
                Entry {
                    id: format!("local-{name}"),
                    kind: "local".into(),
                    name,
                    local: Some(p),
                    info: size,
                    ..Default::default()
                },
            ));
        }
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    rows.into_iter().map(|r| r.1).collect()
}
/// Tamanho de arquivo para ler, com vírgula.
pub fn bytes(n: u64) -> String {
    let m = n as f64 / 1048576.;
    if n < 1024 {
        format!("{n} B")
    } else if m < 1. {
        format!("{:.0} KB", n as f64 / 1024.)
    } else if m < 10. {
        format!("{m:.1} MB").replace('.', ",")
    } else if m >= 1000. {
        format!("{:.1} GB", m / 1024.).replace('.', ",")
    } else {
        format!("{m:.0} MB")
    }
}
pub fn video(path: &Path) -> bool {
    matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "mkv"
            | "mp4"
            | "m4v"
            | "webm"
            | "mov"
            | "avi"
            | "ts"
            | "m2ts"
            | "mpeg"
            | "mpg"
            | "wmv"
            | "flv"
            | "ogv"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_downloads_keep_a_visible_rate() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(500), "500 B");
        assert_eq!(bytes(128 * 1024), "128 KB");
        assert_eq!(bytes(1_572_864), "1,5 MB");
        assert_eq!(bytes(30 * 1024 * 1024), "30 MB");
        assert_eq!(bytes(1 << 30), "1,0 GB");
    }
    #[test]
    fn private_trackers_stay_out_of_library() {
        let torrent = TorrentRef {
            hash: "a".repeat(40),
            index: 2,
            filename: "video.mkv".into(),
            trackers: vec!["https://example.org/private-token".into()],
            url: String::new(),
        };
        let json = serde_json::to_string(&torrent).unwrap();
        assert!(!json.contains("private-token"));
        let saved: TorrentRef = serde_json::from_str(&json).unwrap();
        assert_eq!(saved.index, 2);
        assert_eq!(saved.filename, torrent.filename);
        assert!(saved.trackers.is_empty());
        let entry = Entry {
            tracker_only: true,
            magnet_trackers: torrent.trackers,
            ..Default::default()
        };
        assert!(!entry.missing_tracker());
        let json = serde_json::to_string(&entry).unwrap();
        assert!(!json.contains("private-token"));
        let saved: Entry = serde_json::from_str(&json).unwrap();
        assert!(saved.missing_tracker());
        assert!(
            !serde_json::from_str::<Entry>("{}")
                .unwrap()
                .missing_tracker()
        );
    }
    #[test]
    fn local_and_personal_trackers_do_not_use_public_discovery() {
        for link in [
            "http://127.0.0.1:1234/announce",
            "udp://192.168.42.1:80",
            "https://[::1]:1443/announce",
            "http://[fd00::1]/",
            "udp://host.local:6969",
            "https://tracker.example.org/abc/announce",
            "https://tracker.example.org/private-token",
            "https://tracker.example.org/announce?key=a",
            "http://user@tracker.example.org/",
        ] {
            assert!(!public_tracker(&Url::parse(link).unwrap()), "{link}");
        }
        for link in [
            "udp://tracker.example.org:6969/announce",
            "https://tracker.example.org/announce",
        ] {
            assert!(public_tracker(&Url::parse(link).unwrap()), "{link}");
        }
    }
    #[test]
    fn capital_scheme() {
        assert_eq!(scheme("Https://a.b/C.mkv"), "https://a.b/C.mkv");
        assert_eq!(scheme("MAGNET:?xt=A"), "magnet:?xt=A");
        for same in ["https://A.b/C", "Alien: Romulus", "Duna"] {
            assert_eq!(scheme(same), same);
        }
        assert!(
            manifest("Stremio://a.b/manifest.json")
                .unwrap()
                .starts_with("https://a.b/")
        );
    }
    #[test]
    fn magnets() {
        let h = "a".repeat(40);
        let (e, s) = magnet(&format!(
            "magnet:?xt=urn:btih:{h}&dn=Meu+filme&tr=file:///bad"
        ))
        .unwrap();
        assert_eq!(e.name, "Meu filme");
        assert!(matches!(s,Source::Torrent{trackers,..} if trackers.is_empty()));
        assert!(magnet("magnet:?xt=urn:btih:../bad").is_err());
    }
    #[test]
    fn next_episode_respects_seasons_and_dates() {
        let today = chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let ep = |s, n, date: &str| Entry {
            id: "tt1".into(),
            kind: "series".into(),
            episode: format!("tt1:{s}:{n}"),
            season: Some(s),
            number: Some(n),
            airdate: date.into(),
            ..Default::default()
        };
        // Fora de ordem, como alguns addons mandam.
        let list = [
            ep(2, 1, "01/02/2026"),
            ep(1, 2, "08/01/2025"),
            ep(0, 1, ""),
            ep(1, 1, "01/01/2025"),
            ep(2, 2, "02/01/2027"),
        ];
        let go = |from: &Entry, step| following(&list, from, step, today).map(|e| e.code());
        assert_eq!(go(&list[3], 1).unwrap(), "T1 E2");
        assert_eq!(go(&list[1], 1).unwrap(), "T2 E1");
        assert_eq!(go(&list[0], -1).unwrap(), "T1 E2");
        assert_eq!(go(&list[0], 1), None);
        assert_eq!(go(&list[2], 1), None);
        assert_eq!(go(&list[3], -1), None);
    }
    #[test]
    fn continue_shows_one_card_for_each_title() {
        let e = |id: &str, ep: &str| Entry {
            id: id.into(),
            kind: "series".into(),
            episode: ep.into(),
            ..Default::default()
        };
        let mut lib = Library {
            history: vec![e("a", "a:2"), e("b", "b:1"), e("a", "a:1")],
            ..Default::default()
        };
        let cards = lib.recent(10);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].episode, "a:2");
        lib.forget(&cards[0]);
        assert_eq!(lib.history.len(), 1);
        // Bibliotecas antigas não têm os campos novos.
        assert!(
            serde_json::from_str::<Library>(r#"{"saved":[]}"#)
                .unwrap()
                .watched
                .is_empty()
        );
        assert_eq!(bytes(734003200), "700 MB");
        assert_eq!(bytes(1610612736), "1,5 GB");
    }
    #[test]
    fn sources() {
        assert!(manifest("https://example.org/custom/manifest.json").is_ok());
        assert_eq!(
            manifest("stremio://example.org/custom/manifest.json").unwrap(),
            "https://example.org/custom/manifest.json"
        );
        assert!(manifest("stremio://example.org/custom/manifest.json?x=1").is_err());
        assert_eq!(
            manifest("stremio://127.0.0.1:7000/manifest.json").unwrap(),
            "http://127.0.0.1:7000/manifest.json"
        );
        assert!(manifest("http://example.org/manifest.json").is_err());
        assert!(!https("file:///foo"));
        assert!(!video(Path::new("incompleto.mp4.part")));
    }
}
