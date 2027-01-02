//! BitTorrent no Android. O processo do player lê pelo loopback e o processo do
//! catálogo mantém a sessão viva enquanto houver um player ou download usando-a.
use super::{FileInfo, Response, ranges};
use crate::catalog::{Result, public_tracker, tracker, video};
use axum::{
    Router,
    body::Body,
    extract::{Path as Route, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::Response as HttpResponse,
    routing::get,
};
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListOnlyResponse,
    ManagedTorrent, Session, SessionOptions,
};
use std::{
    collections::HashMap,
    fs,
    io::SeekFrom,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt},
    net::TcpListener,
    sync::{OnceCell, oneshot},
    time::timeout,
};
use tokio_util::io::ReaderStream;

const NO_PEERS: &str = "Nenhum par respondeu a tempo. Tente outra fonte ou abra o magnet original.";
const FAILED: &str = "Não foi possível iniciar o motor de torrent. Tente novamente.";

/// O último Video solta o remetente. Isso encerra também leituras presas em pares lentos.
pub struct Engine {
    _lifetime: oneshot::Sender<()>,
}
struct Cache(PathBuf);
impl Drop for Cache {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn start(
    dir: PathBuf,
    hash: &str,
    index: Option<u32>,
    trackers: &[String],
    cancel: &AtomicBool,
) -> Result<(Engine, Response)> {
    let cache = Cache(dir);
    let mut magnet =
        url::Url::parse(&format!("magnet:?xt=urn:btih:{hash}")).map_err(|_| FAILED.to_owned())?;
    let mut public = true;
    for t in trackers.iter().filter(|t| tracker(t)).take(12) {
        let Ok(parsed) = url::Url::parse(t) else {
            continue;
        };
        public &= public_tracker(&parsed);
        magnet.query_pairs_mut().append_pair("tr", t);
    }
    let (lifetime, closed) = oneshot::channel();
    let (send, recv) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("torrent-android".into())
        .spawn(move || {
            let cache = cache;
            let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .max_blocking_threads(24)
                .enable_all()
                .build()
            else {
                let _ = send.send(Err(FAILED.into()));
                return;
            };
            let result = runtime.block_on(async {
                tokio::select! {
                    biased;
                    _ = closed => Ok(()),
                    r = serve(&cache.0, magnet.as_str(), index, public, &send) => r,
                }
            });
            if let Err(message) = result {
                let _ = send.try_send(Err(message));
            }
            // O runtime é desta sessão. Fecha sockets e tarefas antes de apagar o cache.
            runtime.shutdown_timeout(Duration::from_secs(3));
        })
        .map_err(|_| FAILED.to_owned())?;
    let engine = Engine {
        _lifetime: lifetime,
    };
    while !cancel.load(Ordering::Relaxed) {
        match recv.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return Ok((engine, result?)),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(FAILED.into()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    Err("Busca cancelada.".into())
}

struct Source {
    session: Arc<Session>,
    metadata: ListOnlyResponse,
    files: HashMap<u32, (u64, &'static str)>,
    live: OnceCell<Arc<ManagedTorrent>>,
}

async fn list(dir: &Path, magnet: &str, public: bool) -> Result<(Arc<Session>, ListOnlyResponse)> {
    let options = SessionOptions {
        dht: public.then(|| DhtSessionConfig {
            persistence: None,
            ..Default::default()
        }),
        disable_local_service_discovery: true,
        disable_upload: true,
        peer_limit: Some(32),
        runtime_worker_threads: Some(16),
        ..Default::default()
    };
    let session = Session::new_with_opts(dir.to_owned(), options)
        .await
        .map_err(|_| FAILED.to_owned())?;
    // Obter os metadados não baixa filmes nem cria arquivos do torrent.
    let options = AddTorrentOptions {
        list_only: true,
        output_folder: Some(dir.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let reply = session
        .add_torrent(AddTorrent::from_url(magnet), Some(options))
        .await
        .map_err(|_| NO_PEERS.to_owned())?;
    let AddTorrentResponse::ListOnly(meta) = reply else {
        return Err(FAILED.into());
    };
    Ok((session, meta))
}

fn content_type(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "ts" | "m2ts" => "video/mp2t",
        "mov" => "video/quicktime",
        "mpeg" | "mpg" => "video/mpeg",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "ogv" => "video/ogg",
        _ => "video/mp4",
    }
}

async fn serve(
    dir: &Path,
    magnet: &str,
    selected: Option<u32>,
    public: bool,
    send: &mpsc::SyncSender<Result<Response>>,
) -> Result<()> {
    let (session, metadata) = timeout(Duration::from_secs(60), list(dir, magnet, public))
        .await
        .map_err(|_| NO_PEERS.to_owned())??;
    let mut files = Vec::new();
    for (idx, file) in metadata.info.iter_file_details().enumerate() {
        let path = file.filename.to_pathbuf();
        let attrs = file.attrs();
        if idx >= 1024
            || attrs.symlink
            || path.as_os_str().is_empty()
            || path
                .components()
                .any(|p| !matches!(p, Component::Normal(_)))
        {
            return Err("O torrent tem uma lista de arquivos incompatível.".into());
        }
        let index = idx as u32;
        if attrs.padding || file.len == 0 || !video(&path) || selected.is_some_and(|i| i != index) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        files.push(FileInfo {
            index,
            name: name.to_owned(),
            length: file.len,
        });
    }
    if files.is_empty() {
        return Err("Nenhum vídeo compatível neste torrent.".into());
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.length));
    let tracker_only = !public || metadata.info.info().private;
    let source = Arc::new(Source {
        session,
        metadata,
        live: OnceCell::new(),
        files: files
            .iter()
            .map(|f| (f.index, (f.length, content_type(&f.name))))
            .collect(),
    });
    let socket = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| FAILED.to_owned())?;
    let addr = socket.local_addr().map_err(|_| FAILED.to_owned())?;
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| FAILED.to_owned())?;
    let key = format!("{:032x}", u128::from_le_bytes(nonce));
    let base = format!("http://{addr}/{key}");
    let app = Router::new()
        .route(&format!("/{key}/{{index}}"), get(read))
        .with_state(source);
    if send
        .send(Ok(Response {
            base,
            files,
            tracker_only,
        }))
        .is_err()
    {
        return Ok(());
    }
    axum::serve(socket, app)
        .await
        .map_err(|_| FAILED.to_owned())
}

impl Source {
    async fn open(&self) -> Result<Arc<ManagedTorrent>> {
        let opts = AddTorrentOptions {
            // Uma seleção vazia deixa as leituras do player ditarem quais peças buscar.
            // Um pacote de episódios nunca baixa a temporada inteira por conta própria.
            only_files: Some(Vec::new()),
            initial_peers: Some(self.metadata.seen_peers.clone()),
            output_folder: Some(self.metadata.output_folder.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let torrent = AddTorrent::from_bytes(self.metadata.torrent_bytes.clone());
        self.session
            .add_torrent(torrent, Some(opts))
            .await
            .ok()
            .and_then(|r| r.into_handle())
            .ok_or_else(|| FAILED.into())
    }
}

/// HEAD e intervalos independentes atendem o MediaPlayer, o avanço e a retomada do .part.
async fn read(
    State(source): State<Arc<Source>>,
    Route(index): Route<u32>,
    method: Method,
    headers: HeaderMap,
) -> std::result::Result<HttpResponse, StatusCode> {
    if headers.contains_key(header::ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let &(size, mime) = source.files.get(&index).ok_or(StatusCode::NOT_FOUND)?;
    let mut reply = HttpResponse::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store");
    let (start, end) = if let Some(value) = headers.get(header::RANGE) {
        let Some(range) = value.to_str().ok().and_then(|s| ranges::bytes(s, size)) else {
            return reply
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .body(Body::empty())
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR);
        };
        reply = reply.status(StatusCode::PARTIAL_CONTENT).header(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{size}", range.0, range.1 - 1),
        );
        range
    } else {
        (0, size)
    };
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        let handle = source
            .live
            .get_or_try_init(|| source.open())
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        let mut stream = handle
            .clone()
            .stream(index as usize)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        stream
            .seek(SeekFrom::Start(start))
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY)?;
        Body::from_stream(ReaderStream::with_capacity(
            stream.take(end - start),
            128 * 1024,
        ))
    };
    reply
        .header(header::CONTENT_LENGTH, end - start)
        .body(body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
