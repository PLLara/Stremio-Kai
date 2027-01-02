use crate::{
    catalog::{self, Choice, Entry, Result, Source},
    transport,
};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use stremio_core::{
    constants::CINEMETA_URL,
    types::{
        addon::*,
        resource::{MetaItem, MetaItemPreview, Stream, StreamSource, Subtitles},
        streams::ConvertedStreamSource,
    },
};
use url::Url;

pub fn extra(name: &str, value: impl ToString) -> ExtraValue {
    ExtraValue {
        name: name.into(),
        value: value.to_string(),
    }
}
pub fn usable(list: &[Descriptor]) -> Vec<Descriptor> {
    list.iter()
        .filter(|d| !d.manifest.behavior_hints.configuration_required)
        .cloned()
        .collect()
}
pub fn plan(list: &[Descriptor], path: ResourcePath) -> Vec<(String, ResourceRequest)> {
    AggrRequest::AllOfResource(path)
        .plan(list)
        .into_iter()
        .map(|(d, r)| (d.manifest.name.clone(), r))
        .collect()
}
/// Pergunta a todos ao mesmo tempo, no máximo oito por vez. Um addon lento não segura os outros:
/// passado o prazo, vale o que já chegou. A segunda lista traz os nomes de quem não respondeu.
fn fetch(
    tasks: Vec<(String, ResourceRequest)>,
    patience: (u64, u64),
) -> (Vec<(String, ResourceResponse)>, Vec<String>) {
    let total = tasks.len();
    let names: Vec<String> = tasks.iter().map(|(name, _)| name.clone()).collect();
    let queue = Arc::new(Mutex::new(tasks.into_iter().enumerate()));
    let (tx, rx) = mpsc::channel();
    for _ in 0..total.min(8) {
        let (queue, tx) = (queue.clone(), tx.clone());
        thread::spawn(move || {
            loop {
                let Some((i, (_, req))) = queue.lock().ok().and_then(|mut q| q.next()) else {
                    return;
                };
                if tx
                    .send((i, transport::request(&req.base, &req.path).ok()))
                    .is_err()
                {
                    return;
                }
            }
        });
    }
    drop(tx);
    let start = Instant::now();
    let mut answers: Vec<Option<ResourceResponse>> = (0..total).map(|_| None).collect();
    let mut some = false;
    loop {
        // Sem nenhuma resposta, vale esperar mais.
        let limit = Duration::from_secs(if some { patience.0 } else { patience.1 });
        match rx.recv_timeout(limit.saturating_sub(start.elapsed())) {
            Ok((i, answer)) => {
                some |= answer.is_some();
                answers[i] = answer;
            }
            Err(_) => break,
        }
    }
    let mut out = vec![];
    let mut late = vec![];
    for (name, answer) in names.into_iter().zip(answers) {
        match answer {
            Some(answer) => out.push((name, answer)),
            None if !late.contains(&name) => late.push(name),
            None => (),
        }
    }
    (out, late)
}
/// A segunda ordem é sempre a do país, que vem de `pais.rs`.
pub const COUNTRY: usize = 1;
pub const YEAR: usize = 3;
pub const ORDERS: [&str; 4] = [
    "Popular no mundo",
    "Popular no país",
    "Bem avaliados",
    "Por ano",
];
pub const ANIME_ORDERS: [&str; 5] = [
    "Popular no mundo",
    "Popular no país",
    "No ar",
    "Sucessos de sempre",
    "Melhores notas",
];
/// Catálogo público de animes, o mesmo addon que o Stremio oferece.
static KITSU: std::sync::LazyLock<Url> =
    std::sync::LazyLock::new(|| Url::parse("https://anime-kitsu.strem.fun/manifest.json").unwrap());
