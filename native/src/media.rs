use crate::catalog::{Entry, Result, Source, TorrentRef, https, local, video};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};
#[cfg(not(target_os = "android"))]
use crate::rede::Swarm;
#[cfg(not(target_os = "android"))]
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::Mutex,
};
#[cfg(any(test, target_os = "android"))]
mod ranges;
#[cfg(target_os = "android")]
mod torrent_android;
#[cfg(target_os = "android")]
pub use torrent_android::Engine;

static COUNT: AtomicUsize = AtomicUsize::new(0);
fn session(root: &Path) -> Result<PathBuf> {
    fs::create_dir_all(root).map_err(|_| "Sem acesso à pasta de dados.")?;
    loop {
        let p = root.join(format!(
            "session-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            _ => return Err("Não foi possível criar a sessão.".into()),
        }
    }
}
/// Apaga o que uma queda deixou para trás. As pastas deste processo ficam.
pub fn sweep(root: &Path) {
    let own = format!("session-{}-", std::process::id());
    for item in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("session-") && !name.starts_with(&own) {
            let _ = fs::remove_dir_all(item.path());
        }
    }
}
/// Quanto falta, sem fingir precisão.
pub fn left(seconds: f64) -> String {
    match seconds {
        s if s < 60. => "menos de 1 min".into(),
        s if s < 3600. => format!("faltam {:.0} min", (s / 60.).ceil()),
        s if s < 86400. => format!(
            "faltam {:.0} h {:02.0} min",
            (s / 3600.).floor(),
            (s % 3600. / 60.).floor()
        ),
        _ => "mais de um dia".into(),
    }
}
/// Motor Node das versões para computador.
#[cfg(not(target_os = "android"))]
fn runtime(root: &Path) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(root.join("stremio-runtime.exe"));
        c.creation_flags(0x08000000);
        c
    }
    #[cfg(not(windows))]
    {
        let own = root.join("stremio-runtime");
        Command::new(if own.is_file() { own } else { "node".into() })
    }
}
#[cfg(not(target_os = "android"))]
pub struct Engine {
    child: Child,
    dir: PathBuf,
    swarm: Arc<Mutex<Swarm>>,
}
#[cfg(not(target_os = "android"))]
impl Engine {
    pub fn swarm(&self) -> Swarm {
        self.swarm.lock().map(|s| s.clone()).unwrap_or_default()
    }
}
#[cfg(not(target_os = "android"))]
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}
#[derive(Clone)]
pub struct Video {
    pub entry: Entry,
    pub address: String,
    pub filename: String,
    pub bytes: u64,
    pub engine: Option<Arc<Engine>>,
    pub torrent: Option<TorrentRef>,
}
impl Video {
    pub fn downloadable(&self) -> bool {
        self.bytes > 0
    }
}
#[cfg_attr(not(target_os = "android"), derive(serde::Deserialize))]
struct FileInfo {
    name: String,
    length: u64,
    index: u32,
}
#[cfg_attr(not(target_os = "android"), derive(serde::Deserialize))]
struct Response {
    base: String,
    files: Vec<FileInfo>,
    #[cfg(target_os = "android")]
    tracker_only: bool,
}
pub fn safe_name(name: &str, hash: &str, index: u32) -> Result<String> {
    let (_, ext) = name.rsplit_once('.').ok_or("O arquivo não tem extensão.")?;
    if !video(Path::new(name)) {
        return Err("Formato de vídeo inválido.".into());
    }
    let stem = name[..name.len() - ext.len() - 1]
        .chars()
        .take(88)
        .map(|c| {
            if c.is_control()
                || r#"<>:"/\|?*"#.contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                c
            }
        })
        .collect::<String>();
    Ok(format!(
        "{} [{}-{}].{}",
        stem.trim_matches([' ', '.']),
        &hash[..12],
        index,
        ext.to_ascii_lowercase()
    ))
}
fn matching_files(files: Vec<FileInfo>, patterns: &[String]) -> Result<Vec<FileInfo>> {
    if patterns.is_empty() {
        return Ok(files);
    }
    let filters = patterns
        .iter()
        .map(|p| {
            regex::RegexBuilder::new(p)
                .case_insensitive(true)
                .size_limit(1_000_000)
                .build()
                .map_err(|_| "Filtro inválido enviado pelo provedor.".to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    let matches: Vec<_> = files
        .into_iter()
        .filter(|file| filters.iter().all(|r| r.is_match(&file.name)))
        .collect();
    if matches.is_empty() {
        return Err(
            "Nenhum arquivo corresponde ao episódio solicitado. Escolha outra fonte.".into(),
        );
    }
    Ok(matches)
}
/// Legendas guardadas ao lado do vídeo, com o mesmo começo de nome.
#[cfg_attr(mesa, allow(dead_code))]
pub fn beside(video: &Path) -> Vec<stremio_core::types::resource::Subtitles> {
    let (Some(folder), Some(stem)) = (video.parent(), video.file_stem()) else {
        return vec![];
    };
    let stem = stem.to_string_lossy();
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            let rest = name.strip_prefix(&*stem)?.to_lowercase();
            let (lang, kind) = rest.rsplit_once('.')?;
            if !matches!(kind, "srt" | "ass" | "ssa" | "vtt") {
                return None;
            }
            serde_json::from_value(serde_json::json!({
                "id": name,
                "lang": lang.trim_matches('.'),
                "label": "Salva com o vídeo",
                "url": url::Url::from_file_path(&p).ok()?,
            }))
            .ok()
        })
        .collect()
}
/// Nome e tamanho de um link direto que aceita ser baixado em partes.
fn probe(address: &str, entry: &Entry) -> Option<(String, u64)> {
    // Os cabeçalhos da fonte não ficam guardados, e sem eles não há como continuar depois.
    if !(https(address) || local(address)) || entry.hints.proxy_headers.is_some() {
        return None;
    }
    let r = agent(address, Duration::from_secs(6))
        .get(address)
        .header("Range", "bytes=0-0")
        .call()
        .ok()?;
    let head = |name: &str| r.headers().get(name).and_then(|v| v.to_str().ok());
    let total: u64 = head("Content-Range")?
        .strip_prefix("bytes 0-0/")?
        .parse()
        .ok()
        .filter(|n| *n > 1_000_000)?;
    if r.status() != 206 {
        return None;
    }
    let ext = match head("Content-Type").unwrap_or_default() {
        t if t.contains("matroska") => "mkv",
        t if t.contains("webm") => "webm",
        _ => "mp4",
    };
    let link = url::Url::parse(address).ok()?;
    let last = link.path_segments()?.next_back().unwrap_or_default();
    let last = url::form_urlencoded::parse(format!("n={}", last.replace('+', "%2B")).as_bytes())
        .next()
        .map_or(String::new(), |(_, v)| v.into_owned());
    let name = entry
        .hints
        .filename
        .clone()
        .into_iter()
        .chain([last, format!("{}.{ext}", entry.name)])
        .find(|n| video(Path::new(n)))?;
    // O tamanho entra no nome para duas versões do mesmo filme não se misturarem.
    safe_name(&name, &format!("{total:012}"), 0)
        .ok()
        .map(|name| (name, total))
}
/// Conexão para um vídeo. O motor local nunca redireciona, e os outros só por HTTPS.
fn agent(address: &str, wait: Duration) -> ureq::Agent {
    let own = local(address);
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(wait))
        .timeout_recv_response(Some(wait.max(Duration::from_secs(if own {
            300
        } else {
            6
        }))))
        .timeout_per_read(Some(Duration::from_secs(if own { 300 } else { 60 })))
        .max_redirects(if own { 0 } else { 8 })
        .https_only(!own);
    let config = if own { config.proxy(None) } else { config };
    config.build().new_agent()
}
pub fn resolve(root: &Path, data: &Path, entry: Entry, source: Source) -> Result<Vec<Video>> {
    resolve_cancellable(root, data, entry, source, &AtomicBool::new(false))
}
pub fn resolve_cancellable(
    _root: &Path,
    data: &Path,
    entry: Entry,
    source: Source,
    _cancel: &AtomicBool,
) -> Result<Vec<Video>> {
    let mut file = None;
    let address = match source {
        Source::External(_) => return Err("Este link requer o navegador.".into()),
        Source::Url(u) => {
            file = probe(&u, &entry);
            u
        }
        Source::File(p) => {
            if !p.is_file() || !video(&p) {
                return Err("O vídeo local não está disponível.".into());
            }
            p.to_string_lossy().into_owned()
        }
        Source::Torrent {
            hash,
            index,
            trackers,
        } => {
            if !crate::catalog::valid_hash(&hash) {
                return Err("Identificador de torrent inválido.".into());
            }
            let dir = session(data)?;
            #[cfg(target_os = "android")]
            let (process, reply) = torrent_android::start(dir, &hash, index, &trackers, _cancel)?;
            #[cfg(not(target_os = "android"))]
            let (process, reply) = {
                let child = runtime(_root)
                    .arg(_root.join("engine.cjs"))
                    .current_dir(&dir)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|_| "Motor de torrent ausente. Confira a instalação.")?;
                let mut process = Engine {
                    child,
                    dir,
                    swarm: Arc::default(),
                };
                writeln!(
                    process.child.stdin.as_mut().unwrap(),
                    "{}",
                    serde_json::json!({"hash":hash,"index":index,"trackers":trackers})
                )
                .map_err(|_| "O motor não respondeu.")?;
                let mut input = BufReader::new(process.child.stdout.take().unwrap());
                let mut line = String::new();
                let reply: Response = loop {
                    line.clear();
                    if input.read_line(&mut line).unwrap_or(0) == 0 {
                        return Err("Sem vídeo ou sem pares. Tente outra fonte.".into());
                    }
                    if let Ok(reply) = serde_json::from_str::<Response>(&line) {
                        break reply;
                    }
                };
                // O motor segue contando como vai a conexão até ser encerrado.
                let swarm = process.swarm.clone();
                std::thread::spawn(move || {
                    for line in input.lines().map_while(std::result::Result::ok) {
                        if let (Ok(now), Ok(mut kept)) =
                            (serde_json::from_str::<Swarm>(&line), swarm.lock())
                        {
                            *kept = now;
                        }
                    }
                });
                (process, reply)
            };
            if !reply.base.starts_with("http://127.0.0.1:") {
                return Err("Motor local inválido.".into());
            }
            #[cfg(target_os = "android")]
            let entry = Entry {
                tracker_only: reply.tracker_only,
                magnet_trackers: trackers.clone(),
                ..entry
            };
            let engine = Arc::new(process);
            return matching_files(reply.files, &entry.include)?
                .into_iter()
                .map(|f| {
                    Ok(Video {
                        entry: entry.clone(),
                        address: format!("{}/{}", reply.base, f.index),
                        filename: safe_name(&f.name, &hash, f.index)?,
                        bytes: f.length,
                        engine: Some(engine.clone()),
                        torrent: Some(TorrentRef {
                            hash: hash.clone(),
                            index: f.index,
                            filename: safe_name(&f.name, &hash, f.index)?,
                            trackers: trackers.clone(),
                            url: String::new(),
                        }),
                    })
                })
                .collect();
        }
    };
    let (filename, bytes) = file.unwrap_or_default();
    Ok(vec![Video {
        entry,
        torrent: (bytes > 0).then(|| TorrentRef {
            hash: String::new(),
            index: 0,
            filename: filename.clone(),
            trackers: vec![],
            url: address.clone(),
        }),
        address,
        filename,
        bytes,
        engine: None,
    }])
}
pub fn transfer(
    v: &Video,
    folder: &Path,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<bool> {
    if !v.downloadable() || !(https(&v.address) || local(&v.address)) {
        return Err("Esta fonte só toca na hora, não dá para baixar.".into());
    }
    fs::create_dir_all(folder).map_err(|_| "Sem acesso à pasta Vídeos.")?;
    let target = folder.join(&v.filename);
    let part = folder.join(format!("{}.part", v.filename));
    if target.exists() {
        return if target.metadata().is_ok_and(|m| m.len() == v.bytes) {
            Ok(true)
        } else {
            Err("Já existe um arquivo diferente com esse nome.".into())
        };
    }
    let mut open = OpenOptions::new();
    open.create(true).append(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 1);
    let mut output = open
        .open(&part)
        .map_err(|_| "Arquivo em uso ou sem permissão.")?;
    let mut done = output
        .metadata()
        .map_err(|_| "Não foi possível ler o tamanho parcial.")?
        .len();
    if done > v.bytes {
        return Err("O arquivo parcial é maior que o vídeo.".into());
    }
    progress(done);
    if done < v.bytes {
        // Outro fio espera a rede. Assim a pausa responde mesmo sem nenhum par enviando.
        let (send, chunks) = sync_channel(8);
        let (address, total, from) = (v.address.clone(), v.bytes, done);
        std::thread::spawn(move || receive(&address, from, total, &send));
        let mut last = Instant::now();
        while done < v.bytes {
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let data: Vec<u8> = match chunks.recv_timeout(Duration::from_millis(200)) {
                Ok(data) => data?,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("O servidor interrompeu a transferência.".into());
                }
            };
            if done + data.len() as u64 > v.bytes {
                return Err("O servidor enviou dados demais.".into());
            }
            output
                .write_all(&data)
                .map_err(|_| "Falha ao gravar. Confira o espaço livre.")?;
            done += data.len() as u64;
            if last.elapsed().as_millis() > 250 {
                progress(done);
                last = Instant::now();
            }
        }
    }
    output.sync_all().map_err(|_| "Erro ao gravar o vídeo.")?;
    drop(output);
    if target.exists() {
        return Err("O destino já existe.".into());
    }
    fs::rename(&part, &target).map_err(|_| "Não foi possível concluir o arquivo.")?;
    Ok(true)
}
/// Lê o vídeo do motor local a partir de `from`. O prazo é por leitura, nunca para o filme inteiro.
fn receive(address: &str, from: u64, total: u64, send: &SyncSender<Result<Vec<u8>>>) {
    let run = || -> Result<()> {
        let mut req = agent(address, Duration::from_secs(20)).get(address);
        if from > 0 {
            req = req.header("Range", format!("bytes={from}-"));
        }
        let mut r = req
            .call()
            .map_err(|_| "A fonte não respondeu. O progresso foi mantido.")?;
        let range = format!("bytes {from}-{}/{total}", total - 1);
        if (from == 0 && r.status() != 200)
            || (from > 0
                && (r.status() != 206
                    || r.headers()
                        .get("Content-Range")
                        .is_none_or(|s| s != range.as_str())))
            || r.headers()
                .get("Content-Length")
                .and_then(|s| s.to_str().ok()?.parse::<u64>().ok())
                != Some(total - from)
        {
            return Err("Resposta incompleta. O arquivo parcial foi preservado.".into());
        }
        let mut reader = r.body_mut().as_reader();
        let mut buf = vec![0; 256 * 1024];
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|_| "A fonte parou de enviar. O progresso foi mantido.")?;
            // Quem baixa pausou ou terminou.
            if n == 0 || send.send(Ok(buf[..n].to_vec())).is_err() {
                return Ok(());
            }
        }
    };
    if let Err(m) = run() {
        let _ = send.send(Err(m));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn torrent_must_match_episode() {
        let files = || {
            vec![FileInfo {
                index: 1,
                name: "Show.S01E01.mkv".into(),
                length: 100,
            }]
        };
        assert!(matching_files(files(), &["S01E02".into()]).is_err());
        assert!(matching_files(files(), &["[".into()]).is_err());
        assert_eq!(
            matching_files(files(), &["s01e01".into()]).unwrap()[0].index,
            1
        );
    }
    #[test]
    fn saved_subtitles_stay_beside_the_video() {
        let dir = std::env::temp_dir().join(format!("kai-ao-lado-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in [
            "Filme [a-0].mp4",
            "Filme [a-0].pt.srt",
            "Filme 2.pt.srt",
            "Filme [a-0].txt",
        ] {
            fs::write(dir.join(name), "x").unwrap();
        }
        let found = beside(&dir.join("Filme [a-0].mp4"));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].lang.as_str(), found[0].url.scheme()),
            ("pt", "file")
        );
    }
    #[test]
    fn names_and_paths() {
        let h = "0123456789abcdef";
        assert_eq!(
            safe_name("../test: file.mkv", h, 3).unwrap(),
            "_test_ file [0123456789ab-3].mkv"
        );
        assert!(safe_name("clip.mp4.exe", h, 0).is_err());
    }

    /// Servidor local que entrega um byte por `gap`, como um torrent com poucos pares.
    fn drip(total: u64, gap: Duration) -> Video {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut c, _) = server.accept().unwrap();
            let mut head = [0; 4096];
            let _ = c.read(&mut head);
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n\r\n");
            for _ in 0..total {
                std::thread::sleep(gap);
                if c.write_all(b"x").is_err() {
                    return;
                }
            }
        });
        Video {
            entry: Entry::default(),
            address,
            filename: "lento.mkv".into(),
            bytes: total,
            engine: None,
            torrent: None,
        }
    }
    #[test]
    fn pause_answers_without_any_peer() {
        let folder = session(&std::env::temp_dir()).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let later = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            later.store(true, Ordering::Relaxed);
        });
        let start = Instant::now();
        let v = drip(10, Duration::from_secs(30));
        assert!(!transfer(&v, &folder, &stop, |_| ()).unwrap());
        assert!(start.elapsed() < Duration::from_secs(2));
        fs::remove_dir_all(folder).unwrap();
    }
    /// O prazo antigo valia para o arquivo inteiro e derrubava todo filme depois de 90 segundos.
    #[test]
    #[ignore = "leva 95 segundos"]
    fn long_download_finishes() {
        let folder = session(&std::env::temp_dir()).unwrap();
        let v = drip(95, Duration::from_secs(1));
        assert!(transfer(&v, &folder, &AtomicBool::new(false), |_| ()).unwrap());
        assert_eq!(fs::read(folder.join("lento.mkv")).unwrap(), vec![b'x'; 95]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "Needs the Windows Kai 4.8.0 distribution in KAI_RUNTIME"]
    fn local_peer() {
        let kai = PathBuf::from(std::env::var_os("KAI_RUNTIME").unwrap());
        let folder = session(&std::env::temp_dir()).unwrap();
        for file in ["server.js", "stremio-runtime.exe"] {
            fs::copy(kai.join(file), folder.join(file)).unwrap();
        }
        let seed = include_str!("../../tests/private-peer.cjs");
        let segment =
            |start: &str, end: &str| &seed[seed.find(start).unwrap()..seed.find(end).unwrap()];
        let stub = include_str!("test_peer.cjs").replace(
            "// INJECT_SEED",
            &format!(
                "{}\n{}",
                segment("const seed =", "vm.compileFunction"),
                segment("seed.on(", "seed.listen(")
            ),
        );
        fs::write(folder.join("test-only.cjs"), stub).unwrap();
        let launcher = include_str!("../engine.cjs").replace(
            "engine.engine = load(816);",
            "engine.engine = load(816); require('./test-only.cjs')(load,engine);",
        );
        fs::write(folder.join("engine.cjs"), launcher).unwrap();
        let clip = folder.join("test.mkv");
        assert!(
            Command::new(kai.join("ffmpeg.exe"))
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=640x360:r=24",
                    "-t",
                    "16",
                    "-c:v",
                    "mpeg4",
                    "-q:v",
                    "3"
                ])
                .arg(&clip)
                .status()
                .unwrap()
                .success()
        );
        let s = Source::Torrent {
            hash: "a".repeat(40),
            index: None,
            trackers: vec![],
        };
        let v = resolve(&folder, &folder, Entry::default(), s)
            .unwrap()
            .remove(0);
        let stop = AtomicBool::new(false);
        assert!(
            !transfer(&v, &folder, &stop, |n| if n >= 524288 {
                stop.store(true, Ordering::Relaxed)
            })
            .unwrap()
        );
        let partial = folder.join(format!("{}.part", v.filename));
        let offset = partial.metadata().unwrap().len();
        assert!(offset > 0 && offset < v.bytes);
        let mut resume = None;
        stop.store(false, Ordering::Relaxed);
        assert!(
            transfer(&v, &folder, &stop, |n| {
                resume.get_or_insert(n);
            })
            .unwrap()
        );
        assert_eq!(resume, Some(offset));
        let saved = folder.join(&v.filename);
        drop(v);
        assert_eq!(fs::read(saved.as_path()).unwrap(), fs::read(&clip).unwrap());
        assert!(!partial.exists());
        println!(
            "Resumed at {} of {} bytes",
            offset,
            clip.metadata().unwrap().len()
        );
        assert!(
            Command::new(kai.join("portable_config/mpv/mpv.exe"))
                .args([
                    "--no-config",
                    "--ao=null",
                    "--vo=null",
                    "--no-terminal",
                    "--frames=3",
                    "--"
                ])
                .arg(&saved)
                .status()
                .unwrap()
                .success()
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
