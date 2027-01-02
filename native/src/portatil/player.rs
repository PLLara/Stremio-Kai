//! No Android o vídeo roda numa tela própria (`java/app/desgracaflix/Tela.java`). A interface é a mesma
//! do player integrado.
use crate::{
    App, Event, Status,
    ajustes::{Place, Prefs},
    clock,
    media::Video,
    post,
};
use serde_json::Value;
use slint::ComponentHandle;
use std::{io, path::Path};

pub struct Player {
    pub video: Video,
    pub stopping: bool,
    pub last_saved: u64,
    pub saved_offline: bool,
    pub finished: bool,
    pub dropped: bool,
    screen: screen::Screen,
}
impl Player {
    pub fn start(
        app: &App,
        root: &Path,
        video: Video,
        prefs: &Prefs,
        _: (String, String),
    ) -> Result<Self, String> {
        let headers: Vec<(String, String)> = video
            .entry
            .hints
            .proxy_headers
            .iter()
            .filter(|_| video.engine.is_none())
            .flat_map(|h| &h.request)
            .filter(|(k, v)| ![*k, *v].iter().any(|s| s.contains(['\r', '\n'])))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let screen = screen::Screen::open(root, &video, &headers, prefs, app.get_has_next())?;
        app.set_playing(true);
        app.set_ready(false);
        app.set_controls_visible(true);
        app.set_can_download(video.downloadable());
        app.set_offline_label("".into());
        app.set_now_playing(video.entry.name.as_str().into());
        app.set_elapsed(clock(0.).into());
        app.set_length("–:––".into());
        app.set_progress(0.);
        app.set_buffering(false);
        Ok(Self {
            video,
            stopping: false,
            last_saved: 0,
            saved_offline: false,
            finished: false,
            dropped: false,
            screen,
        })
    }
    /// O Android tem a própria janelinha, aberta pela tela do vídeo.
    pub fn float(&self, _: &str, _: bool, _: Option<Place>) -> bool {
        false
    }
    pub fn dock(&self, _: &App) {}
    pub fn relayout(&self, _: &App) {}
    pub fn download_status(&self, label: &str, enabled: bool) {
        if self.video.engine.is_some() {
            self.screen.download_status(label, enabled);
        }
    }
    pub fn order(&self, _: Value, _: Option<&'static str>) {}
    pub fn show(&self, _: bool) {}
    pub fn fullscreen(&mut self, app: &App, yes: bool) {
        app.set_cinema(yes);
        app.window().set_fullscreen(yes);
    }
    pub fn update_controls(&mut self, _: &App) {}
    pub fn load_subtitle(&mut self, _: &[u8], _: &str, _: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Os controles ficam na tela do vídeo. Daqui só dá para fechá-la.
    pub fn send(&mut self, action: &str, _: f32) {
        if action == "back" && !self.stopping {
            self.stopping = true;
            self.screen.close();
            post(Event::Ended(Ok(())));
        }
    }
}
/// As legendas dos addons, com as portuguesas na frente.
fn subtitles(video: &Video) -> impl Iterator<Item = (String, &str)> {
    video.entry.subs.iter().take(40).map(|s| {
        let lang = crate::tempo::tongue(&s.lang);
        let label = s.label.as_deref().unwrap_or(&s.id);
        (
            if lang.starts_with(label) {
                lang
            } else {
                format!("{lang} · {label}").replace(['\t', '\n'], " ")
            },
            s.url.as_str(),
        )
    })
}

mod screen {
    use super::*;
    use crate::ajustes;
    use std::{
        fs,
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };
    pub struct Screen(Arc<AtomicBool>, PathBuf);
    /// A legenda a abrir sozinha: a primeira no idioma escolhido em Ajustes.
    fn first(v: &Video, wanted: &str) -> i32 {
        let codes = ajustes::codes(wanted);
        v.entry
            .subs
            .iter()
            .take(40)
            .position(|s| {
                codes
                    .split(',')
                    .any(|c| !c.is_empty() && c.eq_ignore_ascii_case(&s.lang))
            })
            .map_or(-1, |i| i as i32)
    }
    impl Screen {
        pub fn open(
            _: &Path,
            v: &Video,
            headers: &[(String, String)],
            prefs: &Prefs,
            next: bool,
        ) -> Result<Self, String> {
            let folder = crate::lugar::data().map_err(|e| e.to_string())?;
            for old in fs::read_dir(&folder).into_iter().flatten().flatten() {
                if old.file_name().to_string_lossy().starts_with("tocando") {
                    let _ = fs::remove_file(old.path());
                }
            }
            // Um nome por vídeo: uma tela antiga que demore a fechar não fala pela nova.
            let id = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_millis());
            let file = folder.join(format!("tocando-{id}.txt"));
            let headers: String = headers.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
            let subs: String = subtitles(v).map(|(l, u)| format!("{l}\t{u}\n")).collect();
            let order = serde_json::json!({
                "address": v.address,
                "torrent": v.engine.is_some(),
                "title": v.entry.name,
                "headers": headers,
                "subtitles": subs,
                "progress": file,
                "seconds": v.entry.seconds,
                "next": next,
                "jump": prefs.jump,
                "size": prefs.sub_size,
                "first": first(v, &prefs.subs),
                "haptics": prefs.haptics,
                "shake": prefs.shake,
                "flip": prefs.flip,
                "cover": crate::art::card(&folder.join("covers"), &v.entry),
            });
            if !crate::android::play(&order.to_string()) {
                return Err("Não foi possível abrir o player.".into());
            }
            let closed = Arc::new(AtomicBool::new(false));
            let stop = closed.clone();
            let path = file.clone();
            std::thread::spawn(move || {
                let mut fresh = Instant::now();
                let mut last = String::new();
                let mut floating = false;
                let mut downloads = 0;
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(400));
                    let text = fs::read_to_string(&file).unwrap_or_default();
                    if text != last {
                        fresh = Instant::now();
                        last.clone_from(&text);
                    }
                    let n: Vec<f64> = text.split(' ').filter_map(|s| s.parse().ok()).collect();
                    let [position, duration, paused, ready, end, mini, clicks] = n[..] else {
                        // A tela nunca abriu. Devolve o aplicativo em vez de esperar para sempre.
                        if fresh.elapsed().as_secs() > 15 {
                            break;
                        }
                        continue;
                    };
                    // O relatório se repete a cada segundo. Cada toque vale uma vez.
                    if clicks as u32 > downloads {
                        downloads = clicks as u32;
                        post(Event::Control("download".into(), 0.));
                    }
                    if (mini > 0.) != floating {
                        floating = mini > 0.;
                        post(Event::Floating(floating));
                    }
                    if ready > 0. || duration > 0. {
                        post(Event::Playback(Status {
                            position,
                            duration,
                            paused: paused > 0.,
                            ..Default::default()
                        }));
                    }
                    match end as u8 {
                        0 => (),
                        2 => {
                            post(Event::Finished(true));
                            break;
                        }
                        3 | 5 => {
                            let what = if end < 4. { "next" } else { "sources" };
                            post(Event::Control(what.into(), 0.));
                            return;
                        }
                        _ => break,
                    }
                    // O sistema encerrou a tela do vídeo sem avisar, e quem está à vista é o catálogo.
                    if !floating && fresh.elapsed().as_secs() > 12 && crate::android::visible() {
                        break;
                    }
                }
                if !stop.load(Ordering::Relaxed) {
                    post(Event::Ended(Ok(())));
                }
            });
            Ok(Self(closed, path))
        }
        pub fn download_status(&self, label: &str, enabled: bool) {
            // Mesmo diretório privado do relatório, um arquivo por reprodução.
            let tmp = self.1.with_extension("baixando.tmp");
            if fs::write(&tmp, format!("{}{label}", u8::from(enabled))).is_ok() {
                let _ = fs::rename(tmp, self.1.with_extension("txt.baixando"));
            }
        }
        pub fn close(&mut self) {
            self.0.store(true, Ordering::Relaxed);
            let mut name = self.1.clone().into_os_string();
            name.push(".fim");
            let _ = fs::write(name, "");
        }
    }
}