const ANIME_GENRES: [(&str, &str); 26] = [
    ("Ação", "Action"),
    ("Artes marciais", "Martial Arts"),
    ("Aventura", "Adventure"),
    ("Comédia", "Comedy"),
    ("Crime", "Crime"),
    ("Culinária", "Cooking"),
    ("Drama", "Drama"),
    ("Escola", "School"),
    ("Esportes", "Sports"),
    ("Fantasia", "Fantasy"),
    ("Ficção científica", "Sci-Fi"),
    ("Histórico", "Historical"),
    ("Magia", "Magic"),
    ("Mecha", "Mecha"),
    ("Militar", "Military"),
    ("Mistério", "Mystery"),
    ("Música", "Music"),
    ("Psicológico", "Psychological"),
    ("Romance", "Romance"),
    ("Samurais", "Samurai"),
    ("Sobrenatural", "Supernatural"),
    ("Superpoderes", "Super Power"),
    ("Suspense", "Thriller"),
    ("Terror", "Horror"),
    ("Vampiros", "Vampire"),
    ("Vida cotidiana", "Slice of Life"),
];
fn names(list: &[(&str, &str)]) -> Vec<String> {
    std::iter::once("Todos os gêneros")
        .chain(list.iter().map(|g| g.0))
        .map(str::to_owned)
        .collect()
}
pub fn anime_genres(order: usize) -> Vec<String> {
    // O ranking por país não separa gêneros dentro dos animes.
    names(if order == COUNTRY { &[] } else { &ANIME_GENRES })
}
/// A lista "em alta" do Kitsu tem uma página só e não aceita gênero. Depois dela vêm os populares.
const TRENDING: usize = 50;
fn anime_request(order: usize, genre: usize, skip: usize) -> ResourcePath {
    let genre = genre.checked_sub(1).and_then(|i| ANIME_GENRES.get(i));
    if order == 0 && genre.is_none() && skip == 0 {
        return ResourcePath::without_extra("catalog", "anime", "kitsu-anime-trending");
    }
    let (id, skip) = match order {
        0 if genre.is_none() => ("kitsu-anime-popular", skip.saturating_sub(TRENDING)),
        2 => ("kitsu-anime-airing", skip),
        4 => ("kitsu-anime-rating", skip),
        _ => ("kitsu-anime-popular", skip),
    };
    let mut params = vec![];
    if let Some((_, name)) = genre {
        params.push(extra("genre", name));
    }
    if skip > 0 {
        params.push(extra("skip", skip));
    }
    ResourcePath::with_extra("catalog", "anime", id, &params)
}
pub fn anime(order: usize, genre: usize, skip: usize) -> Result<Vec<Entry>> {
    let path = anime_request(order, genre, skip);
    catalog_page(&ResourceRequest::new(KITSU.clone(), path), "Anime Kitsu")
}
pub fn anime_search(q: &str) -> Result<Vec<Entry>> {
    let path = ResourcePath::with_extra(
        "catalog",
        "anime",
        "kitsu-anime-list",
        &[extra("search", q)],
    );
    catalog_page(&ResourceRequest::new(KITSU.clone(), path), "Anime Kitsu")
}
/// Os episódios de um anime, cada um com o par dele no IMDb.
fn anime_episodes(e: &Entry) -> Result<Vec<Entry>> {
    let number = e.id.strip_prefix("kitsu:").unwrap_or_default();
    if number.is_empty()
        || !number.bytes().all(|c| c.is_ascii_digit())
        || !matches!(e.kind.as_str(), "movie" | "series")
    {
        return Err("Anime inválido.".into());
    }
    let url = KITSU
        .join(&format!("meta/{}/kitsu%3A{number}.json", e.kind))
        .map_err(|_| "Anime inválido.")?;
    let raw: serde_json::Value = serde_json::from_slice(&catalog::get(url.as_str(), 12_000_000)?)
        .map_err(|_| "O catálogo de animes respondeu algo inválido.")?;
    let Ok(ResourceResponse::Meta {
        meta: MetaItem { preview, videos },
    }) = serde_json::from_value(raw.clone())
    else {
        return Err("O catálogo de animes respondeu algo inválido.".into());
    };
    let mut rows = episodes(e, preview, videos, "Anime Kitsu");
    if rows.is_empty() && e.kind == "movie" {
        rows.push(Entry {
            provider: "Anime Kitsu".into(),
            ..e.clone()
        });
    }
    pair(&mut rows, &raw["meta"]);
    Ok(rows)
}
fn pair(rows: &mut [Entry], meta: &serde_json::Value) {
    let imdb = |v: &serde_json::Value| {
        v["imdb_id"]
            .as_str()
            .filter(|id| id.starts_with("tt") && id.bytes().all(|c| c.is_ascii_alphanumeric()))
            .map(str::to_owned)
    };
    let list = meta["videos"].as_array();
    for row in rows {
        row.also = if row.kind == "movie" {
            imdb(meta).unwrap_or_default()
        } else {
            list.and_then(|l| l.iter().find(|v| v["id"].as_str() == Some(&row.episode)))
                .and_then(|v| {
                    let (season, number) = (v["imdbSeason"].as_u64()?, v["imdbEpisode"].as_u64()?);
                    Some(format!("{}:{season}:{number}", imdb(v)?))
                })
                .unwrap_or_default()
        };
    }
}
/// Nome em português e o que o Cinemeta entende.
const GENRES: [(&str, &str); 18] = [
    ("Ação", "Action"),
    ("Aventura", "Adventure"),
    ("Animação", "Animation"),
    ("Biografia", "Biography"),
    ("Comédia", "Comedy"),
    ("Crime", "Crime"),
    ("Documentário", "Documentary"),
    ("Drama", "Drama"),
    ("Família", "Family"),
    ("Fantasia", "Fantasy"),
    ("Faroeste", "Western"),
    ("Ficção científica", "Sci-Fi"),
    ("Guerra", "War"),
    ("História", "History"),
    ("Mistério", "Mystery"),
    ("Romance", "Romance"),
    ("Suspense", "Thriller"),
    ("Terror", "Horror"),
];
/// A lista do lado: gêneros, ou anos quando a ordem é por ano.
pub fn genres(order: usize) -> Vec<String> {
    if order == YEAR {
        use chrono::Datelike;
        let now = chrono::Local::now().year();
        return (0..40).map(|n| (now - n).to_string()).collect();
    }
    names(if order == COUNTRY {
        &crate::pais::GENRES
    } else {
        &GENRES
    })
}
/// Um pedaço do catálogo do Cinemeta na ordem e no gênero pedidos.
pub fn shelf(kind: &str, order: usize, genre: usize, skip: usize) -> Result<Vec<Entry>> {
    let mut params = vec![];
    if order == YEAR {
        params.extend(genres(YEAR).get(genre).map(|y| extra("genre", y)));
    } else if let Some((_, name)) = genre.checked_sub(1).and_then(|i| GENRES.get(i)) {
        params.push(extra("genre", name));
    }
    if skip > 0 {
        params.push(extra("skip", skip));
    }
    let id = ["top", "top", "imdbRating", "year"][order.min(YEAR)];
    let path = ResourcePath::with_extra("catalog", kind, id, &params);
    catalog_page(
        &ResourceRequest::new(CINEMETA_URL.clone(), path),
        "Cinemeta",
    )
}
fn card(m: MetaItemPreview, provider: &str) -> Entry {
    let kind = match m.r#type.as_str() {
        "movie" => "Filme",
        "series" => "Série",
        "tv" => "TV",
        other => other,
    };
    let rating = m
        .links
        .iter()
        .find(|l| l.category == "imdb")
        .map(|l| format!("IMDb {}", l.name));
    let names = |category: &str| {
        m.links
            .iter()
            .filter(|l| l.category.eq_ignore_ascii_case(category))
            .take(4)
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    let genres = names("genres");
    let people = names("cast");
    let info = [Some(kind.into()), m.release_info, m.runtime, rating]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join("   •   ");
    Entry {
        genres,
        people,
        id: m.id,
        kind: m.r#type,
        name: m.name,
        poster: m.poster.map(Into::into).unwrap_or_default(),
        background: m.background.map(Into::into).unwrap_or_default(),
        info,
        plot: m.description.unwrap_or_default(),
        provider: provider.into(),
        default_video: m.behavior_hints.default_video_id.unwrap_or_default(),
        ..Default::default()
    }
}
fn entries(response: ResourceResponse, provider: &str) -> Vec<Entry> {
    match response {
        ResourceResponse::Metas { metas } => metas.into_iter().map(|m| card(m, provider)).collect(),
        ResourceResponse::MetasDetailed { metas_detailed } => metas_detailed
            .into_iter()
            .map(|m| {
                let mut e = card(m.preview, provider);
                e.videos = m.videos;
                e
            })
            .collect(),
        _ => vec![],
    }
}
pub fn catalog_page(target: &ResourceRequest, provider: &str) -> Result<Vec<Entry>> {
    let response = transport::request(&target.base, &target.path)?;
    Ok(entries(response, provider))
}
pub fn movies(kind: &str, q: &str, list: &[Descriptor]) -> Result<Vec<Entry>> {
    let params = if q.is_empty() {
        vec![]
    } else {
        vec![extra("search", q)]
    };
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut tasks = vec![];
    for t in if q.is_empty() {
        vec![kind]
    } else {
        vec!["movie", "series"]
    } {
        let path = ResourcePath::with_extra("catalog", t, "top", &params);
        tasks.push((
            "Cinemeta".to_owned(),
            ResourceRequest::new(CINEMETA_URL.clone(), path),
        ));
    }
    if !q.is_empty() {
        for (d, r) in (AggrRequest::AllCatalogs {
            extra: &params,
            r#type: &None,
        })
        .plan(list)
        {
            if r.base != *CINEMETA_URL {
                tasks.push((d.manifest.name.clone(), r));
            }
        }
    }
    let (responses, _) = fetch(tasks, (8, 20));
    if responses.is_empty() {
        return Err("Catálogo indisponível.".into());
    }
    for (name, response) in responses {
        for e in entries(response, &name) {
            if seen.insert((e.kind.clone(), e.id.clone())) {
                out.push(e);
            }
        }
    }
    Ok(out)
}
pub fn video_entries(e: &Entry, videos: Vec<stremio_core::types::resource::Video>) -> Vec<Entry> {
    let mut base = e.clone();
    base.videos.clear();
    videos
        .into_iter()
        .map(|v| {
            let mut item = base.clone();
            item.episode = v.id;
            item.airdate = v
                .released
                .map(|d| d.format("%d/%m/%Y").to_string())
                .unwrap_or_default();
            if let Some(plot) = v.overview.filter(|p| !p.is_empty()) {
                item.plot = plot;
            }
            if let Some(thumb) = v.thumbnail.filter(|t| catalog::https(t)) {
                item.background = thumb;
            }
            if let Some(s) = v.series_info {
                item.season = Some(s.season);
                item.number = Some(s.episode);
                item.name = format!("{} · T{:02} E{:02}", base.name, s.season, s.episode);
                item.info = v.title;
            } else if !v.title.is_empty() {
                item.name = v.title;
            }
            item.inline = v.streams;
            item
        })
        .collect()
}
/// O título completo e uma linha para cada vídeo dele.
fn episodes(
    e: &Entry,
    preview: MetaItemPreview,
    videos: Vec<stremio_core::types::resource::Video>,
    provider: &str,
) -> Vec<Entry> {
    let mut item = card(preview, provider);
    if item.poster.is_empty() {
        item.poster = e.poster.clone();
    }
    if item.background.is_empty() {
        item.background = e.background.clone();
    }
    if item.name.is_empty() {
        item.name = e.name.clone();
    }
    let default_id = item.default_video.clone();
    let mut rows = video_entries(&item, videos);
    if rows.is_empty() && !default_id.is_empty() {
        item.episode = default_id;
        rows.push(item);
    }
    rows
}
pub fn metadata(e: &Entry, list: &[Descriptor]) -> Result<Vec<Entry>> {
    if !e.videos.is_empty() {
        return Ok(video_entries(e, e.videos.clone()));
    }
    if e.id.starts_with("kitsu:")
        && let Ok(rows) = anime_episodes(e)
        && !rows.is_empty()
    {
        return Ok(rows);
    }
    let path = ResourcePath::without_extra("meta", &e.kind, &e.id);
    let mut tasks = plan(list, path.clone());
    tasks.sort_by_key(|(name, _)| name != &e.provider);
    if e.id.starts_with("tt")
        && matches!(e.kind.as_str(), "movie" | "series")
        && !tasks.iter().any(|(_, r)| r.base == *CINEMETA_URL)
    {
        tasks.push((
            "Cinemeta".into(),
            ResourceRequest::new(CINEMETA_URL.clone(), path),
        ));
    }
    for (provider, req) in tasks {
        if let Ok(ResourceResponse::Meta {
            meta: MetaItem { preview, videos },
        }) = transport::request(&req.base, &req.path)
        {
            let rows = episodes(e, preview, videos, &provider);
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
    }
    Ok(vec![])
}
fn choice(s: Stream, provider: &str, service: bool) -> Option<Choice> {
    let mut label = [s.name.clone(), s.description.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ·  ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut include = vec![];
    let mut hints = s.behavior_hints.clone();
    let proxy = || {
        let base = Url::parse("http://127.0.0.1:11470/").ok()?;
        match s.convert(Some(&base)).ok()?.source {
            ConvertedStreamSource::Url { url } | ConvertedStreamSource::YouTube { url, .. }
                if catalog::local(url.as_str()) =>
            {
                Some(Source::Url(url.into()))
            }
            _ => None,
        }
    };
    let source = match &s.source {
        StreamSource::Torrent {
            info_hash,
            file_idx,
            announce,
            file_must_include,
        } => {
            include = file_must_include.clone();
            Source::Torrent {
                hash: info_hash.iter().map(|b| format!("{b:02x}")).collect(),
                index: file_idx.map(u32::from),
                trackers: announce
                    .iter()
                    .map(|x| x.strip_prefix("tracker:").unwrap_or(x))
                    .filter(|x| catalog::tracker(x))
                    .take(32)
                    .map(str::to_owned)
                    .collect(),
            }
        }
        StreamSource::Url { url } if url.scheme() == "magnet" => {
            let (entry, source) = catalog::magnet(url.as_str()).ok()?;
            if hints.filename.as_deref().unwrap_or_default().is_empty()
                && url.query_pairs().any(|(k, v)| k == "dn" && !v.is_empty())
            {
                hints.filename = Some(entry.name);
            }
            source
        }
        StreamSource::Url { url }
            if catalog::https(url.as_str())
                || catalog::local(url.as_str())
                || url.scheme() == "http" =>
        {
            if service && hints.proxy_headers.is_some() {
                hints.proxy_headers = None;
                proxy()?
            } else {
                Source::Url(url.to_string())
            }
        }
        StreamSource::External {
            external_url: Some(url),
            ..
        }
        | StreamSource::PlayerFrame {
            player_frame_url: url,
        } if catalog::https(url.as_str()) => {
            label = format!("Abrir no navegador · {label}");
            Source::External(url.to_string())
        }
        StreamSource::YouTube { yt_id }
            if !service
                && yt_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) =>
        {
            label = format!("YouTube no navegador · {label}");
            Source::External(format!("https://www.youtube.com/watch?v={yt_id}"))
        }
        StreamSource::Url { url } if !matches!(url.scheme(), "ftp" | "ftps") => return None,
        _ if service => {
            hints.proxy_headers = None;
            proxy()?
        }
        _ => return None,
    };
    if !matches!(source, Source::Url(_)) {
        hints.proxy_headers = None;
    }
    Some(Choice {
        provider: provider.to_owned(),
        label,
        source,
        subtitles: s.subtitles,
        hints,
        include,
    })
}
/// As fontes e os addons que não responderam a tempo.
/// Pergunta pelo identificador do título e, a quem não o conhece, pelo do IMDb.
fn both(
    list: &[Descriptor],
    resource: &str,
    e: &Entry,
    params: &[ExtraValue],
) -> Vec<(String, ResourceRequest)> {
    let path = |id: &str| ResourcePath::with_extra(resource, &e.kind, id, params);
    let mut tasks = plan(list, path(e.identifier()));
    if !e.also.is_empty() {
        for (name, request) in plan(list, path(&e.also)) {
            if !tasks.iter().any(|(_, r)| r.base == request.base) {
                tasks.push((name, request));
            }
        }
    }
    tasks
}
pub fn streams(
    e: &Entry,
    list: &[Descriptor],
    service: bool,
) -> Result<(Vec<Choice>, Vec<String>)> {
    let tasks = both(list, "stream", e, &[]);
    let mut groups = vec![(e.provider.clone(), e.inline.clone())];
    let requested = !tasks.is_empty();
    let (answers, late) = fetch(tasks, (12, 30));
    for (name, response) in answers {
        if let ResourceResponse::Streams { streams } = response {
            groups.push((name, streams));
        }
    }
    if requested && groups.len() == 1 && e.inline.is_empty() {
        return Err("Nenhuma fonte respondeu.".into());
    }
    let requires_service = !service
        && groups.iter().flat_map(|(_, items)| items).any(|s| {
            matches!(
                s.source,
                StreamSource::Rar { .. }
                    | StreamSource::Zip { .. }
                    | StreamSource::Zip7 { .. }
                    | StreamSource::Tgz { .. }
                    | StreamSource::Tar { .. }
                    | StreamSource::Nzb { .. }
            )
        });
    let choices: Vec<_> = groups
        .into_iter()
        .flat_map(|(provider, streams)| {
            streams
                .into_iter()
                .filter_map(move |s| choice(s, &provider, service))
        })
        .collect();
    if choices.is_empty() && requires_service {
        return Err(
            "Estas fontes exigem o Stremio Service. Com o serviço em execução, ative-o em Addons."
                .into(),
        );
    }
    Ok((choices, late))
}
pub fn subtitles(e: &Entry, list: &[Descriptor]) -> Vec<Subtitles> {
    let mut params = vec![];
    if let Some(h) = &e.hints.video_hash {
        params.push(extra("videoHash", h))
    }
    if let Some(n) = e.hints.video_size {
        params.push(extra("videoSize", n))
    }
    if let Some(f) = &e.hints.filename {
        params.push(extra("filename", f))
    }
    let mut subs = e.subs.clone();
    if !e.id.is_empty() && e.local.is_none() {
        let tasks = both(list, "subtitles", e, &params);
        for (name, response) in fetch(tasks, (5, if cfg!(mesa) { 20 } else { 7 })).0 {
            if let ResourceResponse::Subtitles { subtitles } = response {
                for mut s in subtitles {
                    s.label = Some(format!(
                        "{} · {}",
                        s.label.as_deref().unwrap_or(&s.id),
                        name
                    ));
                    subs.push(s);
                }
            }
        }
    }
    let mut seen = HashSet::new();
    subs.retain(|s| {
        (catalog::https(s.url.as_str()) || catalog::local(s.url.as_str()))
            && seen.insert(s.url.clone())
    });
    subs.sort_by_key(|s| {
        !s.lang.to_lowercase().starts_with("pt") && !matches!(s.lang.as_str(), "pob" | "por" | "pb")
    });
    subs
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn routing_and_profile_roundtrip() {
        let descriptor: Descriptor = serde_json::from_value(json!({
            "transportUrl":"https://example.org/manifest.json",
            "manifest":{"name":"Fixture","id":"test","version":"1.0.0","types":["film"],
                "resources":[{"name":"stream","types":["film"],"idPrefixes":["demo:"]},"subtitles"],
                "catalogs":[]}
        }))
        .unwrap();
        let lib = catalog::Library {
            installed: vec![descriptor],
            ..Default::default()
        };
        let data = serde_json::to_vec(&lib).unwrap();
        let restored: catalog::Library = serde_json::from_slice(&data).unwrap();
        let count = |kind, id| {
            plan(
                &restored.installed,
                ResourcePath::without_extra("stream", kind, id),
            )
            .len()
        };
        assert_eq!(count("film", "demo:001"), 1);
        assert_eq!(count("film", "tt12345"), 0);
        assert_eq!(count("movie", "demo:001"), 0);
    }
    #[test]
    fn magnet_filename() {
        let s: Stream = serde_json::from_value(
            json!({"url":format!("magnet:?xt=urn:btih:{}&dn=Demo.S02E03.1080p","b".repeat(40))}),
        )
        .unwrap();
        let c = choice(s, "test", false).unwrap();
        assert_eq!(c.hints.filename.as_deref(), Some("Demo.S02E03.1080p"));
    }
    #[test]
    fn converted_streams() {
        let yt: Stream = serde_json::from_value(json!({"ytId":"example123"})).unwrap();
        assert!(matches!(
            choice(yt.clone(), "demo", false).unwrap().source,
            Source::External(_)
        ));
        assert!(
            matches!(choice(yt,"demo",true).unwrap().source,Source::Url(u) if u=="http://127.0.0.1:11470/yt/example123")
        );
        let zip: Stream =
            serde_json::from_value(json!({"zipUrls":[["https://example.org/video.zip"]]})).unwrap();
        assert!(choice(zip.clone(), "demo", false).is_none());
        assert!(
            matches!(choice(zip,"demo",true).unwrap().source,Source::Url(u) if u.starts_with("http://127.0.0.1:11470/zip/create?"))
        );
        let torrent:Stream=serde_json::from_value(json!({"infoHash":"a".repeat(40),"fileIdx":2,"sources":["tracker:https://example.org/announce"],"fileMustInclude":["episode"],
        "behaviorHints":{"proxyHeaders":{"request":{"X-Key":"demo"},"response":{}}}})).unwrap();
        let c = choice(torrent, "demo", true).unwrap();
        assert!(
            matches!(c.source,Source::Torrent{index:Some(2),trackers,..} if trackers==["https://example.org/announce"])
        );
        assert!(c.hints.proxy_headers.is_none());
        assert_eq!(c.include, ["episode"]);
    }
    #[test]
    fn ephemeral_stream_credentials() {
        let stream:Stream=serde_json::from_value(json!({"url":"https://example.org/ticket-secret",
            "behaviorHints":{"proxyHeaders":{"request":{"Authorization":"test-secret"},"response":{}}}})).unwrap();
        let c = choice(stream.clone(), "demo", false).unwrap();
        assert!(c.hints.proxy_headers.is_some());
        let via_service = choice(stream.clone(), "demo", true).unwrap();
        assert!(via_service.hints.proxy_headers.is_none());
        assert!(
            matches!(via_service.source,Source::Url(u) if u.starts_with("http://127.0.0.1:11470/proxy/"))
        );
        let entry = Entry {
            inline: vec![stream],
            hints: c.hints,
            ..Default::default()
        };
        assert!(!serde_json::to_string(&entry).unwrap().contains("secret"));
    }
    #[test]
    fn anime_orders_and_imdb_pairs() {
        let path = |o, g, s| {
            let p = anime_request(o, g, s);
            let extra = p.extra.iter().map(|e| format!(" {}={}", e.name, e.value));
            p.id.clone() + &extra.collect::<String>()
        };
        assert!(path(0, 0, 0).contains("kitsu-anime-trending"));
        // Depois da única página em alta, os populares começam do zero.
        assert!(!path(0, 0, 50).contains("skip") && path(0, 0, 70).contains("skip=20"));
        assert!(path(0, 1, 0).contains("popular") && path(0, 1, 0).contains("genre=Action"));
        assert!(path(4, 0, 20).contains("rating") && path(4, 0, 20).contains("skip=20"));
        let row = |episode: &str| Entry {
            kind: "series".into(),
            episode: episode.into(),
            ..Default::default()
        };
        let mut rows = [row("kitsu:1:1"), row("kitsu:1:2"), row("kitsu:1:3")];
        let meta = serde_json::json!({"videos":[
            {"id":"kitsu:1:1","imdb_id":"tt1","imdbSeason":2,"imdbEpisode":5},
            {"id":"kitsu:1:2","imdb_id":"../x","imdbSeason":2,"imdbEpisode":6},
            {"id":"kitsu:1:3"}]});
        pair(&mut rows, &meta);
        assert_eq!(rows.map(|r| r.also), ["tt1:2:5", "", ""]);
    }
    #[test]
    #[ignore = "usa a internet"]
    fn live_anime() {
        let first = anime(0, 0, 0).unwrap();
        assert!(first.len() > 20);
        for (order, genre, skip) in [(0, 0, 50), (2, 0, 0), (3, 2, 20), (4, 5, 0)] {
            assert!(
                !anime(order, genre, skip).unwrap().is_empty(),
                "{order} {genre} {skip}"
            );
        }
        assert!(
            anime_search("naruto")
                .unwrap()
                .iter()
                .any(|e| e.name.contains("Naruto"))
        );
        let show = Entry {
            id: "kitsu:7442".into(),
            kind: "series".into(),
            ..Default::default()
        };
        let list = metadata(&show, &[]).unwrap();
        assert_eq!(list[0].also, "tt2560140:1:1");
        let film = Entry {
            id: "kitsu:42586".into(),
            kind: "movie".into(),
            ..Default::default()
        };
        assert_eq!(metadata(&film, &[]).unwrap()[0].also, "tt11032374");
    }
    #[test]
    #[ignore = "consulta os servidores públicos do Cinemeta"]
    fn live_cinemeta() {
        let d = transport::install(CINEMETA_URL.as_str()).unwrap();
        assert!(!d.manifest.catalogs.is_empty());
        assert!(!movies("movie", "", &[]).unwrap().is_empty());
        assert!(
            movies("movie", "Dune", &[d])
                .unwrap()
                .iter()
                .any(|e| e.name.contains("Dune"))
        );
        let e = Entry {
            id: "tt0903747".into(),
            kind: "series".into(),
            ..Default::default()
        };
        assert!(
            metadata(&e, &[])
                .unwrap()
                .iter()
                .any(|e| e.episode == "tt0903747:1:1")
        );
    }
    #[test]
    #[ignore = "consulta o diretório de addons"]
    fn live_directory() {
        let path = ResourcePath::without_extra("addon_catalog", "all", "community");
        let ResourceResponse::Addons { addons } = transport::request(&CINEMETA_URL, &path).unwrap()
        else {
            panic!("Unexpected directory format")
        };
        assert!(!addons.is_empty());
    }
}
