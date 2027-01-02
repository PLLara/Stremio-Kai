//! O player dos computadores fora do Windows: o vídeo passa dentro da janela, com os mesmos controles.
use super::mpv::{self, Core, End};
use crate::{
    App, Event,
    ajustes::{Place, Prefs},
    frame,
    media::Video,
    mini,
    ordens::{FAILURES, command, setup, subtitle, subtitle_file, ticket},
    post,
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub struct Player {
    core: Arc<Core>,
    closing: Arc<AtomicBool>,
    pub video: Video,
    pub stopping: bool,
    pub last_saved: u64,
    pub saved_offline: bool,
    /// Terminou sozinho, e não porque alguém fechou.
    pub finished: bool,
    /// O fluxo acabou longe do fim: a conexão caiu.
    pub dropped: bool,
    /// Movimentos do cursor antes deste instante não contam.
    since: Instant,
    subtitles: Vec<PathBuf>,
}

/// As mesmas escolhas do MPV do Windows.
const FIXED: [(&str, &str); 15] = [
    ("config", "no"),
    ("terminal", "no"),
    ("osc", "no"),
    ("input-default-bindings", "no"),
    ("vo", "libmpv"),
    ("idle", "once"),
    ("keep-open", "no"),
    ("cache", "yes"),
    ("demuxer-max-bytes", "96MiB"),
    ("demuxer-max-back-bytes", "32MiB"),
    ("stream-buffer-size", "4MiB"),
    ("hwdec", "auto-safe"),
    ("ytdl", "no"),
    ("audio-client-name", "DESGRAÇAFLIX"),
    ("osd-color", "#FFF6E4"),
];

impl Player {
    pub fn start(
        app: &App,
        root: &Path,
        video: Video,
        prefs: &Prefs,
        tracks: (String, String),
    ) -> Result<Self, String> {
        let headers = video
            .entry
            .hints
            .proxy_headers
            .as_ref()
            .map_or(vec![], |h| h.request.iter().collect());
        if headers.iter().any(|(k, v)| {
            http::HeaderName::from_bytes(k.as_bytes()).is_err()
                || http::HeaderValue::from_str(v).is_err()
        }) {
            return Err("Cabeçalhos inválidos na fonte de vídeo.".into());
        }
        let script = root.join("player.lua").to_string_lossy().into_owned();
        let options: Vec<(&str, String)> = FIXED
            .iter()
            .map(|(k, v)| (*k, (*v).to_owned()))
            .chain(setup(app.get_volume(), prefs, &tracks))
            .chain([
                ("scripts", script),
                ("start", video.entry.seconds.to_string()),
                ("force-media-title", video.entry.name.clone()),
            ])
            .collect();
        let core = Core::new(root, &options)?;
        for (name, value) in headers {
            let header = format!("{name}: {value}");
            core.order(
                &json!(["change-list", "http-header-fields", "append", header]),
                0,
            );
        }
        app.set_playing(true);
        app.set_ready(false);
        app.set_controls_visible(true);
        app.set_can_download(video.downloadable());
        app.set_now_playing(video.entry.name.as_str().into());
        app.set_elapsed("0:00".into());
        app.set_length("–:––".into());
        app.set_progress(0.);
        app.set_paused(false);
        app.set_muted(false);
        app.set_buffering(false);
        // O endereço só vai quando a janela já tem onde desenhar.
        let open = core.clone();
        let address = video.address.clone();
        mpv::play(core.clone(), move || {
            open.order(&json!(["loadfile", address]), 0);
        });
        let closing = Arc::new(AtomicBool::new(false));
        let (heard, leaving) = (core.clone(), closing.clone());
        thread::spawn(move || {
            let End { started, late } = heard.listen(&leaving);
            if late {
                heard.order(&json!(["quit"]), 0);
            }
            post(Event::Ended(
                if leaving.load(Ordering::Relaxed) || (started && !late) {
                    Ok(())
                } else {
                    Err("Não foi possível reproduzir o vídeo. Tente outra fonte.".into())
                },
            ));
        });
        Ok(Self {
            core,
            closing,
            video,
            stopping: false,
            last_saved: 0,
            saved_offline: false,
            finished: false,
            dropped: false,
            since: Instant::now(),
            subtitles: vec![],
        })
    }
    /// Leva o vídeo para a janelinha, sem recomeçar.
    pub fn float(&self, title: &str, next: bool, place: Option<Place>) -> bool {
        let open = mini::open(title, next, place);
        if open {
            mpv::carry(mpv::Place::Mini);
        }
        open
    }
    pub fn dock(&self, _: &App) {
        mpv::carry(mpv::Place::Main);
        mini::close();
    }
    /// O vídeo é parte da interface: quem muda de tamanho ou some é ela.
    pub fn relayout(&self, _: &App) {}
    pub fn show(&self, _: bool) {}
    /// Uma ordem pronta para o MPV. Com `failure`, um erro dele vira aviso na tela.
    pub fn order(&self, command: Value, failure: Option<&'static str>) {
        self.core.order(&command, ticket(failure) as u64);
    }
    pub fn fullscreen(&mut self, app: &App, yes: bool) {
        self.since = Instant::now();
        app.set_cinema(yes);
        // Antes da primeira imagem a barra fica, para dar para voltar.
        app.set_controls_visible(!yes || !app.get_ready());
        app.window().set_fullscreen(yes);
    }
    pub fn update_controls(&mut self, app: &App) {
        if !app.get_cinema() {
            return;
        }
        let p = frame::pointer();
        let size = app.window().size().to_logical(app.window().scale_factor());
        let from_bottom = size.height - p.y;
        // Quem segura uma barra ou abriu a gaveta ainda está usando os controles.
        let busy = app.get_side() > 0 || (app.get_controls_visible() && p.pressed);
        let near = if app.get_controls_visible() {
            110.
        } else {
            35.
        };
        let moved = p
            .moved
            .is_some_and(|t| t > self.since && t.elapsed() < Duration::from_secs(3));
        let visible = busy || (moved && p.inside && (0. ..near).contains(&from_bottom));
        if visible != app.get_controls_visible() {
            app.set_controls_visible(visible);
        }
    }
    pub fn load_subtitle(&mut self, data: &[u8], lang: &str, label: &str) -> io::Result<()> {
        let path = subtitle_file(data)?;
        self.subtitles.push(path.clone());
        self.order(subtitle(&path, label, lang), Some(FAILURES[0]));
        Ok(())
    }
    pub fn send(&mut self, action: &str, value: f32) {
        if self.stopping {
            return;
        }
        // Mexer no volume tira o mudo, seja pela barra, pela roda ou pelo teclado.
        if matches!(action, "volume" | "louder" | "quieter") {
            self.order(json!(["set", "mute", "no"]), None);
        }
        let Some(command) = command(action, value) else {
            return;
        };
        self.stopping = action == "back";
        self.closing.fetch_or(self.stopping, Ordering::Relaxed);
        self.order(command, None);
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.send("back", 0.);
        mpv::stop();
        mini::close();
        for path in self.subtitles.drain(..) {
            let _ = std::fs::remove_file(path);
        }
    }
}
