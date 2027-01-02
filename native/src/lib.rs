//! O mesmo aplicativo para todos os sistemas. O build.rs liga `cfg(win)`, com a moldura, o player, o cofre
//! de senhas e o som do Windows, e `cfg(mesa)`, com o que vale em qualquer computador. Sem `win` valem os
//! arquivos de `portatil`.
mod account;
mod addons;
mod ajustes;
#[cfg(target_os = "android")]
mod android;
mod art;
#[cfg(mesa)]
mod controle;
mod foco;
mod gaveta;
mod hub;
#[cfg(win)]
mod mini;
#[cfg(all(mesa, not(win)))]
#[path = "portatil/mini.rs"]
mod mini;
#[cfg(all(mesa, not(win)))]
#[path = "portatil/mpv.rs"]
mod mpv;
#[cfg(mesa)]
mod ordens;
mod painel;
mod pais;
#[cfg(win)]
mod sistema;
#[cfg(not(win))]
#[path = "portatil/sistema.rs"]
mod sistema;
mod tempo;
mod transport;
use ajustes::{Key, Prefs};
use gaveta::{Act, Sleep, Tune, Tuning};
use stremio_core::types::addon::{Descriptor, ExtraProp, ResourcePath};
use tempo::{Status, Track, clock};
mod catalog;
#[cfg(win)]
mod frame;
#[cfg(not(win))]
#[path = "portatil/frame.rs"]
mod frame;
mod lugar;
mod mascote;
#[cfg(target_os = "android")]
mod nativo;
mod quadros;
#[cfg(mesa)]
mod rede;
mod media;
#[cfg_attr(not(win), allow(dead_code))]
mod perf;
mod picker;
#[cfg(win)]
mod player;
#[cfg(all(mesa, not(win)))]
#[path = "portatil/player_mesa.rs"]
mod player;
#[cfg(not(mesa))]
#[path = "portatil/player.rs"]
mod player;
#[cfg_attr(not(win), allow(dead_code))]
mod som;
mod ui;
use catalog::{Choice, Entry, Library, Result, Source};
use media::Video;
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
#[cfg(all(mesa, not(win)))]
use ui::Mini;
use ui::{App, Card, Device, Mascots, Sound};

enum Action {
    Episode(Entry),
    Stream(Choice, std::rc::Rc<Entry>),
    Resolved(Video),
    Play(Video),
    Download(Video),
    Hub(Box<hub::Page>),
    Visit(String),
    Addons,
    Set(Key),
    Settings,
    Forget,
    Open(Entry),
    Restart(Entry),
    Series(Entry),
    Seen(Entry),
    Drop(Entry),
    Show(PathBuf),
    #[cfg(target_os = "android")]
    Gallery(PathBuf),
    Ask(Entry),
    Delete(Entry),
    Pause,
    Unqueue(String),
    Next(Entry),
    Retry(Video),
    Other(Entry),
    Data,
    Nothing,
    Folder,
    Back,
    Exit,
}
/// Qual janela do sistema respondeu.
#[derive(Clone, Copy)]
pub enum Waited {
    Folder,
    Subtitle,
    Export,
    Import,
}
#[cfg_attr(not(win), allow(dead_code))]
enum Event {
    Navigate(i32),
    /// Repete a busca que falhou. Com número, só se a tela ainda for a mesma.
    Again(Option<usize>),
    Search(String),
    Dismiss,
    Manage,
    Files,
    Save(String),
    Choose(usize, i32),
    Details(usize),
    Covers(usize, usize),
    Picture(usize),
    Refine(i32, String, i32),
    /// Diálogo, opção e modo: 0 mostra só estes, 1 esconde, 2 troca o tipo de fonte.
    Mark(i32, i32, i32),
    ClearFilters(i32),
    Sound,
    Select(usize),
    Recent(usize),
    Step(i32),
    Pin,
    PinCard(usize),
    Show,
    Toggle,
    Exit,
    /// Encerrar de verdade, pelo menu da bandeja.
    Quit,
    /// Um passo para trás: fecha o painel, volta ao início e só então sai.
    Return,
    Catalog(usize, String, Result<Vec<Entry>>),
    /// Séries guardadas, lidas em segundo plano ao abrir.
    Stored(Vec<Entry>),
    Image(art::Work, art::Pixels),
    Episodes(usize, Entry, Result<Vec<Entry>>),
    Hub(usize, Result<Box<hub::Page>>),
    Migrated(String, Descriptor),
    Synced(usize, Result<account::Account>),
    Streams(
        usize,
        Entry,
        Result<(Vec<Choice>, Vec<String>)>,
        Vec<picker::Row>,
    ),
    Addon(usize, Result<Descriptor>),
    Resolved(usize, Result<Vec<Video>>),
    Playback(Status),
    #[cfg(mesa)]
    Network(rede::Cache),
    Control(String, f32),
    /// O vídeo chegou ao fim. Falso quando o fluxo caiu no meio.
    Finished(bool),
    Ended(Result<()>),
    /// A janela já existe e faz parte do sistema.
    Attached,
    /// Um passo para trás, sem nunca sair.
    Back,
    Reveal,
    Notified,
    /// No Android, o vídeo entrou ou saiu da janelinha do sistema.
    #[cfg_attr(win, allow(dead_code))]
    Floating(bool),
    Arg(String),
    Refused(&'static str),
    Tracks(Vec<Track>),
    Chapters(Vec<(f64, String)>),
    Online(usize, Vec<stremio_core::types::resource::Subtitles>),
    SubData(usize, Result<(Vec<u8>, String, String)>),
    File(Waited, Option<PathBuf>),
    Side(usize, i32),
    RecentMenu(usize),
    FileMenu(usize),
    SeenCard(i32),
    Settings,
    Set(Key),
    Scale,
    Refresh,
    Section(i32),
    More,
    Appended(usize, Result<Vec<Entry>>),
    Browse(usize, usize),
    Country(usize),
    Dice,
    /// Um sensor, a rede ou uma tela do celular respondeu.
    #[cfg(target_os = "android")]
    Native(String, String),
    #[cfg(target_os = "android")]
    Share(usize),
    Tick,
    Fade,
    Blank(art::Work),
    Ready(String, Result<Video>),
    Air(Vec<(Entry, Vec<Entry>)>),
    PlayingToggle(Video),
    Progress(u64),
    Done(Result<bool>),
}
impl Event {
    /// Nome para o medidor de desempenho.
    fn name(&self) -> &'static str {
        match self {
            Event::Navigate(..) => "Navigate",
            Event::Search(..) => "Search",
            Event::Dismiss => "Dismiss",
            Event::Manage => "Manage",
            Event::Files => "Files",
            Event::Save(..) => "Save",
            Event::Choose(..) => "Choose",
            Event::Details(..) => "Details",
            Event::Covers(..) => "Covers",
            Event::Picture(..) => "Picture",
            Event::Refine(..) => "Refine",
            Event::Mark(..) => "Mark",
            Event::ClearFilters(..) => "ClearFilters",
            Event::Sound => "Sound",
            Event::Select(..) => "Select",
            Event::Recent(..) => "Recent",
            Event::Step(..) => "Step",
            Event::Pin => "Pin",
            Event::PinCard(..) => "PinCard",
            Event::Show => "Show",
            Event::Toggle => "Toggle",
            Event::Exit => "Exit",
            Event::Return => "Return",
            Event::Catalog(..) => "Catalog",
            Event::Image(..) => "Image",
            Event::Stored(..) => "Stored",
            Event::Episodes(..) => "Episodes",
            Event::Hub(..) => "Hub",
            Event::Migrated(..) => "Migrated",
            Event::Synced(..) => "Synced",
            Event::Streams(..) => "Streams",
            Event::Addon(..) => "Addon",
            Event::Resolved(..) => "Resolved",
            Event::Playback(..) => "Playback",
            #[cfg(mesa)]
            Event::Network(..) => "Network",
            Event::Control(..) => "Control",
            Event::Finished(..) => "Finished",
            Event::Ended(..) => "Ended",
            Event::PlayingToggle(..) => "PlayingToggle",
            Event::Progress(..) => "Progress",
            Event::Done(..) => "Done",
            _ => "Other",
        }
    }
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
/// Abre uma página no navegador do sistema.
fn visit(address: &str) -> bool {
    #[cfg(target_os = "android")]
    return android::open(address);
    #[cfg(not(target_os = "android"))]
    webbrowser::open(address).is_ok()
}
/// Roda na tela, fora do tratamento de uma tecla.
#[cfg(target_os = "android")]
fn with_app(f: impl FnOnce(&App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let app = STATE.with(|s| s.borrow().as_ref().map(|s| s.app.clone_strong()));
        if let Some(app) = app {
            f(&app);
        }
    });
}
fn post(event: Event) {
    let _ = slint::invoke_from_event_loop(move || {
        STATE.with(|s| {
            if let Some(app) = s.borrow_mut().as_mut() {
                perf::work(event.name(), || app.handle(event));
            }
        })
    });
}
struct State {
    app: App,
    root: PathBuf,
    data: PathBuf,
    videos: PathBuf,
    lib: Library,
    pool: art::Pool,
    covers: Covers,
    page: i32,
    account: Option<account::Account>,
    sync_id: usize,
    shelf: Option<hub::Shelf>,
    filter: Option<(hub::Shelf, ExtraProp)>,
    generation: usize,
    token: usize,
    hero: usize,
    entries: Vec<Entry>,
    /// Filmes e séries já lidos do disco.
    /// Filmes, séries e animes guardados para abrir na hora.
    stored: [Option<Vec<Entry>>; 3],
    /// A busca partiu da seção de animes.
    anime: bool,
    /// Títulos repetidos que a rolagem recebeu e pulou.
    repeated: usize,
    recent: Vec<Entry>,
    actions: Vec<Action>,
    picker: picker::Index,
    taste: picker::Taste,
    /// Um painel aberto espera resposta da rede.
    waiting: bool,
    requested: std::collections::HashSet<usize>,
    job: Option<Video>,
    running: bool,
    stop: Arc<AtomicBool>,
    player: Option<player::Player>,
    close_after_playback: bool,
    job_progress: u32,
    /// O que a pessoa acabou de escolher na barra, até o player confirmar.
    chosen_volume: Option<(f32, Instant)>,
    chosen_place: Option<(f32, Instant)>,
    /// Trechos carregados que a barra já mostra.
    #[cfg_attr(not(mesa), allow(dead_code))]
    loaded: Vec<(f32, f32)>,
    prefs: Prefs,
    /// O vídeo está na janelinha e o catálogo voltou a ser a tela principal.
    floating: bool,
    /// Conta os vídeos abertos. Uma resposta atrasada não vale para o seguinte.
    film: usize,
    season: Vec<Entry>,
    next: Option<Entry>,
    previous: Option<Entry>,
    /// O episódio a abrir quando o vídeo atual terminar de fechar.
    after: Option<Entry>,
    /// Título para reabrir a lista de fontes quando o player fechar.
    again: Option<Entry>,
    up_next: Option<Video>,
    want: Option<picker::Want>,
    /// Painel em que a fonte parecida é escolhida sozinha.
    auto: Option<usize>,
    /// Painel em que o vídeo começa sem perguntar.
    straight: Option<usize>,
    #[cfg(target_os = "android")]
    resolving_torrent: Option<Arc<AtomicBool>>,
    was_cinema: bool,
    /// Episódios seguidos sem ninguém mexer em nada.
    streak: u32,
    count: Option<(usize, u32, Entry)>,
    ticker: slint::Timer,
    fade: slint::Timer,
    side_acts: Vec<Act>,
    tracks: Vec<Track>,
    chapters: Vec<(f64, String)>,
    online: Vec<stremio_core::types::resource::Subtitles>,
    online_asked: bool,
    online_done: bool,
    online_now: Option<String>,
    tuning: Tuning,
    sleep: Sleep,
    /// Bytes recebidos nos últimos segundos, para a velocidade.
    speed: std::collections::VecDeque<(Instant, u64)>,
    /// Apaga o parcial assim que o download parar.
    discard: bool,
    preparing: Option<String>,
    notified: i32,
    /// Ordem e gênero escolhidos em Filmes e em Séries.
    shop: [(usize, usize); 3],
    loading: bool,
    /// Texto da última busca, para repetir igual.
    asked: String,
    complete: bool,
    awake: (bool, bool),
    #[cfg(target_os = "android")]
    phone: nativo::Phone,
}
fn read<T: serde::de::DeserializeOwned + Default>(p: &Path) -> T {
    fs::read(p)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
fn write<T: serde::Serialize>(p: &Path, v: &T) -> std::io::Result<()> {
    // Duas gravações do mesmo arquivo não podem dividir o temporário.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let temp = p.with_extension(format!("{}.new", std::process::id()));
    fs::write(&temp, serde_json::to_vec(v)?)?;
    fs::rename(temp, p)
}
/// Capas decodificadas há pouco. Voltar a uma seção não lê o disco de novo.
#[derive(Default)]
struct Covers {
    images: std::collections::HashMap<String, Image>,
    order: std::collections::VecDeque<String>,
}
impl Covers {
    const MOST: usize = 120;
    fn keep(&mut self, id: &str, image: &Image) {
        if id.is_empty() {
            return;
        }
        if self.images.insert(id.into(), image.clone()).is_none() {
            self.order.push_back(id.into());
            if self.order.len() > Self::MOST
                && let Some(old) = self.order.pop_front()
            {
                self.images.remove(&old);
            }
        }
    }
}
fn card(e: &Entry, lib: &Library, covers: &Covers, air: bool) -> Card {
    Card {
        title: e.name.as_str().into(),
        saved: lib.saved.iter().any(|s| s.id == e.id && s.kind == e.kind),
        seen: lib.seen(e),
        caption: match lib.air.get(&e.id).filter(|_| air && !e.offline()) {
            Some(text) => text.as_str().into(),
            None => e.card_meta().into(),
        },
        progress: if e.duration > 0 {
            e.seconds as f32 / e.duration as f32
        } else {
            0.
        },
        loaded: covers.images.contains_key(&e.cover()),
        cover: covers.images.get(&e.cover()).cloned().unwrap_or_default(),
    }
}
fn cards(entries: &[Entry], lib: &Library, covers: &Covers, air: bool) -> ModelRc<Card> {
    ModelRc::new(VecModel::from(
        entries
            .iter()
            .map(|e| card(e, lib, covers, air))
            .collect::<Vec<_>>(),
    ))
}
/// Seção de animes. Ela aparece depois de Séries, mas as outras já tinham número.
const ANIME: i32 = 8;
/// Filmes, séries e animes têm ordem e gênero próprios.
fn shop_of(page: i32) -> Option<usize> {
    match page {
        1 => Some(0),
        2 => Some(1),
        ANIME => Some(2),
        _ => None,
    }
}
/// Um pedaço de Filmes, Séries ou Animes na ordem e no gênero escolhidos.
fn shelf(page: i32, country: &str, order: usize, genre: usize, skip: usize) -> Result<Vec<Entry>> {
    let (kind, name) = match page {
        ANIME => (pais::Kind::Anime, ""),
        2 => (pais::Kind::Series, "series"),
        _ => (pais::Kind::Movie, "movie"),
    };
    if order == addons::COUNTRY {
        pais::popular(country, kind, genre, skip)
    } else if page == ANIME {
        addons::anime(order, genre, skip)
    } else {
        addons::shelf(name, order, genre, skip)
    }
}
/// Arquivo com os episódios de uma série, para abrir sem internet.
fn season_file(id: &str) -> Option<String> {
    let id = id.replacen("kitsu:", "kitsu-", 1);
    let safe = id.len() < 64 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    (safe && (id.starts_with("tt") || id.starts_with("kitsu-")))
        .then(|| format!("episodes-{id}.json"))
}
/// O nome do arquivo sem a marca que o torna único na pasta de downloads.
fn untagged(name: &str) -> String {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let tag = stem.rsplit_once(" [").and_then(|(rest, tag)| {
        let (hash, index) = tag.strip_suffix(']')?.split_once('-')?;
        let ours = hash.len() == 12
            && hash.bytes().all(|c| c.is_ascii_hexdigit())
            && !index.is_empty()
            && index.bytes().all(|c| c.is_ascii_digit());
        ours.then_some(rest)
    });
    tag.map_or(name.to_owned(), |rest| format!("{rest}.{ext}"))
}
/// Ordem em que as pessoas leem: "Parte 2" vem antes de "Parte 10".
fn in_order(name: &str) -> String {
    let (mut out, mut digits) = (String::new(), String::new());
    for c in name.to_lowercase().chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            out.push_str(&format!("{digits:0>12}"));
            digits.clear();
        }
        out.push(c);
    }
    out
}
fn short(s: &str) -> String {
    if s.chars().count() > 62 {
        format!("{}…", s.chars().take(61).collect::<String>())
    } else {
        s.to_owned()
    }
}
fn host(s: &str) -> String {
    url::Url::parse(s)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}
impl State {
    /// Aviso no rodapé. Some sozinho, menos enquanto algo ainda está em andamento.
    fn note(&self, s: &str) {
        self.app.set_notice(s.into());
        if s.is_empty() || s.ends_with('…') {
            self.fade.stop();
        } else {
            self.fade
                .start(slint::TimerMode::SingleShot, Duration::from_secs(9), || {
                    post(Event::Fade)
                });
        }
    }
    /// Aviso acompanhado de som.
    fn alert(&self, cue: &str, s: &str) {
        self.note(s);
        // Durante um filme o rodapé não está à vista.
        self.tell(s);
        self.cue(cue);
    }
    fn cue(&self, name: &str) {
        sound(&self.app, name);
    }
    /// Resposta que aparece dentro do painel aberto.
    fn answer(&mut self, cue: &str, s: &str) {
        self.app.set_hint(s.into());
        self.wait(false);
        self.cue(cue);
    }
    fn wait(&mut self, on: bool) {
        self.waiting = on;
    }
    fn clear_job(&self) {
        self.app.set_job("".into());
        self.app.set_job_detail("".into());
        self.app.set_job_value(-1);
    }
    fn save(&self) -> bool {
        let done = write(&self.data.join("library.json"), &self.lib).is_ok();
        if !done {
            self.alert("error", "Não foi possível salvar a biblioteca local.");
        }
        #[cfg(target_os = "android")]
        self.shelf_out();
        done
    }
    fn dismiss(&mut self) {
        self.token += 1;
        #[cfg(target_os = "android")]
        if let Some(cancel) = self.resolving_torrent.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.app.invoke_close_menus();
        self.actions.clear();
        self.app.set_dialog_id(self.token as i32);
        self.app.set_picking(false);
        self.app.set_inspecting(false);
        self.app.set_detail_image(Image::default());
        self.app.set_results(ModelRc::default());
        self.app.set_groups(ModelRc::default());
        self.app.set_filters(ModelRc::default());
        self.app.set_bar_groups(ModelRc::default());
        self.app.set_kinds(ModelRc::default());
        self.app.set_chips(ModelRc::default());
        self.app.set_filter_count(0);
        self.app.set_filter_note("".into());
        self.picker = Default::default();
        let was_open = !self.app.get_panel().is_empty();
        self.app.set_panel("".into());
        if was_open {
            match &self.player {
                Some(p) if !self.floating => p.show(self.app.get_ready()),
                _ => self.app.invoke_focus_origin(),
            }
        }

        self.filter = None;
        self.app.set_filtering(false);
        self.app.set_edit_addon(false);
        self.app.set_options(ModelRc::default());
        self.app.set_option_icons(ModelRc::default());
        self.app.set_option_heads(ModelRc::default());
        self.app.set_option_values(ModelRc::default());
        self.app.set_installed_from(-1);
        self.app.set_manifest("".into());
    }
    fn pick(&mut self, e: &Entry, items: Vec<Action>, rows: Vec<picker::Row>, episodes: bool) {
        self.wait(false);
        self.dismiss();
        self.actions = items;
        self.picker = picker::Index::new(rows, episodes, &self.taste);
        self.app.set_episode_mode(episodes);
        self.app.set_hint(
            if episodes || e.season.is_some() {
                e.info.as_str()
            } else {
                e.genres.as_str()
            }
            .into(),
        );
        self.app.set_groups(ModelRc::new(VecModel::from(
            self.picker
                .groups
                .iter()
                .map(|n| n.as_str().into())
                .collect::<Vec<slint::SharedString>>(),
        )));
        self.app.set_filters(self.picker.panel());
        self.app.set_bar_groups(self.picker.bar());
        self.app.set_kinds(self.picker.kinds());
        self.app.set_chips(self.picker.chips());
        self.app.set_total(self.picker.rows.len() as i32);
        let missing = if episodes || self.picker.rows.is_empty() {
            vec![]
        } else {
            self.picker.missing(&self.taste)
        };
        self.app.set_filter_note(
            match missing.as_slice() {
                [] => String::new(),
                [one] => format!("Nada com {one} por aqui, então esse filtro ficou de fora."),
                many => format!(
                    "Nada com {} por aqui, então esses filtros ficaram de fora.",
                    many.join(", ")
                ),
            }
            .into(),
        );
        self.cue(if episodes {
            "open-leve"
        } else if missing.is_empty() {
            "success-leve"
        } else {
            "warning-leve"
        });
        self.show_results();
        self.app.set_panel(e.name.as_str().into());
        self.app.set_picking(true);
        self.app.invoke_start_picker(self.picker.choice() as i32);
    }
    fn show_results(&self) {
        self.app.set_filter_count(self.picker.active() as i32);
        self.app.set_portuguese(self.picker.portuguese());
        self.app
            .set_results(ModelRc::new(VecModel::from(self.picker.results())));
    }
    fn keep_taste(&self) {
        if write(&self.data.join("filtros.json"), &self.taste).is_err() {
            self.alert("error", "Não foi possível guardar os filtros.")
        }
    }
    fn choosing(&self, id: i32) -> bool {
        self.app.get_dialog_id() == id && self.app.get_picking()
    }
    fn dialog(&mut self, title: &str, hint: &str, rows: Vec<(String, Action)>) {
        let (closed, waited) = (self.app.get_panel().is_empty(), self.waiting);
        // Consultas abrem o painel vazio, com a dica terminando em reticências.
        self.wait(rows.is_empty() && hint.ends_with('…'));
        self.dismiss();
        if closed {
            self.cue("open");
        } else if waited && !self.waiting {
            self.cue("open-leve");
        }
        if let Some(p) = self.player.as_ref().filter(|_| !self.floating) {
            p.show(false);
        }
        let mut names = Vec::new();
        let mut icons = Vec::new();
        for (name, a) in rows {
            icons.push(match &a {
                Action::Download(_)
                | Action::Stream(
                    Choice {
                        source: Source::Torrent { .. },
                        ..
                    },
                    _,
                ) => 1,
                Action::Hub(page) => match &**page {
                    hub::Page::Delete(_) | hub::Page::Forget(_) | hub::Page::Disconnect => 2,
                    hub::Page::Catalogs | hub::Page::Open(_) | hub::Page::Filters(_) => 8,
                    hub::Page::Official => 9,
                    hub::Page::Directory(_) => 10,
                    hub::Page::Account | hub::Page::Connect(_) | hub::Page::Sync => 11,
                    hub::Page::External(_) => 12,
                    _ => 3,
                },
                Action::Settings => 13,
                Action::Forget => 2,
                Action::Next(_) => 17,
                Action::Other(_) => 10,
                Action::Data => 4,
                Action::Nothing => 19,
                Action::Visit(_) => 12,
                Action::Addons => 3,
                Action::Folder => 4,
                Action::Exit => 5,
                Action::Back => 6,
                _ => 0,
            });
            names.push(name.into());
            self.actions.push(a);
        }
        self.app
            .set_option_icons(ModelRc::new(VecModel::from(icons)));
        self.app.set_options(ModelRc::new(VecModel::from(names)));
        self.app.set_hint(hint.into());
        self.app.set_panel(title.into());
        self.app.invoke_focus_dialog();
    }
    fn nav(&mut self, page: i32, q: String) {
        self.dismiss();
        self.shelf = None;
        self.app.set_section(page);
        self.page = page;
        self.anime = page == ANIME || (page == 5 && self.anime);
        self.repeated = 0;
        self.app.set_query(q.as_str().into());
        self.app.set_trouble(0);
        self.asked = q.clone();
        self.note("");
        self.hero = 0;
        self.loading = false;
        self.complete = !matches!(page, 0..=2 | ANIME);
        self.app.set_searching(page == 5);
        self.show_shop();
        let kind = if page == 2 { "series" } else { "movie" };
        let caption = match page {
            0 => "Em alta agora",
            1 => "Filmes",
            2 => "Séries",
            ANIME => "Animes",
            3 => "Minha lista",
            _ => "Resultados",
        };
        let title = if page == 5 {
            format!("Resultados para “{}”", q)
        } else {
            caption.into()
        };
        let list = match page {
            // Primeiro o que está no disco, depois o que ficou para ver.
            3 => {
                let mut items: Vec<_> = self
                    .lib
                    .partials
                    .iter()
                    .filter(|e| {
                        // O que está baixando agora já tem o cartão dele no alto.
                        let busy = self.at_work()
                            && self.job.as_ref().is_some_and(|j| {
                                e.pending.as_ref().is_some_and(|t| t.filename == j.filename)
                            });
                        !busy
                            && e.pending.as_ref().is_some_and(|t| {
                                self.videos.join(format!("{}.part", t.filename)).is_file()
                            })
                    })
                    .cloned()
                    .collect();
                for item in &mut items {
                    let Some(t) = &item.pending else { continue };
                    let part = self.videos.join(format!("{}.part", t.filename));
                    let have = part.metadata().map_or(0, |m| m.len());
                    item.info = format!("Parcial   •   {}", catalog::bytes(have));
                }
                items.extend(catalog::downloads(&self.videos, &self.lib.files));
                for item in &mut items {
                    if let Some(h) = self
                        .lib
                        .history
                        .iter()
                        .find(|h| h.identifier() == item.identifier() && h.kind == item.kind)
                    {
                        (item.seconds, item.duration) = (h.seconds, h.duration);
                    }
                }
                items.extend(self.lib.saved.iter().cloned());
                items
            }
            5 => {
                let mut local = self.saved_list(0);
                local.extend(self.saved_list(1));
                if self.anime {
                    local.splice(0..0, self.saved_list(2));
                }
                local.extend(self.lib.saved.clone());
                let term = q.to_lowercase();
                let mut seen = std::collections::HashSet::new();
                local.retain(|item| {
                    item.name.to_lowercase().contains(&term)
                        && seen.insert((item.kind.clone(), item.id.clone()))
                });
                local
            }
            _ => match shop_of(page) {
                Some(i) if self.shop[i] != (0, 0) => vec![],
                i => self.saved_list(i.unwrap_or(0)),
            },
        };
        self.show(list, &title);
        if page == 3 {
            return;
        }
        if self.entries.is_empty() {
            self.note(if page == ANIME {
                "Buscando os animes…"
            } else {
                "Buscando no Cinemeta…"
            });
        }
        let id = self.generation;
        if let Some((order, genre)) = shop_of(page).map(|i| self.shop[i])
            && (page == ANIME || (order, genre) != (0, 0))
        {
            self.loading = true;
            let file = self.data.join("anime.json");
            let country = self.prefs.country.clone();
            thread::spawn(move || {
                let rows = shelf(page, &country, order, genre, 0);
                if let Ok(rows) = &rows
                    && page == ANIME
                    && (order, genre) == (0, 0)
                    && !rows.is_empty()
                {
                    let _ = write(&file, rows);
                }
                post(Event::Catalog(id, title, rows))
            });
            return;
        }
        let anime = self.anime;
        let list = if q.is_empty() {
            Vec::new()
        } else {
            addons::usable(&self.descriptors())
        };
        let file = self.data.join(format!("{kind}.json"));
        thread::spawn(move || {
            let mut rows = addons::movies(kind, &q, &list);
            if anime && let Ok(mut found) = addons::anime_search(&q) {
                found.extend(rows.unwrap_or_default());
                rows = Ok(found);
            }
            if let Ok(rows) = &rows
                && q.is_empty()
                && !rows.is_empty()
            {
                let _ = write(&file, rows);
            }
            post(Event::Catalog(id, title, rows));
        });
    }
    /// Há um download em andamento ou esperando a rede.
    fn at_work(&self) -> bool {
        #[cfg(target_os = "android")]
        let held = self.phone.held;
        #[cfg(not(target_os = "android"))]
        let held = false;
        self.running || held
    }
    /// Minha lista aberta no que já foi baixado.
    fn downloads(&mut self) {
        self.app.set_part(2);
        self.nav(3, String::new());
    }
    /// Mostra a mesma seção com os dados novos. Em Minha lista a rolagem e a busca ficam como estão.
    fn reload(&mut self) {
        let (at, query) = (self.app.get_scroll_offset(), self.app.get_query());
        self.nav(self.page, String::new());
        if self.page == 3 {
            self.app.set_query(query);
            self.app.invoke_scroll_to(at);
        }
    }
    /// Um download mudou. Só redesenha quando a lista está à vista.
    fn relist(&mut self) {
        if self.page == 3 && self.app.get_panel().is_empty() && !self.app.get_playing() {
            self.reload();
        }
    }
    fn saved_list(&mut self, which: usize) -> Vec<Entry> {
        let file = self
            .data
            .join(["movie.json", "series.json", "anime.json"][which]);
        self.stored[which]
            .get_or_insert_with(|| read(&file))
            .clone()
    }
    fn show(&mut self, list: Vec<Entry>, caption: &str) {
        self.entries = list;
        self.generation += 1;
        self.pool.clear(self.generation);
        self.recent = if self.page == 0 {
            self.lib.recent(30)
        } else {
            vec![]
        };
        self.app.set_heading(caption.into());
        let files = self.entries.iter().take_while(|e| e.offline()).count();
        self.app
            .set_files(if self.page == 3 { files as i32 } else { 0 });
        self.app.set_entries(cards(
            &self.entries,
            &self.lib,
            &self.covers,
            self.page == 3,
        ));
        self.app
            .set_recent(cards(&self.recent, &self.lib, &self.covers, false));
        self.app.invoke_reset_scroll();
        self.feature(0);
        for (i, e) in self.recent.iter().enumerate() {
            if self.covers.images.contains_key(&e.cover()) {
                continue;
            }
            self.pool.queue(art::Work {
                epoch: self.generation,
                index: -2 - i as i32,
                id: e.cover(),
                address: if e.poster.is_empty() {
                    e.background.clone()
                } else {
                    e.poster.clone()
                },
            });
        }
        self.requested.clear();
        self.load_covers(0, 42);
    }
    const SPARE: usize = 120;
    fn load_covers(&mut self, start: usize, end: usize) {
        for i in self.pool.trim(start, end) {
            self.requested.remove(&i);
        }
        let cards = self.app.get_entries();
        // Longe da tela a capa sai da memória. Ela continua no disco e volta ao rolar.
        let (from, to) = (start.saturating_sub(Self::SPARE), end + Self::SPARE);
        let far: Vec<usize> = self
            .requested
            .iter()
            .copied()
            .filter(|i| !(from..to).contains(i))
            .collect();
        for i in far {
            self.requested.remove(&i);
            if let Some(mut card) = cards.row_data(i).filter(|c| c.loaded) {
                card.cover = Image::default();
                card.loaded = false;
                cards.set_row_data(i, card);
            }
        }
        for i in start..end.min(self.entries.len()) {
            if !self.requested.insert(i) {
                continue;
            }
            let e = &self.entries[i];
            if let Some(image) = self.covers.images.get(&e.cover()) {
                if let Some(mut card) = cards.row_data(i).filter(|c| !c.loaded) {
                    card.cover = image.clone();
                    card.loaded = true;
                    cards.set_row_data(i, card);
                }
                continue;
            }
            self.pool.queue(art::Work {
                epoch: self.generation,
                index: i as i32,
                id: e.cover(),
                address: e.poster.clone(),
            });
        }
    }
    fn feature(&mut self, i: usize) {
        self.hero = i;
        let app = &self.app;
        app.set_show_hero(!self.entries.is_empty() && matches!(self.page, 0..=2 | ANIME));
        app.set_feature_index(i as i32);
        if !app.get_show_hero() {
            app.set_previous_art(Image::default());
            app.set_artwork(Image::default());
            return;
        }
        if app.get_show_art() {
            app.set_previous_art(app.get_artwork());
        }
        app.set_show_art(false);
        if let Some(e) = self.entries.get(i) {
            app.set_genres(e.genres.as_str().into());
            app.set_title_text(e.name.as_str().into());
            app.set_long_title(e.name.chars().count() > 23);
            let (meta, rating) = e.info.rsplit_once("   •   IMDb ").unwrap_or((&e.info, ""));
            app.set_meta(meta.into());
            app.set_rating(rating.into());
            let plot = e.plot.trim();
            app.set_plot(
                if plot
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case("Plot unknown")
                    || plot == "N/A"
                {
                    "".into()
                } else {
                    plot.into()
                },
            );
            app.set_pinned(
                self.lib
                    .saved
                    .iter()
                    .any(|item| item.id == e.id && item.kind == e.kind),
            );
            app.set_cta(
                if e.kind == "series" {
                    "Ver episódios"
                } else {
                    "Ver fontes"
                }
                .into(),
            );
            if e.background.is_empty() {
                app.set_previous_art(Image::default());
            }
            self.pool.queue(art::Work {
                epoch: self.generation,
                index: -1,
                id: e.id.clone(),
                address: e.background.clone(),
            });
        }
    }
    fn artwork(&mut self, w: art::Work, im: art::Pixels) {
        if w.epoch != self.generation {
            return;
        }
        let image = Image::from_rgb8(im);
        if w.index <= art::STILL {
            let i = (art::STILL - w.index) as usize;
            if matches!(self.actions.get(i), Some(Action::Episode(e)) if e.episode == w.id) {
                self.picker.still(i, image.clone());
                let rows = self.app.get_results();
                if let Some(n) = rows.iter().position(|r| r.original == i as i32)
                    && let Some(mut row) = rows.row_data(n)
                {
                    row.thumb = image;
                    row.pictured = true;
                    rows.set_row_data(n, row);
                }
            }
        } else if w.index == -1 {
            if self.entries.get(self.hero).is_some_and(|e| e.id == w.id) {
                self.app.set_artwork(image);
                self.app.set_show_art(true);
            }
        } else {
            let (model, index) = if w.index < 0 {
                (self.app.get_recent(), (-2 - w.index) as usize)
            } else {
                (self.app.get_entries(), w.index as usize)
            };
            if w.index >= 0 && self.app.get_inspecting() && self.app.get_detail_index() == w.index {
                self.app.set_detail_image(image.clone());
            }
            self.covers.keep(&w.id, &image);
            if let Some(mut card) = model.row_data(index) {
                card.cover = image;
                card.loaded = true;
                model.set_row_data(index, card);
            }
        }
    }
    fn open(&mut self, mut e: Entry) {
        self.streak = 0;
        if e.local.is_none() && e.kind == "torrent" && e.missing_tracker() {
            self.alert("warning", "Cole o magnet original para retomar.");
            return;
        }
        if let Some(t) = e
            .pending
            .clone()
            .filter(|t| !t.ready() || e.missing_tracker())
        {
            // Um link direto não fica guardado. Com a mesma fonte o arquivo segue de onde parou.
            e.pending = None;
            if e.id.is_empty() {
                self.drop_partial(&t.filename);
                self.save();
                self.downloads();
                self.alert(
                    "warning",
                    "O endereço deste download não fica guardado. Cole o link de novo.",
                );
                return;
            }
            self.sources(e);
            self.app.set_hint(
                "Escolha a mesma fonte e Baixar: o arquivo continua de onde parou.".into(),
            );
            return;
        }
        if let Some(t) = &e.pending {
            // Retomar não precisa perguntar de novo se é para assistir ou baixar.
            let name = t.filename.clone();
            self.dismiss();
            self.enqueue(&name, true);
            return;
        }
        if let Some(old) = self
            .lib
            .history
            .iter()
            .find(|old| old.identifier() == e.identifier() && old.kind == e.kind)
        {
            e.seconds = old.seconds;
        }
        if let Some(file) = e.local.clone() {
            self.recall_season(&e);
            self.resolve(e, Source::File(file));
            return;
        }
        if e.kind == "torrent" && catalog::valid_hash(&e.id) && e.provider.is_empty() {
            let source = painel::torrent(&e);
            self.resolve(e, source);
            return;
        }
        let list = addons::usable(&self.descriptors());
        let custom = list.iter().any(|d| {
            d.manifest
                .is_resource_supported(&ResourcePath::without_extra("meta", &e.kind, &e.id))
        });
        let needs_meta = e.kind == "series"
            || custom
            || e.id.starts_with("kitsu:")
            || !e.videos.is_empty()
            || !e.default_video.is_empty();
        if needs_meta && e.inline.is_empty() {
            self.dialog(&e.name, "Carregando detalhes…", vec![]);
            let id = self.token;
            let cache = season_file(&e.id)
                .filter(|_| !custom && e.kind == "series")
                .map(|name| self.data.join(name));
            thread::spawn(move || {
                let mut result = addons::metadata(&e, &list);
                if let Some(file) = cache {
                    if let Ok(items) = &result
                        && !items.is_empty()
                    {
                        let _ = write(&file, items);
                    } else {
                        let saved: Vec<Entry> = read(&file);
                        if !saved.is_empty() {
                            result = Ok(saved);
                        }
                    }
                }
                post(Event::Episodes(id, e, result));
            });
        } else {
            self.sources(e);
        }
    }
    fn sources(&mut self, mut e: Entry) {
        if e.episode.is_empty() {
            e.episode = e.default_video.clone();
        }
        if let Some(h) = self
            .lib
            .history
            .iter()
            .find(|h| h.identifier() == e.identifier() && h.kind == e.kind)
        {
            e.seconds = h.seconds;
        }
        let list = addons::usable(&self.descriptors());
        if list.is_empty() && e.inline.is_empty() {
            let mut rows = vec![("Adicionar addon".into(), Action::Addons)];
            if !cfg!(target_os = "android") {
                rows.push(("Ver baixados".into(), Action::Folder));
            }
            self.dialog(
                &e.name,
                "Adicione um complemento de vídeo ou cole um magnet na busca.",
                rows,
            );
            return;
        }
        self.dialog(&e.name, "Consultando os addons…", vec![]);
        let id = self.token;
        let service = self.lib.service;
        thread::spawn(move || {
            let result = addons::streams(&e, &list, service);
            let rows = result.as_ref().map_or(vec![], |(list, _)| {
                picker::Row::streams(list, e.season.is_some())
            });
            post(Event::Streams(id, e, result, rows));
        });
    }
    fn resolve(&mut self, e: Entry, s: Source) {
        self.dialog(
            &e.name,
            if matches!(s, Source::Torrent { .. }) {
                "Procurando pares e arquivos do torrent. Pode levar até um minuto…"
            } else {
                "Abrindo a fonte…"
            },
            vec![],
        );
        #[cfg(not(mesa))]
        let cancel = Arc::new(AtomicBool::new(false));
        #[cfg(target_os = "android")]
        if matches!(s, Source::Torrent { .. }) {
            self.resolving_torrent = Some(cancel.clone());
        }
        let id = self.token;
        if matches!(s, Source::File(_)) {
            self.straight = Some(id);
        }
        let root = self.root.clone();
        let data = self.data.clone();
        #[cfg(not(mesa))]
        let list = addons::usable(&self.descriptors());
        thread::spawn(move || {
            #[cfg(mesa)]
            let result = media::resolve(&root, &data, e, s);
            // No Android as legendas vão junto com o vídeo, procuradas ao mesmo tempo que ele.
            #[cfg(not(mesa))]
            let result = thread::scope(|scope| {
                // O MPV acha sozinho a legenda guardada ao lado. O player do Android não.
                let mut beside = match &s {
                    Source::File(p) => media::beside(p),
                    _ => vec![],
                };
                let subs = scope.spawn(|| {
                    if e.kind == "torrent" {
                        e.subs.clone()
                    } else {
                        addons::subtitles(&e, &list)
                    }
                });
                let mut rows = media::resolve_cancellable(&root, &data, e.clone(), s, &cancel)?;
                beside.extend(subs.join().unwrap_or_default());
                for v in &mut rows {
                    v.entry.subs = beside.clone();
                }
                Ok(rows)
            });
            post(Event::Resolved(id, result))
        });
    }
    fn options(&mut self, v: Video) {
        if !v.downloadable() {
            self.play(v);
            return;
        }
        self.dialog(
            &v.entry.name.clone(),
            &format!(
                "{}  •  {}",
                short(&untagged(&v.filename)),
                catalog::bytes(v.bytes)
            ),
            vec![
                ("Assistir agora".into(), Action::Play(v.clone())),
                ("Baixar para assistir depois".into(), Action::Download(v)),
            ],
        );
    }
    fn play(&mut self, v: Video) {
        self.dismiss();
        if let Some(p) = self.player.as_mut() {
            // Fecha o atual primeiro. O novo começa quando ele terminar de sair.
            self.up_next = Some(v);
            p.send("back", 0.);
            return;
        }
        self.note("");
        self.film += 1;
        self.tuning = Tuning {
            sub_size: self.prefs.sub_size,
            sub_pos: self.prefs.sub_pos,
            ..Default::default()
        };
        self.tracks.clear();
        self.chapters.clear();
        self.online.clear();
        (self.online_asked, self.online_done, self.online_now) = (false, false, None);
        if matches!(self.sleep, Sleep::End) {
            self.sleep = Sleep::Off;
        }
        let today = chrono::Local::now().date_naive();
        self.next = catalog::following(&self.season, &v.entry, 1, today);
        self.previous = catalog::following(&self.season, &v.entry, -1, today);
        self.app.set_has_next(self.next.is_some());
        self.app.set_chapters(ModelRc::default());
        self.app.set_skip_label("".into());
        self.app.set_ends_at("".into());
        self.app.set_seconds(0.);
        self.app.set_net_speed("".into());
        self.app.set_net_reserve("".into());
        self.app.set_loaded(ModelRc::default());
        self.loaded.clear();
        self.app.set_side(0);
        let most = if self.prefs.boost { 150. } else { 100. };
        self.chosen_volume = None;
        self.chosen_place = None;
        self.app
            .set_volume(self.lib.volume.unwrap_or(100.).clamp(0., most));
        let tracks = self.kept_tracks(&v.entry.id);
        match player::Player::start(&self.app, &self.root, v, &self.prefs, tracks) {
            Ok(mut p) => {
                // Até a primeira imagem aparecer.
                self.wait(true);
                p.saved_offline = p.video.downloadable() && self.saved_offline(&p.video);
                if std::mem::take(&mut self.was_cinema) {
                    p.fullscreen(&self.app, true);
                }
                self.player = Some(p);
                self.sync_download();
            }
            Err(e) => self.alert("error", &e),
        }
    }
    fn sync_download(&self) {
        let Some(p) = &self.player else {
            return;
        };
        if !p.video.downloadable() {
            return;
        }
        let same = self
            .job
            .as_ref()
            .is_some_and(|v| v.filename == p.video.filename);
        let label = if p.saved_offline {
            "Salvo".to_string()
        } else if same && self.running {
            if self.stop.load(Ordering::Relaxed) {
                "Pausando…".into()
            } else {
                format!("Pausar  ·  {}%", self.job_progress)
            }
        } else if same {
            "Retomar".into()
        } else if self.lib.queue.contains(&p.video.filename) {
            "Na fila".into()
        } else {
            "Baixar".into()
        };
        let enabled =
            !p.saved_offline && !(same && self.stop.load(Ordering::Relaxed) && self.running);
        #[cfg(target_os = "android")]
        if self.app.get_offline_label().as_str() != label
            || self.app.get_download_enabled() != enabled
        {
            p.download_status(&label, enabled);
        }
        self.app.set_offline_label(label.into());
        self.app.set_download_enabled(enabled);
    }
    fn control(&mut self, action: &str, value: f32) {
        let open = !self.app.get_panel().is_empty();
        let Some(p) = self.player.as_mut() else {
            // Sem vídeo, a tecla de tocar continua o último.
            if action == "pause" && !open && !frame::focused() {
                sistema::show();
            }
            return;
        };
        if p.stopping {
            return;
        }
        // Com um painel por cima do vídeo só valem as teclas de mídia.
        if open && !self.floating && !matches!(action, "pause" | "back" | "dock") {
            return;
        }
        self.streak = 0;
        let jump = self.prefs.jump as f32;
        match action {
            "audio" => self.side(1),
            "subtitles" => self.side(2),
            "options" => self.side(if value < 0. { -1 } else { 3 }),
            "mini" => self.float(),
            "dock" => self.dock(),
            "fullscreen" => {
                if self.floating {
                    self.dock();
                } else {
                    p.fullscreen(&self.app, !self.app.get_cinema());
                }
            }
            "escape" if self.app.get_side() > 0 => self.side(-1),
            "escape" if self.app.get_cinema() => p.fullscreen(&self.app, false),
            "escape" | "back" => p.send("back", 0.),
            "next" | "previous" => {
                let to = if action == "next" {
                    &self.next
                } else {
                    &self.previous
                };
                if let Some(e) = to.clone() {
                    self.after = Some(e);
                    p.send("back", 0.);
                } else {
                    self.tell("Não há outro episódio aqui");
                }
            }
            "sources" => {
                let e = p.video.entry.clone();
                self.save_position();
                self.up_next = None;
                self.after = None;
                if let Some(p) = self.player.as_mut() {
                    p.send("back", 0.);
                }
                // Abre a lista assim que o player fechar, no mesmo ponto.
                self.again = Some(e);
            }
            "skip" if self.app.get_skip_label().is_empty() => (),
            "slower" => self.tune(Tune::Speed, -1),
            "faster" => self.tune(Tune::Speed, 1),
            "shot" => self.shot(),
            "download" if p.video.downloadable() && self.app.get_download_enabled() => {
                post(Event::PlayingToggle(p.video.clone()))
            }
            "download" => (),
            "forward" | "rewind" => p.send(action, jump),
            _ => {
                // A tela muda já. Um estado antigo que ainda esteja a caminho não desfaz a escolha.
                match action {
                    "volume" => {
                        self.chosen_volume = Some((value, Instant::now()));
                        self.app.set_volume(value);
                        self.app.set_muted(false);
                    }
                    "seek" if p.video.entry.duration > 0 => {
                        self.chosen_place = Some((value, Instant::now()));
                        self.app.set_progress(value);
                        self.app.set_elapsed(
                            clock(f64::from(value) * p.video.entry.duration as f64).into(),
                        );
                    }
                    _ => (),
                }
                p.send(action, value)
            }
        }
    }
    /// Solta o vídeo numa janelinha e devolve o catálogo.
    fn float(&mut self) {
        if self.floating || !self.app.get_ready() {
            return;
        }
        self.side(-1);
        let Some(p) = self.player.as_mut() else {
            return;
        };
        if self.app.get_cinema() {
            p.fullscreen(&self.app, false);
        }
        if !p.float(&p.video.entry.name, self.next.is_some(), self.prefs.mini) {
            self.tell("Não foi possível soltar o vídeo");
            return;
        }
        self.floating = true;
        self.app.set_playing(false);
        self.app.invoke_hold_focus();
        if matches!(self.page, 0 | 3) {
            self.reload();
        }
    }
    fn dock(&mut self) {
        if !self.floating || self.player.is_none() {
            return;
        }
        self.keep_mini();
        self.dismiss();
        self.floating = false;
        self.app.set_playing(true);
        self.app.set_controls_visible(true);
        if let Some(p) = &self.player {
            p.dock(&self.app);
        }
        sistema::show();
    }
    /// Lembra onde a janelinha estava.
    fn keep_mini(&mut self) {
        #[cfg(mesa)]
        if let Some(place) = mini::place()
            && self.prefs.mini != Some(place)
        {
            self.prefs.mini = Some(place);
            self.save_prefs();
        }
    }
    fn shot(&mut self) {
        let Some(p) = &self.player else { return };
        let folder = self
            .videos
            .parent()
            .map_or_else(|| self.videos.clone(), |v| v.join("DESGRAÇAFLIX imagens"));
        let name: String = p
            .video
            .entry
            .name
            .chars()
            .filter(|c| c.is_alphanumeric() || " -".contains(*c))
            .take(60)
            .collect();
        let at = chrono::Local::now().format("%Y-%m-%d %Hh%Mm%S");
        let file = folder.join(format!("{} {at}.jpg", name.trim()));
        if fs::create_dir_all(&folder).is_err() {
            self.tell("Não foi possível salvar a imagem");
            return;
        }
        p.order(
            serde_json::json!(["screenshot-to-file", file, "subtitles"]),
            Some("Não foi possível salvar a imagem."),
        );
        self.tell("Imagem salva em Vídeos › DESGRAÇAFLIX imagens");
    }
    /// Cada arquivo de um torrent com vários vídeos guarda o próprio ponto.
    fn single_out(&self, v: &mut Video) {
        let name = untagged(&v.filename);
        let (Some(t), e) = (&v.torrent, &mut v.entry) else {
            return;
        };
        if e.kind != "torrent" || !e.provider.is_empty() || !e.episode.is_empty() {
            return;
        }
        e.episode = format!("{}:{}", t.hash, t.index);
        e.name = name;
        e.seconds = self
            .lib
            .history
            .iter()
            .find(|h| h.kind == e.kind && h.identifier() == e.episode)
            .map_or(0, |h| h.seconds);
    }
    fn save_position(&mut self) {
        let Some(p) = self.player.as_mut() else {
            return;
        };
        let mut e = p.video.entry.clone();
        if e.id.is_empty() || !self.app.get_ready() || self.prefs.private {
            return;
        }
        p.last_saved = e.seconds;
        e.pending = None;
        self.lib
            .history
            .retain(|h| h.identifier() != e.identifier() || h.kind != e.kind);
        if e.duration > 0 && e.seconds >= 3 {
            self.lib.history.insert(0, e);
        }
        self.lib.history.truncate(200);
        self.save();
    }
    /// Um título visto até o fim sai de "Continuar" e dá lugar ao episódio seguinte.
    fn complete(&mut self, e: &Entry) {
        if e.id.is_empty() || self.prefs.private {
            return;
        }
        self.lib.watched.insert(e.stamp());
        self.lib.forget(e);
        let today = chrono::Local::now().date_naive();
        if let Some(next) = catalog::following(&self.season, e, 1, today) {
            self.lib.history.insert(0, next);
        }
    }
    /// Um episódio aberto pelo arquivo usa a lista guardada da série.
    fn recall_season(&mut self, e: &Entry) {
        if e.season.is_none() || self.season.first().is_some_and(|s| s.id == e.id) {
            return;
        }
        if let Some(name) = season_file(&e.id) {
            self.season = read(&self.data.join(name));
        }
    }
    /// Abre outro episódio com a fonte mais parecida com a atual, ou o arquivo baixado.
    fn follow(&mut self, e: Entry) {
        self.stop_count();
        let ready = self
            .lib
            .files
            .iter()
            .find(|(_, f)| f.identifier() == e.identifier() && f.kind == e.kind)
            .map(|(name, _)| self.videos.join(name))
            .filter(|p| p.is_file());
        if let Some(file) = ready {
            self.resolve(e, Source::File(file));
            return;
        }
        self.sources(e);
        self.auto = self.want.is_some().then_some(self.token);
    }
    fn stop_count(&mut self) {
        self.count = None;
        self.ticker.stop();
    }
    /// Contagem para o próximo episódio. Qualquer escolha cancela.
    fn offer(&mut self, next: Entry) {
        self.streak += 1;
        let tired = self.streak > 3;
        let title = [next.code(), next.info.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        self.dialog(
            if tired {
                "Ainda tem alma aí?"
            } else {
                "Próximo episódio"
            },
            &title,
            vec![
                ("Assistir agora".into(), Action::Next(next.clone())),
                ("Parar por aqui".into(), Action::Back),
            ],
        );
        if !tired {
            self.count = Some((self.token, 9, next));
            self.ticker
                .start(slint::TimerMode::Repeated, Duration::from_secs(1), || {
                    post(Event::Tick)
                });
            self.handle(Event::Tick);
        }
    }
    fn ended(&mut self, result: Result<()>) {
        let result = self.finish(result);
        // Uma troca de vídeo não passa pelo catálogo.
        if let Some(v) = self.up_next.take() {
            self.play(v);
            return;
        }
        if let Some(e) = self.again.take() {
            self.want = None;
            self.sources(e);
            return;
        }
        if let Some(e) = self.after.take() {
            self.follow(e);
            return;
        }
        if std::mem::take(&mut self.close_after_playback) {
            post(Event::Exit);
            return;
        }
        let Some((e, finished, error, floated)) = result else {
            return;
        };
        let calm = self.app.get_panel().is_empty();
        if calm && matches!(self.page, 0 | 3) {
            self.reload();
        }
        if let Some(m) = error {
            if floated && !calm {
                self.alert("error", &m);
                return;
            }
            let mut rows = vec![("Tentar de novo".into(), Action::Retry(e.clone()))];
            if !e.entry.id.is_empty() && e.entry.local.is_none() && e.entry.kind != "torrent" {
                rows.push((
                    "Escolher outra fonte".into(),
                    Action::Other(e.entry.clone()),
                ));
            }
            rows.push(("Voltar ao catálogo".into(), Action::Back));
            self.dialog("O vídeo parou", &m, rows);
            self.cue("error");
            return;
        }
        self.note("");
        self.cue("close");
        let stop = matches!(self.sleep, Sleep::End);
        if finished
            && self.prefs.autoplay
            && !stop
            && calm
            && let Some(next) = self.next.take()
        {
            self.offer(next);
        }
    }
    /// Guarda a posição e solta o player. Devolve o vídeo, se acabou sozinho, e o erro.
    fn finish(&mut self, result: Result<()>) -> Option<(Video, bool, Option<String>, bool)> {
        self.save_position();
        self.keep_mini();
        let mut p = self.player.take()?;
        let ready = self.app.get_ready();
        let e = p.video.entry.clone();
        // Quem sai nos créditos também viu o filme.
        let near = e.duration > 600 && e.seconds as f64 > e.duration as f64 * 0.95;
        let finished = p.finished && result.is_ok();
        if ready && (finished || near) {
            self.complete(&e);
        }
        if !self.prefs.private {
            self.save();
        }
        let chained = self.up_next.is_some() || self.after.is_some() || finished;
        if self.app.get_cinema() {
            self.was_cinema = chained;
            p.fullscreen(&self.app, false);
        } else {
            self.was_cinema = false;
        }
        let dropped = p.dropped;
        let floated = std::mem::take(&mut self.floating);
        let video = p.video.clone();
        drop(p);
        self.wait(false);
        if !floated {
            self.dismiss();
        }
        self.app.set_side(0);
        self.app.set_playing(false);
        self.app.set_ready(false);
        self.app.invoke_hold_focus();
        self.app.window().request_redraw();
        self.power();
        let error = match result {
            Err(m) => Some(m),
            _ if dropped => {
                Some("A conexão caiu antes do fim. O ponto onde parou ficou guardado.".into())
            }
            _ => None,
        };
        Some((video, finished, error, floated))
    }
    /// O computador não dorme com filme passando nem com download em andamento.
    fn power(&mut self) {
        let film = self.player.is_some() && !self.app.get_paused();
        // O Windows manda as teclas de mídia direto para a janela. Os outros perguntam quem está tocando.
        #[cfg(all(mesa, not(win)))]
        sistema::playing(
            self.player.as_ref().map(|p| p.video.entry.name.as_str()),
            self.app.get_paused(),
        );
        let now = (self.running, film);
        if self.awake != now {
            self.awake = now;
            sistema::awake(now.0, now.1);
        }
    }

    // ---- Downloads ----

    /// Existe inteiro na pasta, e não só um arquivo com o mesmo nome.
    fn saved_offline(&self, v: &Video) -> bool {
        self.videos
            .join(&v.filename)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == v.bytes)
    }
    fn keep_partial(&mut self, v: &Video) {
        let Some(t) = &v.torrent else { return };
        let mut partial = v.entry.clone();
        partial.pending = Some(t.clone());
        (partial.seconds, partial.duration) = (0, 0);
        self.lib
            .partials
            .retain(|e| e.pending.as_ref().is_some_and(|a| a.filename != t.filename));
        self.lib.partials.insert(0, partial);
        if !self.lib.queue.contains(&t.filename) {
            self.lib.queue.push(t.filename.clone());
        }
    }
    /// Põe um parcial na fila. Com `first`, ele começa já se nada estiver baixando.
    fn enqueue(&mut self, name: &str, first: bool) {
        self.lib.queue.retain(|q| q != name);
        if first && !self.running {
            self.lib.queue.insert(0, name.into());
        } else {
            self.lib.queue.push(name.into());
        }
        self.save();
        if self.running || self.preparing.is_some() {
            self.alert(
                "success-leve",
                "Na fila. Começa quando o download atual terminar.",
            );
        } else {
            self.advance();
        }
    }
    /// Começa o próximo da fila, sem abrir painel nenhum.
    fn advance(&mut self) {
        if self.running || self.preparing.is_some() {
            return;
        }
        let found = self.lib.queue.iter().find_map(|q| {
            self.lib
                .partials
                .iter()
                .find(|e| {
                    !e.missing_tracker()
                        && e.pending
                            .as_ref()
                            .is_some_and(|t| t.filename == *q && t.ready())
                })
                .cloned()
        });
        let Some(mut e) = found else {
            self.lib.queue.clear();
            sistema::progress(None, false);
            return;
        };
        #[cfg(target_os = "android")]
        if let Some(why) = self.barred() {
            self.wait_network(why);
            return;
        }
        let Some(t) = e.pending.take() else { return };
        let name = t.filename.clone();
        self.preparing = Some(name.clone());
        self.name_job(&e, &name);
        self.app.set_job("Procurando quem tem este arquivo…".into());
        self.app.set_job_detail("".into());
        self.app.set_job_action("".into());
        self.app.set_job_value(0);
        let (root, data) = (self.root.clone(), self.data.clone());
        thread::spawn(move || {
            let result = media::resolve(&root, &data, e, t.source()).and_then(|rows| {
                rows.into_iter()
                    .find(|v| v.filename == name)
                    .ok_or("O torrent não tem mais este arquivo.".into())
            });
            post(Event::Ready(name, result));
        });
    }
    /// O cartão do download leva o título e a capa do vídeo. Um arquivo solto leva o próprio nome.
    fn name_job(&self, e: &Entry, file: &str) {
        let title = match (e.name.as_str(), e.season, e.number) {
            ("", ..) => untagged(file),
            (name, Some(s), Some(n)) => format!("{name}   •   S{s:02}E{n:02}"),
            (name, ..) => name.to_owned(),
        };
        self.app.set_job_title(short(&title).into());
        let cover = self.covers.images.get(&e.cover()).cloned();
        self.app.set_job_art(cover.unwrap_or_default());
    }
    fn download(&mut self, v: Video) {
        self.dismiss();
        if self.saved_offline(&v) {
            self.alert("success-leve", "Este vídeo já está baixado, em Minha lista.");
            return;
        }
        if self.running && self.job.as_ref().is_some_and(|j| j.filename == v.filename) {
            return;
        }
        let part = self.videos.join(format!("{}.part", v.filename));
        let need = v
            .bytes
            .saturating_sub(part.metadata().map_or(0, |m| m.len()));
        // No Android as peças verificadas ficam em cache até fechar a sessão.
        // Na retomada só o trecho ausente volta a ocupar espaço nesse cache.
        #[cfg(target_os = "android")]
        let need = if v.engine.is_some() {
            need.saturating_mul(2)
        } else {
            need
        };
        let free = sistema::free_space(&self.videos);
        #[cfg(target_os = "android")]
        let free = free.or_else(|| sistema::free_space(&self.data));
        if free.is_some_and(|n| n < need.saturating_add(200_000_000)) {
            self.lib.queue.retain(|q| q != &v.filename);
            self.save();
            self.alert(
                "error",
                &format!(
                    "Libere espaço para o download. Ele pode precisar de até {} com os arquivos temporários.",
                    catalog::bytes(need)
                ),
            );
            if !self.lib.queue.is_empty() {
                self.advance();
            }
            return;
        }
        self.keep_partial(&v);
        self.save();
        if self.running || self.preparing.is_some() {
            self.sync_download();
            self.alert(
                "success-leve",
                "Na fila. Começa quando o download atual terminar.",
            );
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(why) = self.barred() {
            self.name_job(&v.entry, &v.filename);
            if !self.lib.queue.contains(&v.filename) {
                self.lib.queue.insert(0, v.filename.clone());
            }
            self.job = Some(v);
            self.wait_network(why);
            self.alert(
                "warning-leve",
                &format!("Na fila. {why}"),
            );
            return;
        }
        self.running = true;
        self.discard = false;
        self.speed.clear();
        self.job_progress = 0;
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        let folder = self.videos.clone();
        self.job = Some(v.clone());
        self.sync_download();
        self.power();
        self.app.set_job_action("Pausar".into());
        self.app.set_job("Preparando o download…".into());
        self.name_job(&v.entry, &v.filename);
        self.relist();
        self.app.set_job_detail("".into());
        self.app.set_job_value(0);
        sistema::progress(Some(0), false);
        thread::spawn(move || {
            post(Event::Done(media::transfer(&v, &folder, &stop, |n| {
                post(Event::Progress(n))
            })))
        });
    }
    fn pause(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = &self.job {
            let name = j.filename.clone();
            self.lib.queue.retain(|q| *q != name);
        }
        self.sync_download();
        self.app.set_job("Pausando…".into());
        self.app.set_job_detail("".into());
        self.app.set_job_action("".into());
    }
    fn progressed(&mut self, n: u64) {
        let Some(v) = &self.job else { return };
        let now = Instant::now();
        self.speed.push_back((now, n));
        while self.speed.len() > 2
            && self
                .speed
                .front()
                .is_some_and(|(t, _)| now - *t > Duration::from_secs(8))
        {
            self.speed.pop_front();
        }
        let (first, had) = self.speed[0];
        let time = (now - first).as_secs_f64();
        let rate = if time > 1. {
            n.saturating_sub(had) as f64 / time
        } else {
            0.
        };
        self.job_progress = ((100.0 * n as f64 / v.bytes as f64) as u32).min(99);
        let mut detail = format!("{} de {}", catalog::bytes(n), catalog::bytes(v.bytes));
        if rate >= 1. {
            detail += &format!(
                "   ·   {}/s   ·   {}",
                catalog::bytes(rate as u64),
                media::left((v.bytes - n) as f64 / rate,)
            );
        }
        let waiting = self.lib.queue.len().saturating_sub(1);
        if waiting > 0 {
            detail += &format!("   ·   mais {waiting} na fila");
        }
        let name = short(&v.filename);
        sistema::progress(Some(self.job_progress), false);
        sistema::tip(&format!("DESGRAÇAFLIX · baixando {}%", self.job_progress));
        self.sync_download();
        self.app.set_job_value(self.job_progress as i32);
        self.app.set_job(format!("{name}   ·   {detail}").into());
        self.app.set_job_detail(detail.into());
    }
    fn done(&mut self, result: Result<bool>) {
        self.running = false;
        self.power();
        self.finished(result);
        // Com mais um na fila, a barra segue direto para ele.
        #[cfg(target_os = "android")]
        if self.phone.held {
            return;
        }
        if !self.running && self.preparing.is_none() {
            sistema::progress(None, false);
            sistema::tip("DESGRAÇAFLIX");
        }
    }
    fn finished(&mut self, result: Result<bool>) {
        let Some(mut v) = self.job.take() else { return };
        v.engine = None;
        let name = v.filename.clone();
        if std::mem::take(&mut self.discard) && !matches!(result, Ok(true)) {
            let _ = fs::remove_file(self.videos.join(format!("{name}.part")));
            self.drop_partial(&name);
            self.clear_job();
            self.save();
            self.relist();
            self.alert("success-leve", "Download cancelado e apagado.");
            self.advance();
            return;
        }
        match result {
            Ok(true) => {
                if let Some(p) = self.player.as_mut().filter(|p| p.video.filename == name) {
                    p.saved_offline = true;
                }
                let mut file = v.entry.clone();
                file.pending = None;
                (file.seconds, file.duration) = (0, 0);
                self.lib.files.insert(name.clone(), file);
                self.drop_partial(&name);
                self.save();
                self.clear_job();
                self.app.set_job_action("".into());
                self.keep_subtitle(&v);
                self.relist();
                // Com a janela em segundo plano, a deixa chama de volta.
                self.cue(if frame::focused() {
                    "success-forte"
                } else {
                    "notify"
                });
                self.tell("Download concluído");
                self.announce("Download concluído", &v.entry.name.clone(), 4);
                self.advance();
            }
            #[cfg(target_os = "android")]
            other if self.phone.held || (other.is_err() && self.barred().is_some()) => {
                // Foi a rede, não a pessoa nem o arquivo. Ele volta sozinho.
                self.lib.queue.retain(|q| *q != name);
                self.lib.queue.insert(0, name);
                self.save();
                self.job = Some(v);
                match self.barred() {
                    Some(why) => self.wait_network(why),
                    None => self.release(),
                }
                return;
            }
            other => {
                let failed = other.is_err();
                let message = other
                    .err()
                    .unwrap_or_else(|| "Download pausado. O arquivo parcial foi mantido.".into());
                self.lib.queue.retain(|q| *q != name);
                self.save();
                self.job = Some(v);
                self.app.set_job_detail("".into());
                self.app.set_job(message.as_str().into());
                self.app.set_job_action("Retomar".into());
                self.relist();
                if failed {
                    self.cue("error");
                    self.tell(&message);
                    self.announce("O download parou", &message, 4);
                    // Um arquivo com problema não segura os outros da fila.
                    if !self.lib.queue.is_empty() {
                        self.advance();
                    }
                }
            }
        }
        self.sync_download();
    }
    /// A legenda em português vai para o lado do vídeo, com o nome que o MPV procura sozinho.
    fn keep_subtitle(&self, v: &Video) {
        if !self.prefs.keep_subs || v.entry.id.is_empty() || v.entry.kind == "torrent" {
            return;
        }
        let list = addons::usable(&self.descriptors());
        let (e, file) = (v.entry.clone(), self.videos.join(&v.filename));
        thread::spawn(move || {
            let subs = addons::subtitles(&e, &list);
            let Some(s) = subs.iter().find(|s| {
                ajustes::codes("pt")
                    .split(',')
                    .any(|c| c.eq_ignore_ascii_case(&s.lang))
            }) else {
                return;
            };
            let Ok(data) = catalog::get(s.url.as_str(), 6_000_000) else {
                return;
            };
            let kind = if data.windows(9).any(|w| w == b"Dialogue:") {
                "ass"
            } else if data.starts_with(b"WEBVTT") {
                "vtt"
            } else if data.windows(3).any(|w| w == b"-->") {
                "srt"
            } else {
                return;
            };
            let _ = fs::write(file.with_extension(format!("pt.{kind}")), data);
        });
    }
    fn quit(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.save_position();
        self.keep_window();
        let _ = slint::quit_event_loop();
    }
    /// Lembra o tamanho e o lugar da janela.
    fn keep_window(&mut self) {
        #[cfg(mesa)]
        {
            self.keep_mini();
            if !self.app.get_cinema()
                && let Some(place) = sistema::place(sistema::window())
            {
                self.prefs.window = Some(place);
            }
        }
        self.save_prefs();
    }

    // ---- Filmes e Séries ----

    fn show_shop(&self) {
        let Some((order, genre)) = shop_of(self.page).map(|i| &self.shop[i]) else {
            return;
        };
        let anime = self.page == ANIME;
        let list = |names: Vec<String>| {
            ModelRc::new(VecModel::from(
                names
                    .iter()
                    .map(|n| n.as_str().into())
                    .collect::<Vec<slint::SharedString>>(),
            ))
        };
        let orders: &[&str] = if anime {
            &addons::ANIME_ORDERS
        } else {
            &addons::ORDERS
        };
        self.app
            .set_orders(list(orders.iter().map(|o| (*o).to_owned()).collect()));
        self.app.set_genre_names(list(if anime {
            addons::anime_genres(*order)
        } else {
            addons::genres(*order)
        }));
        if *order == addons::COUNTRY && self.app.get_countries().row_count() == 0 {
            self.app.set_countries(list(
                pais::COUNTRIES.iter().map(|c| c.1.to_owned()).collect(),
            ));
        }
        self.app
            .set_country_index(pais::index(&self.prefs.country) as i32);
        self.app.set_by_country(*order == addons::COUNTRY);
        self.app.set_order_index(*order as i32);
        self.app.set_genre_index(*genre as i32);
    }
    fn more(&mut self) {
        if self.loading || self.complete || self.entries.is_empty() || self.entries.len() > 900 {
            return;
        }
        let id = self.generation;
        let skip = self.entries.len();
        if self.page == 6 {
            let Some(shelf) = self.shelf.clone().filter(hub::Shelf::pages) else {
                self.complete = true;
                return;
            };
            self.loading = true;
            thread::spawn(move || {
                let next = shelf.offset + skip;
                let s = shelf.page(next);
                post(Event::Appended(
                    id,
                    addons::catalog_page(&s.request, &s.provider),
                ));
            });
            return;
        }
        let (order, genre) = shop_of(self.page).map_or((0, 0), |i| self.shop[i]);
        let (page, country) = (self.page, self.prefs.country.clone());
        let skip = skip + self.repeated;
        self.loading = true;
        thread::spawn(move || {
            post(Event::Appended(
                id,
                shelf(page, &country, order, genre, skip),
            ));
        });
    }
    fn append(&mut self, rows: Vec<Entry>) {
        let came = rows.len();
        let rows: Vec<Entry> = rows
            .into_iter()
            .filter(|r| {
                !self
                    .entries
                    .iter()
                    .any(|e| e.id == r.id && e.kind == r.kind)
            })
            .collect();
        self.repeated += came - rows.len();
        if rows.is_empty() {
            // Uma página pode repetir só o que já estava aqui. Procura mais adiante.
            if shop_of(self.page).is_some() && came > 0 && self.repeated < 400 {
                self.more();
            } else {
                self.complete = true;
            }
            return;
        }
        let model = self.app.get_entries();
        let Some(list) = model.as_any().downcast_ref::<VecModel<Card>>() else {
            return;
        };
        list.extend(rows.iter().map(|e| card(e, &self.lib, &self.covers, false)));
        self.entries.extend(rows);
    }
    fn mark_seen(&mut self, i: i32) {
        let row = (-1 - i) as usize;
        let e = if i >= 0 {
            self.entries.get(i as usize).cloned()
        } else if let Some(Action::Episode(e)) = self.actions.get(row) {
            Some(e.clone())
        } else {
            None
        };
        let Some(e) = e else { return };
        let seen = !self.lib.seen(&e);
        if seen {
            self.lib.watched.insert(e.stamp());
        } else {
            self.lib.watched.remove(&e.stamp());
        }
        self.save();
        self.cue(if seen {
            "toggle-liga"
        } else {
            "toggle-desliga"
        });
        if i >= 0 {
            let cards = self.app.get_entries();
            if let Some(mut card) = cards.row_data(i as usize) {
                card.seen = seen;
                cards.set_row_data(i as usize, card);
            }
        } else if let Some(r) = self.picker.rows.get_mut(row) {
            r.set_seen(seen);
            let list = self.app.get_results();
            if let Some(n) = list.iter().position(|r| r.original == row as i32)
                && let Some(mut r) = list.row_data(n)
            {
                (r.seen, r.watched) = (seen, 0.);
                list.set_row_data(n, r);
            }
        }
    }
    fn choose(&mut self, i: usize) {
        if i >= self.actions.len() {
            return;
        }
        match &self.actions[i] {
            Action::Visit(link) => {
                if !visit(link) {
                    let text = format!("Não consegui abrir o navegador. O endereço é {link}");
                    self.app.set_hint(text.into());
                    self.cue("error");
                }
                return;
            }
            // Os ajustes ficam abertos enquanto a pessoa muda uma coisa e outra.
            Action::Set(key) => {
                let key = *key;
                self.set(key);
                return;
            }
            Action::Nothing => return,
            Action::Stream(c, _) if !matches!(c.source, Source::External(_)) => {
                self.want = self.picker.rows.get(i).map(|r| picker::Want::of(c, r));
            }
            _ => (),
        }
        // Keep the code and retry action visible while authorization is pending.
        if let Action::Hub(page) = &self.actions[i]
            && let hub::Page::Read(code) = &**page
        {
            self.hub(hub::Page::Read(code.clone()));
            return;
        }
        let a = self.actions.remove(i);
        self.dismiss();
        match a {
            Action::Episode(e) => self.sources(e),
            Action::Hub(page) => self.hub(*page),
            Action::Visit(_) => (),
            Action::Set(_) | Action::Nothing => (),
            Action::Settings => self.settings(),
            Action::Forget => self.forget_all(),
            Action::Open(e) | Action::Next(e) if e.pending.is_some() => self.open(e),
            Action::Next(e) => self.follow(e),
            Action::Open(e) => self.open(e),
            Action::Restart(e) => {
                for h in &mut self.lib.history {
                    if h.identifier() == e.identifier() && h.kind == e.kind {
                        h.seconds = 0;
                    }
                }
                self.open(e);
            }
            Action::Series(mut e) => {
                e.episode.clear();
                (e.season, e.number, e.seconds, e.duration) = (None, None, 0, 0);
                // O nome do cartão traz o episódio. A lista quer só o da série.
                if let Some((name, _)) = e.name.clone().split_once(" · T") {
                    e.name = name.into();
                }
                self.open(e);
            }
            Action::Seen(e) => {
                self.recall_season(&e);
                self.complete(&e);
                self.save();
                self.reload();
            }
            Action::Drop(e) => {
                self.lib.forget(&e);
                self.save();
                self.nav(self.page, String::new());
            }
            #[cfg(target_os = "android")]
            Action::Gallery(file) => self.to_gallery(&file),
            Action::Show(file) => {
                if !sistema::reveal(&file) {
                    self.alert("error", "Não foi possível abrir a pasta.");
                }
            }
            Action::Ask(e) => self.ask_delete(e),
            Action::Delete(e) => self.delete(e),
            Action::Pause => self.pause(),
            Action::Unqueue(name) => {
                self.lib.queue.retain(|q| *q != name);
                self.save();
                self.reload();
            }
            Action::Retry(mut v) => {
                // Do ponto em que parou.
                if let Some(h) = self
                    .lib
                    .history
                    .iter()
                    .find(|h| h.identifier() == v.entry.identifier() && h.kind == v.entry.kind)
                {
                    v.entry.seconds = h.seconds;
                }
                self.play(v);
            }
            Action::Other(e) => self.sources(e),
            Action::Data => self.open_data(),
            Action::Stream(c, e) => {
                if let Source::External(url) = c.source {
                    self.hub(hub::Page::External(url));
                    return;
                }
                let mut e = std::rc::Rc::unwrap_or_clone(e);
                e.hints = c.hints;
                e.subs = c.subtitles;
                e.include = c.include;
                self.resolve(e, c.source);
            }
            Action::Play(v) => self.play(v),
            Action::Download(v) => self.download(v),
            Action::Resolved(v) => self.options(v),
            Action::Addons => self.addons(),
            Action::Folder => self.downloads(),
            Action::Exit => self.quit(),
            Action::Back => {}
        }
    }
    fn toggle_saved(&mut self, index: usize) {
        let Some(e) = self.entries.get(index).cloned() else {
            return;
        };
        let saved = self
            .lib
            .saved
            .iter()
            .any(|item| item.id == e.id && item.kind == e.kind);
        if saved {
            self.lib
                .saved
                .retain(|item| item.id != e.id || item.kind != e.kind);
        } else {
            self.lib.saved.insert(0, e);
        }
        self.save();
        self.cue(if saved {
            "toggle-desliga"
        } else {
            "toggle-liga"
        });
        if self.page == 3 {
            self.reload();
            return;
        }
        if self.hero == index {
            self.app.set_pinned(!saved);
        }
        let cards = self.app.get_entries();
        if let Some(mut card) = cards.row_data(index) {
            card.saved = !saved;
            cards.set_row_data(index, card);
        }
    }
    fn handle(&mut self, msg: Event) {
        match msg {
            Event::Navigate(4) => self.downloads(),
            Event::Navigate(7) => {
                if let Some(s) = self.shelf.clone() {
                    self.hub(hub::Page::Filters(s));
                }
            }
            Event::Navigate(page) => self.nav(page, String::new()),
            Event::Search(q) => {
                let q = &*catalog::scheme(q.trim());
                let lower = q.to_lowercase();
                if q.is_empty() {
                    self.nav(0, "".into())
                } else if lower.starts_with("magnet:") {
                    self.app.set_query("".into());
                    match catalog::magnet(q) {
                        Ok((e, s)) => self.resolve(e, s),
                        Err(m) => self.alert("error", &m),
                    }
                } else if lower.contains("://") || catalog::local(q) {
                    self.app.set_query("".into());
                    if q.ends_with("/manifest.json")
                        || q.ends_with("/stremio/v1")
                        || q.starts_with("stremio://")
                    {
                        self.addons();
                        self.app.set_manifest(q.into())
                    } else if catalog::https(q) || catalog::local(q) {
                        self.resolve(
                            Entry {
                                name: "Vídeo online".into(),
                                ..Default::default()
                            },
                            Source::Url(q.into()),
                        );
                    } else {
                        self.alert(
                            "warning",
                            "Este endereço não serve. Use um link https:// sem usuário nem senha.",
                        );
                    }
                } else {
                    if !self.prefs.private {
                        self.lib.searches.retain(|s| s.to_lowercase() != lower);
                        self.lib.searches.insert(0, q.into());
                        self.lib.searches.truncate(12);
                        self.save();
                    }
                    let past: Vec<slint::SharedString> = self
                        .lib
                        .searches
                        .iter()
                        .filter(|s| s.to_lowercase() != lower)
                        .take(6)
                        .map(|s| s.as_str().into())
                        .collect();
                    self.app.set_searches(ModelRc::new(VecModel::from(past)));
                    self.nav(5, q.into())
                }
            }
            Event::Catalog(id, caption, list) if id == self.generation => {
                self.app.set_searching(false);
                self.loading = false;
                match list {
                    Ok(mut rows) => {
                        let shop = shop_of(self.page);
                        let plain = shop.map_or(self.page != 5, |i| self.shop[i] == (0, 0));
                        if plain && !rows.is_empty() {
                            self.stored[shop.unwrap_or(0)] = Some(rows.clone());
                        }
                        if self.page == 5 {
                            // O que já estava na lista da pessoa não some quando a rede responde.
                            for old in &self.entries {
                                if !rows.iter().any(|r| r.id == old.id && r.kind == old.kind) {
                                    rows.push(old.clone());
                                }
                            }
                        }
                        let same = rows.len() == self.entries.len()
                            && rows.iter().zip(&self.entries).all(|(a, b)| a.id == b.id);
                        // Não troca a lista debaixo de quem já está mexendo nela.
                        let still = self.hero == 0
                            && self.app.get_panel().is_empty()
                            && self.app.get_scroll_offset() > -40.;
                        if self.entries.is_empty() || (!same && still && !rows.is_empty()) {
                            self.show(rows, &caption);
                        }
                        if self.entries.is_empty() {
                            self.app.set_trouble(2);
                            self.alert("warning-leve", "Nenhum resultado. Tente outro título.");
                        } else {
                            self.note("");
                        }
                    }
                    Err(m) => {
                        if self.entries.is_empty() {
                            // Nas tentativas automáticas o aviso já está na tela.
                            let known = self.app.get_trouble() == 1;
                            self.app.set_trouble(1);
                            let here = self.generation;
                            thread::spawn(move || {
                                thread::sleep(Duration::from_secs(12));
                                post(Event::Again(Some(here)));
                            });
                            if !known {
                                self.alert("error", &format!("{m} Confira sua conexão."));
                            }
                        } else {
                            self.note("Exibindo o catálogo salvo no dispositivo.")
                        }
                    }
                }
            }
            Event::Again(when) => {
                let idle = self.app.get_panel().is_empty()
                    && !self.app.get_playing()
                    && self.app.get_query() == self.asked.as_str();
                match when {
                    Some(id) if id != self.generation => {}
                    // Com a pessoa ocupada, pergunta de novo depois.
                    Some(id) if !idle => {
                        thread::spawn(move || {
                            thread::sleep(Duration::from_secs(12));
                            post(Event::Again(Some(id)));
                        });
                    }
                    _ => {
                        self.nav(self.page, self.asked.clone());
                        // Sozinho, o aviso fica na tela até a internet responder.
                        if when.is_some() && self.entries.is_empty() {
                            self.app.set_searching(false);
                            self.app.set_trouble(1);
                        }
                    }
                }
            }
            Event::Stored(rows) => {
                self.stored[1].get_or_insert(rows);
            }
            Event::Image(w, im) => self.artwork(w, im),
            Event::Select(n) => {
                if let Some(e) = self.entries.get(n).cloned() {
                    self.open(e)
                }
            }
            Event::Recent(n) => {
                if let Some(e) = self.recent.get(n).cloned() {
                    self.open(e)
                }
            }
            Event::Step(d) => {
                if !self.entries.is_empty() {
                    self.feature(
                        (self.hero as i32 + d).rem_euclid(self.entries.len() as i32) as usize
                    )
                }
            }
            Event::Pin => self.toggle_saved(self.hero),
            Event::PinCard(i) => self.toggle_saved(i),
            Event::Show => {
                if let Some(e) = self.entries.get(self.hero).cloned() {
                    self.open(e)
                }
            }
            Event::Dismiss => {
                let open = !self.app.get_panel().is_empty();
                self.wait(false);
                self.dismiss();
                if open {
                    self.cue("close");
                }
            }
            Event::Sound => {
                // Normal, baixo, mudo.
                let level = (self.app.get_sound() + 2) % 3;
                self.app.set_sound(level);
                som::set_level(level);
                self.cue("toggle-liga");
                self.note(match level {
                    0 => "Sons da interface desligados.",
                    1 => "Sons da interface em volume baixo.",
                    _ => "Sons da interface em volume normal.",
                });
                if write(&self.data.join("som.json"), &level).is_err() {
                    self.alert("error", "Não foi possível guardar o volume.");
                }
            }
            Event::Manage => self.addons(),
            Event::Files => {
                if fs::create_dir_all(&self.videos).is_err() || lugar::open(&self.videos).is_err() {
                    self.alert("error", "Não foi possível abrir a pasta Vídeos.");
                }
            }
            Event::Covers(i, end) => self.load_covers(i, end),
            Event::Picture(i) => {
                if let Some(Action::Episode(e)) = self.actions.get(i)
                    && self.picker.ask(i)
                {
                    self.pool.queue(art::Work {
                        epoch: self.generation,
                        index: art::STILL - i as i32,
                        id: e.episode.clone(),
                        address: e.background.clone(),
                    });
                }
            }
            Event::Details(i) => {
                if let Some(e) = self.entries.get(i).cloned() {
                    self.dialog(&e.name, &e.info, vec![]);
                    self.app.set_detail_index(i as i32);
                    self.app.set_detail_image(
                        self.app.get_entries().row_data(i).unwrap_or_default().cover,
                    );
                    self.app.set_detail_plot(
                        if e.plot.is_empty() {
                            "Sinopse indisponível."
                        } else {
                            &e.plot
                        }
                        .into(),
                    );
                    self.app.set_detail_info(
                        [e.genres, e.people]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n")
                            .into(),
                    );
                    self.app.set_detail_action(
                        if e.kind == "series" {
                            "Ver episódios"
                        } else {
                            "Ver fontes"
                        }
                        .into(),
                    );
                    self.app.set_inspecting(true);
                    self.app.invoke_focus_detail();
                }
            }
            Event::Choose(i, id) if self.app.get_dialog_id() == id => self.choose(i),
            Event::Refine(id, q, choice) if self.choosing(id) => {
                self.picker.refine(&q, choice);
                if !self.app.get_episode_mode() && self.taste.sort != self.picker.choice() {
                    self.taste.sort = self.picker.choice();
                    self.keep_taste();
                }
                self.show_results();
            }
            Event::Mark(id, i, mode) if self.choosing(id) => {
                if mode == 2 {
                    self.picker.only(i, &mut self.taste);
                } else {
                    self.picker.mark(i as usize, mode == 1, &mut self.taste);
                }
                self.keep_taste();
                self.show_results();
                if self.app.get_results().row_count() == 0 {
                    self.cue("warning-leve");
                }
            }
            Event::ClearFilters(id) if self.choosing(id) => {
                self.picker.clear(&mut self.taste);
                self.app.set_filter_note("".into());
                self.keep_taste();
                self.show_results();
            }
            Event::Save(u) => {
                if let Some((s, p)) = self.filter.clone() {
                    if !u.trim().is_empty() {
                        self.hub(hub::Page::Filters(s.with(&p, Some(u.trim().to_owned()))));
                    }
                } else {
                    self.verify(u);
                }
            }
            Event::Hub(id, result) if id == self.token => match result {
                Ok(page) => {
                    let token = self.token;
                    self.hub(*page);
                    // Um painel novo já resolveu a própria espera.
                    if self.token == token {
                        self.wait(false);
                    }
                }
                Err(m) => self.answer("error", &m),
            },
            Event::Synced(id, result) if id == self.sync_id && self.account.is_some() => {
                match result {
                    Ok(account) => match account.save(&self.data) {
                        Ok(()) => {
                            self.account = Some(account);
                            // Não apaga um endereço que a pessoa está colando.
                            if self.app.get_panel() == "Addons"
                                && self.app.get_manifest().is_empty()
                                && !self.waiting
                            {
                                self.addons();
                                self.app.set_hint("Lista da conta atualizada.".into());
                            }
                        }
                        Err(m) => self.note(&m),
                    },
                    Err(_) => {
                        let message = "Sem conexão com a conta. Mantivemos os addons da última sincronização.";
                        if self.app.get_panel() == "Addons" {
                            self.app.set_hint(message.into());
                        } else {
                            self.note(message);
                        }
                    }
                }
            }
            Event::Migrated(url, d) => {
                if self.lib.addons.contains(&url) {
                    self.lib.addons.retain(|a| a != &url);
                    self.register(d);
                    self.save();
                }
            }
            Event::Addon(id, result) if id == self.token => match result {
                Err(m) => self.answer("error", &m),
                Ok(d) if d.manifest.behavior_hints.configuration_required => {
                    self.hub(hub::Page::Preview(d))
                }
                Ok(d) => {
                    let name = d.manifest.name.clone();
                    self.register(d);
                    let kept = self.save();
                    self.wait(false);
                    self.addons();
                    if !kept {
                        self.answer(
                            "error",
                            "O addon funciona agora, mas não consegui guardá-lo no disco.",
                        );
                        return;
                    }
                    self.answer(
                        "success",
                        &format!("{name} está instalado. Abra Catálogos ou selecione um título."),
                    );
                }
            },
            Event::Episodes(id, e, result) if id == self.token => {
                if let Ok(list) = &result
                    && list.iter().any(|v| v.season.is_some())
                {
                    self.season = list.clone();
                }
                match result {
                    Ok(mut list) if !e.episode.is_empty() => {
                        if let Some(i) = list.iter().position(|v| v.identifier() == e.identifier())
                        {
                            self.sources(list.remove(i));
                        } else {
                            self.sources(e);
                        }
                    }
                    Ok(mut list)
                        if !e.default_video.is_empty()
                            && list.iter().any(|v| v.identifier() == e.default_video) =>
                    {
                        let i = list
                            .iter()
                            .position(|v| v.identifier() == e.default_video)
                            .unwrap();
                        self.sources(list.remove(i));
                    }
                    Ok(mut list) if list.len() == 1 && e.kind != "series" => {
                        self.sources(list.remove(0))
                    }
                    Ok(list) if !list.is_empty() => {
                        let rows = list
                            .iter()
                            .enumerate()
                            .map(|(i, v)| {
                                let part = self
                                    .lib
                                    .history
                                    .iter()
                                    .find(|h| h.identifier() == v.identifier() && h.duration > 0)
                                    .map_or(0., |h| h.seconds as f32 / h.duration as f32);
                                picker::Row::episode(i, v).progress(self.lib.seen(v), part)
                            })
                            .collect();
                        self.pick(
                            &e,
                            list.into_iter().map(Action::Episode).collect(),
                            rows,
                            true,
                        )
                    }
                    // Uma série não tem fonte própria: sem a lista não há o que procurar.
                    _ if e.kind == "series" && e.episode.is_empty() => {
                        self.dialog(
                            &e.name.clone(),
                            "Não consegui carregar os episódios. Confira a conexão e os addons.",
                            vec![
                                ("Tentar de novo".into(), Action::Open(e)),
                                ("Gerenciar addons".into(), Action::Addons),
                            ],
                        );
                        self.cue("warning");
                    }
                    _ => self.sources(e),
                }
            }
            Event::Streams(id, mut e, result, rows) if id == self.token => {
                e.videos.clear();
                e.inline.clear();
                match result {
                    Ok((list, late)) if !list.is_empty() => {
                        let auto = self.auto.take() == Some(id);
                        if auto
                            && let Some(i) = self.want.as_ref().and_then(|w| w.best(&list, &rows))
                            && let Some(c) = list.get(i).cloned()
                        {
                            e.hints = c.hints;
                            e.subs = c.subtitles;
                            e.include = c.include;
                            self.resolve(e, c.source);
                            self.straight = Some(self.token);
                            return;
                        }
                        let e = std::rc::Rc::new(e);
                        let items = list
                            .into_iter()
                            .map(|c| Action::Stream(c, e.clone()))
                            .collect();
                        self.pick(&e, items, rows, false);
                        if !late.is_empty() {
                            let more = late.len().saturating_sub(3);
                            let mut names = late.into_iter().take(3).collect::<Vec<_>>().join(", ");
                            if more > 0 {
                                names += &format!(" e mais {more}");
                            }
                            self.app
                                .set_hint(format!("Sem resposta de {names}.").into());
                        }
                    }
                    other => {
                        self.wait(false);
                        self.dialog(
                            &e.name,
                            &other.err().unwrap_or_else(|| {
                                "Nenhuma fonte compatível para este título.".into()
                            }),
                            vec![("Gerenciar addons".into(), Action::Addons)],
                        );
                        self.cue("warning");
                    }
                }
            }
            Event::Resolved(id, result) if id == self.token => match result {
                Ok(mut rows) if self.straight.take() == Some(id) && !rows.is_empty() => {
                    self.play(rows.remove(0))
                }
                Ok(mut rows) if rows.len() == 1 => self.options(rows.remove(0)),
                Ok(mut rows) if !rows.is_empty() => {
                    rows.sort_by_cached_key(|v| in_order(&v.filename));
                    let rows = rows
                        .into_iter()
                        .map(|mut v| {
                            self.single_out(&mut v);
                            (untagged(&v.filename), Action::Resolved(v))
                        })
                        .collect();
                    self.dialog(
                        "Arquivos do torrent",
                        "Selecione um arquivo de vídeo.",
                        rows,
                    )
                }
                Err(m) => self.answer("error", &m),
                _ => self.answer("warning", "Nenhum vídeo encontrado."),
            },
            Event::Control(action, value) => self.control(&action, value),
            Event::Finished(yes) => {
                if let Some(p) = self.player.as_mut() {
                    (p.finished, p.dropped) = (yes, !yes);
                }
            }
            #[cfg(mesa)]
            Event::Network(cache) => {
                let Some(p) = self.player.as_ref() else {
                    return;
                };
                let swarm = p.video.engine.as_ref().map(|e| e.swarm());
                let now = rede::report(&cache, swarm.as_ref(), self.app.get_seconds().into());
                self.app.set_net_speed(now.speed.into());
                self.app.set_net_reserve(now.reserve.into());
                if self.loaded != now.loaded {
                    let spans = now.loaded.iter().map(|&(from, to)| ui::Span { from, to });
                    self.app.set_loaded(ModelRc::new(VecModel::from_iter(spans)));
                    self.loaded = now.loaded;
                }
            }
            Event::Playback(s) => {
                let Some(p) = self.player.as_mut() else {
                    return;
                };
                let app = &self.app;
                if !app.get_ready() {
                    self.waiting = false;
                    app.set_ready(true);
                    p.show(self.floating || app.get_panel().is_empty());
                }
                p.update_controls(app);
                app.set_paused(s.paused);
                app.set_muted(s.muted);
                app.set_buffering(s.buffering);
                let waiting =
                    |chosen: &mut Option<(f32, Instant)>, now: f32, near: f32, most: u64| {
                        let held = chosen.is_some_and(|(wanted, at)| {
                            (wanted - now).abs() > near
                                && at.elapsed() < Duration::from_millis(most)
                        });
                        if !held {
                            *chosen = None;
                        }
                        held
                    };
                let mut louder = false;
                if !waiting(&mut self.chosen_volume, s.volume, 0.6, 700) {
                    app.set_volume(s.volume);
                    louder = self.lib.volume.is_none_or(|v| (v - s.volume).abs() > 0.5);
                    self.lib.volume = Some(s.volume);
                }
                let place = if s.duration > 0. {
                    (s.position / s.duration).clamp(0., 1.) as f32
                } else {
                    0.
                };
                let near = 3. / s.duration.max(1.) as f32;
                let moving = waiting(&mut self.chosen_place, place, near, 4000);
                if !moving {
                    app.set_elapsed(clock(s.position).into());
                    app.set_progress(place);
                }
                app.set_length(if s.duration > 0. {
                    clock(s.duration).into()
                } else {
                    "–:––".into()
                });
                p.video.entry.seconds = s.position as u64;
                p.video.entry.duration = s.duration as u64;
                app.set_seconds(s.duration as f32);
                #[cfg(mesa)]
                if self.floating {
                    mini::update(s.paused, place);
                }
                if s.duration > 0. {
                    let left = (s.duration - s.position) / self.tuning.speed;
                    let end = chrono::Local::now() + chrono::Duration::seconds(left as i64);
                    let text = end.format("%H:%M").to_string();
                    if app.get_ends_at() != text.as_str() {
                        app.set_ends_at(text.into());
                    }
                }
                let chapter = self
                    .chapters
                    .iter()
                    .rev()
                    .find(|(at, _)| *at <= s.position + 0.2)
                    .and_then(|(_, name)| gaveta::skippable(name))
                    .unwrap_or_default();
                let fresh = app.get_skip_label() != chapter;
                if p.last_saved.abs_diff(p.video.entry.seconds) >= 8 {
                    self.save_position();
                } else if louder {
                    self.save();
                }
                if fresh {
                    self.app.set_skip_label(chapter.into());
                    if !chapter.is_empty() {
                        self.tell(&format!("Enter: {}", chapter.to_lowercase()));
                    }
                }
                if let Sleep::At(at, _) = self.sleep
                    && Instant::now() >= at
                {
                    self.sleep = Sleep::Off;
                    self.order(serde_json::json!(["set", "pause", "yes"]));
                    self.tell("Hora de dormir. Pausei aqui.");
                    self.fill_side();
                }
                self.power();
            }
            Event::Ended(result) => self.ended(result),
            Event::PlayingToggle(v) => {
                if self.running && self.job.as_ref().is_some_and(|j| j.filename == v.filename) {
                    self.pause();
                } else if self.lib.queue.contains(&v.filename) {
                    self.lib.queue.retain(|q| *q != v.filename);
                    self.save();
                    self.tell("Saiu da fila de downloads");
                    self.sync_download();
                } else {
                    self.tell("Baixando para ver depois");
                    self.download(v)
                }
            }
            #[cfg(target_os = "android")]
            Event::Native(what, value) => self.native(&what, value),
            #[cfg(target_os = "android")]
            Event::Share(i) => self.share(i),
            #[cfg(target_os = "android")]
            Event::Toggle if self.phone.held && !self.running => self.insist(),
            Event::Toggle => {
                if self.running {
                    self.pause();
                } else if let Some(v) = self.job.take() {
                    self.clear_job();
                    self.app.set_job_action("".into());
                    self.enqueue(&v.filename.clone(), true);
                }
            }
            Event::Ready(name, result) => {
                self.preparing = None;
                self.clear_job();
                // Saiu da fila enquanto procurava.
                if !self.lib.queue.contains(&name) {
                    self.advance();
                    return;
                }
                match result {
                    Ok(v) => {
                        let panel = self.app.get_panel();
                        self.start_quietly(v, panel.is_empty());
                    }
                    Err(m) => {
                        self.lib.queue.retain(|q| *q != name);
                        self.save();
                        self.announce("O download não começou", &m, 4);
                        self.advance();
                    }
                }
            }
            Event::Progress(n) => self.progressed(n),
            Event::Done(result) => self.done(result),
            Event::Fade => self.app.set_notice("".into()),
            Event::Blank(w) => {
                // Sem imagem própria, a do título anterior não pode ficar no lugar.
                if w.epoch == self.generation
                    && w.index == -1
                    && self.entries.get(self.hero).is_some_and(|e| e.id == w.id)
                {
                    self.app.set_previous_art(Image::default());
                }
            }
            Event::Attached => self.attached(),
            Event::Floating(yes) => {
                if self.player.is_some() && self.floating != yes {
                    self.floating = yes;
                    self.app.set_playing(!yes);
                    if yes && matches!(self.page, 0 | 3) {
                        self.reload();
                    }
                }
            }
            Event::Scale => self.scale(),
            Event::Reveal => sistema::show(),
            Event::Notified => {
                sistema::show();
                let page = self.notified;
                if !self.app.get_playing() && matches!(page, 3 | 4) {
                    self.app.set_part(0);
                    self.handle(Event::Navigate(page));
                }
            }
            Event::Arg(text) => self.arrive(&text),
            Event::Refused(text) => {
                self.online_now = None;
                self.fill_side();
                self.alert("error", text);
            }
            Event::Tracks(list) => {
                self.tracks = list;
                if matches!(self.app.get_side(), 1 | 2) {
                    self.fill_side();
                }
            }
            Event::Chapters(list) => {
                let total = self.player.as_ref().map_or(0, |p| p.video.entry.duration) as f64;
                self.chapters = list;
                // A duração pode chegar depois dos capítulos.
                if total <= 0. && !self.chapters.is_empty() {
                    let list = std::mem::take(&mut self.chapters);
                    if self.player.is_some() {
                        slint::Timer::single_shot(Duration::from_millis(300), move || {
                            post(Event::Chapters(list))
                        });
                    }
                    return;
                }
                let marks: Vec<f32> = self
                    .chapters
                    .iter()
                    .map(|(at, _)| (at / total) as f32)
                    .filter(|f| *f > 0.001 && *f < 0.999)
                    .collect();
                self.app.set_chapters(ModelRc::new(VecModel::from(marks)));
            }
            Event::Online(film, list) if film == self.film => {
                self.online = list;
                self.online_done = true;
                if self.app.get_side() == 2 {
                    self.fill_side();
                }
            }
            Event::SubData(film, data) if film == self.film => match data {
                Ok((data, lang, label)) => {
                    let ok = self
                        .player
                        .as_mut()
                        .is_some_and(|p| p.load_subtitle(&data, &lang, &label).is_ok());
                    self.tell(if ok {
                        "Legenda carregada"
                    } else {
                        "Não foi possível guardar a legenda"
                    });
                }
                Err(m) => {
                    self.online_now = None;
                    self.fill_side();
                    self.tell(&m);
                }
            },
            Event::File(what, file) => self.file(what, file),
            Event::Side(i, d) => self.act_side(i, d),
            Event::RecentMenu(i) => self.recent_menu(i),
            Event::FileMenu(i) => self.file_menu(i),
            Event::SeenCard(i) => self.mark_seen(i),
            Event::Settings => {
                if !self.app.get_playing() {
                    self.settings();
                }
            }
            Event::Refresh => {
                if self.app.get_panel() == "Ajustes" {
                    self.settings_values();
                }
            }
            Event::Set(key) => {
                if !self.app.get_playing() || self.app.get_panel().is_empty() {
                    self.set(key);
                }
            }
            Event::Section(d) => {
                if !self.app.get_playing() && self.app.get_panel().is_empty() {
                    const ORDER: [i32; 5] = [0, 1, 2, ANIME, 3];
                    let at = ORDER.iter().position(|p| *p == self.page).unwrap_or(0) as i32;
                    self.nav(ORDER[(at + d).rem_euclid(5) as usize], String::new());
                    self.app.invoke_hold_focus();
                }
            }
            Event::More => self.more(),
            Event::Appended(id, rows) if id == self.generation => {
                self.loading = false;
                match rows {
                    Ok(rows) => self.append(rows),
                    Err(_) => self.note("Não consegui buscar mais títulos agora."),
                }
            }
            Event::Browse(order, genre) => {
                let Some(i) = shop_of(self.page) else { return };
                // Algumas ordens trocam a lista ao lado, então ela volta ao começo.
                let names = |order| {
                    if self.page == ANIME {
                        addons::anime_genres(order)
                    } else {
                        addons::genres(order)
                    }
                };
                let kept = names(self.shop[i].0) == names(order);
                self.shop[i] = (order, if kept { genre } else { 0 });
                self.nav(self.page, String::new());
            }
            Event::Country(i) => {
                if let Some((code, _)) = pais::COUNTRIES.get(i) {
                    self.prefs.country = (*code).into();
                    self.save_prefs();
                    self.nav(self.page, String::new());
                }
            }
            Event::Dice => {
                // Em Minha lista o sorteio é entre o que ficou para ver, não entre os arquivos.
                let first = self.app.get_files().max(0) as usize;
                if first < self.entries.len() {
                    let n = Instant::now().elapsed().subsec_nanos() as usize
                        ^ std::time::UNIX_EPOCH
                            .elapsed()
                            .map_or(0, |t| t.subsec_nanos() as usize / 97);
                    let i = first + n % (self.entries.len() - first);
                    self.handle(Event::Details(i));
                }
            }
            Event::Tick => {
                let Some((token, left, next)) = self.count.take() else {
                    self.ticker.stop();
                    return;
                };
                if token != self.token || self.player.is_some() {
                    self.ticker.stop();
                } else if left <= 1 {
                    self.follow(next);
                } else {
                    let left = left - 1;
                    let title = [next.code(), next.info.clone()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    self.app
                        .set_hint(format!("{title}. Começa em {left} s.").into());
                    self.count = Some((token, left, next));
                }
            }
            Event::Air(found) => self.aired(found),
            Event::Back => {
                if self.app.get_side() > 0 {
                    self.side(-1);
                } else if !self.app.get_panel().is_empty() {
                    self.handle(Event::Dismiss);
                } else if self.app.get_playing() {
                    self.control("escape", 0.);
                } else if self.page != 0 {
                    self.nav(0, String::new());
                }
            }
            Event::Return => {
                if !self.app.get_panel().is_empty() {
                    self.handle(Event::Dismiss);
                } else if self.page != 0 && self.player.is_none() {
                    self.nav(0, String::new());
                } else {
                    self.handle(Event::Exit);
                }
            }
            Event::Exit => {
                // Na bandeja o X só esconde. Downloads e avisos continuam.
                if self.prefs.tray && sistema::has_tray() {
                    self.hide();
                } else if let Some(p) = self.player.as_mut() {
                    self.close_after_playback = true;
                    p.send("back", 0.);
                } else {
                    self.handle(Event::Quit);
                }
            }
            Event::Quit => {
                if self.running && self.app.get_panel().is_empty() && !self.app.get_playing() {
                    sistema::show();
                    self.dialog(
                        "Fechar o DESGRAÇAFLIX?",
                        "O download para aqui e continua do mesmo ponto quando você abrir de novo.",
                        vec![
                            ("Continuar usando".into(), Action::Back),
                            ("Fechar".into(), Action::Exit),
                        ],
                    );
                } else {
                    self.quit();
                }
            }
            _ => {}
        }
    }
}
impl State {
    fn settings_values(&mut self) {
        let sound = self.app.get_sound();
        self.app.set_sound(sound);
        self.refresh_settings();
    }
    /// Um download que volta da fila não fecha o que a pessoa está vendo.
    fn start_quietly(&mut self, v: Video, free: bool) {
        if free {
            self.download(v);
            return;
        }
        // `download` fecha painéis. Com um aberto, tenta de novo daqui a pouco.
        slint::Timer::single_shot(Duration::from_secs(2), move || {
            post(Event::Ready(v.filename.clone(), Ok(v)))
        });
    }
    fn hide(&mut self) {
        #[cfg(mesa)]
        {
            self.save_position();
            self.keep_window();
            if !self.floating
                && let Some(p) = self.player.as_mut()
            {
                // Som saindo de uma janela que sumiu confunde.
                p.send("back", 0.);
            }
            self.dismiss();
            sistema::hide();
            if !self.prefs.told {
                self.prefs.told = true;
                self.save_prefs();
                sistema::notify(
                    "O DESGRAÇAFLIX continua aqui",
                    "Ele ficou na bandeja, perto do relógio. Para encerrar, use Sair no botão direito. Dá para mudar isso em Ajustes.",
                );
            }
        }
    }
    /// A janela já existe: volta ao lugar de antes e liga a bandeja e o controle.
    fn attached(&mut self) {
        #[cfg(mesa)]
        {
            let quiet = std::env::args().any(|a| a == "--bandeja");
            self.scale();
            if let Some(place) = self.prefs.window {
                sistema::put(sistema::window(), place);
            }
            if self.prefs.tray || self.prefs.notify {
                sistema::tray();
            }
            if quiet && sistema::has_tray() {
                sistema::hide();
            }
            controle::start(self.app.as_weak());
        }
        #[cfg(target_os = "android")]
        {
            let link = android::arrival();
            if !link.is_empty() {
                self.arrive(&link);
            }
        }
        if self.prefs.episodes {
            let timer = Box::leak(Box::new(slint::Timer::default()));
            slint::Timer::single_shot(Duration::from_secs(20), || {
                STATE.with(|s| {
                    if let Some(s) = s.borrow_mut().as_mut() {
                        s.look_for_episodes();
                    }
                })
            });
            timer.start(
                slint::TimerMode::Repeated,
                Duration::from_secs(12 * 3600),
                || {
                    STATE.with(|s| {
                        if let Some(s) = s.borrow_mut().as_mut()
                            && s.prefs.episodes
                        {
                            s.look_for_episodes();
                        }
                    })
                },
            );
        }
        if self.prefs.resume && !self.lib.queue.is_empty() {
            self.advance();
        }
    }
    /// Tamanho da interface por cima da escala do monitor.
    fn scale(&mut self) {
        #[cfg(mesa)]
        frame::rescale(&self.app, self.prefs.zoom as f32 / 100.);
    }
}
/// O computador está desligando: guarda o que der.
#[cfg(mesa)]
#[cfg_attr(feature = "portatil", allow(dead_code))]
fn farewell() {
    STATE.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut()
            && let Some(s) = s.as_mut()
        {
            s.save_position();
            s.keep_window();
        }
    });
}
/// Menu do ícone perto do relógio. Sem nome é um traço, e o zero não faz nada.
#[cfg(mesa)]
#[cfg_attr(feature = "portatil", allow(dead_code))]
fn tray_rows(app: &App) -> Vec<(u32, String)> {
    let film = app.get_playing() || mini::is_open();
    let mut items = vec![(1, "Abrir o DESGRAÇAFLIX".to_owned())];
    if film {
        let text = if app.get_paused() {
            "Continuar o vídeo"
        } else {
            "Pausar o vídeo"
        };
        items.push((2, text.to_owned()));
        if app.get_playing() && app.get_ready() {
            items.push((3, "Player suspenso".to_owned()));
        }
    } else if let Some(card) = app.get_recent().row_data(0) {
        items.push((4, format!("Continuar {}", card.title)));
    }
    if app.get_job() != "" {
        if app.get_job_value() >= 0 {
            items.push((0, format!("Baixando {}%", app.get_job_value())));
        }
        match app.get_job_action().as_str() {
            "Pausar" => items.push((5, "Pausar o download".into())),
            "Retomar" => items.push((5, "Retomar o download".into())),
            _ => (),
        }
    }
    items.push((0, String::new()));
    items.push((6, "Minha lista".into()));
    items.push((7, "Ajustes".into()));
    items.push((0, String::new()));
    items.push((9, "Sair".into()));
    items
}
#[cfg(mesa)]
#[cfg_attr(feature = "portatil", allow(dead_code))]
fn tray_pick(app: &App, choice: u32) {
    match choice {
        1 => post(Event::Reveal),
        2 => post(Event::Control("pause".into(), 0.)),
        3 => post(Event::Control("mini".into(), 0.)),
        4 => {
            post(Event::Reveal);
            post(Event::Recent(0));
        }
        5 => post(Event::Toggle),
        n @ (6 | 7) => {
            post(Event::Reveal);
            if !app.get_playing() {
                post(if n == 6 {
                    Event::Navigate(3)
                } else {
                    Event::Settings
                });
            }
        }
        9 => post(Event::Quit),
        _ => (),
    }
}
/// A fonte de títulos que acompanha o AppImage, com as medidas da Cambria.
#[cfg(target_os = "linux")]
fn titles() -> bool {
    use slint::fontique_012::{fontique::Blob, shared_collection};
    let folder = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join("../share/fonts")));
    let files = folder.and_then(|f| fs::read_dir(f).ok());
    files
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| fs::read(f.path()).ok())
        .map(|font| {
            shared_collection()
                .register_fonts(Blob::new(Arc::new(font)), None)
                .len()
        })
        .sum::<usize>()
        > 0
}
#[cfg(not(target_os = "linux"))]
fn titles() -> bool {
    false
}
/// Letras, palavras e gestos que mudam com o sistema.
fn device(app: &App) {
    let d = app.global::<Device>();
    // KAI_CELULAR mostra no computador a mesma tela do celular.
    #[cfg(target_os = "android")]
    let tv = android::tv();
    #[cfg(not(target_os = "android"))]
    let tv = std::env::var_os("KAI_TV").is_some();
    d.set_tv(tv);
    let touch = cfg!(target_os = "android") && !tv || std::env::var_os("KAI_CELULAR").is_some();
    d.set_touch(touch);
    app.set_external(!cfg!(mesa));
    app.set_embedded(cfg!(all(mesa, not(win))));
    #[cfg(target_os = "android")]
    d.set_voice(!tv && nativo::can("voz"));
    if touch {
        d.set_here("Neste aparelho".into());
    }
    if !cfg!(windows) {
        d.set_title(
            if cfg!(target_os = "android") {
                "Noto Serif"
            } else if titles() {
                "Caladea"
            } else {
                "serif"
            }
            .into(),
        );
        d.set_hand(
            if cfg!(target_os = "android") {
                "Coming Soon"
            } else {
                "Etiqueta"
            }
            .into(),
        );
    }
}
fn now() -> i32 {
    use chrono::Timelike;
    let t = chrono::Local::now();
    (t.hour() * 100 + t.minute()) as i32
}
/// Toca uma deixa, menos por cima de um filme em andamento.
fn sound(app: &App, name: &str) {
    let film =
        app.get_playing() && app.get_ready() && !app.get_paused() && app.get_panel().is_empty();
    if !film {
        #[cfg(target_os = "android")]
        nativo::felt(name);
        #[cfg(not(target_os = "android"))]
        som::play(name);
    }
}
pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = start();
    if let Err(e) = &result {
        // Sem console, o erro sumiria e o aplicativo pareceria não abrir.
        frame::fatal(&format!("O DESGRAÇAFLIX não conseguiu abrir.\n\n{e}"));
    }
    result
}
fn start() -> std::result::Result<(), Box<dyn std::error::Error>> {
    perf::start();
    let argument = std::env::args_os()
        .nth(1)
        .and_then(|s| s.into_string().ok())
        .unwrap_or_default();
    #[cfg(mesa)]
    {
        let leave = argument == "--remover";
        if leave {
            if sistema::autostart() {
                sistema::set_autostart(false);
            }
            sistema::set_links(false);
        }
        if !sistema::single(if leave { "--sair" } else { &argument }) {
            return Ok(());
        }
    }
    let exe = std::env::current_exe()?;
    let root = exe.parent().unwrap().to_path_buf();
    let data = lugar::data()?;
    let prefs = painel::prefs(&data);
    let videos = match &prefs.folder {
        Some(folder) => folder.clone(),
        None => lugar::videos()?,
    };
    let covers = data.join("covers");
    fs::create_dir_all(&covers)?;
    let old = covers.clone();
    // Só depois da abertura, para não disputar o disco com as capas.
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(8));
        art::clean(&old);
    });
    // Sessões que uma queda deixou para trás. Com uma cópia só aberta, nenhuma está em uso.
    #[cfg(any(mesa, target_os = "android"))]
    {
        let old = data.clone();
        thread::spawn(move || media::sweep(&old));
    }
    perf::mark("antes da janela");
    let app = App::new()?;
    perf::mark("janela criada");
    app.on_control(|name, value| post(Event::Control(name.to_string(), value)));
    app.on_navigate(|n| post(Event::Navigate(n)));
    app.on_again(|| post(Event::Again(None)));
    app.on_search(|s| post(Event::Search(s.to_string())));
    app.on_manage(|| post(Event::Manage));
    app.on_folder(|| post(Event::Files));
    app.on_dismiss(|| post(Event::Dismiss));
    app.on_save_addon(|s| post(Event::Save(s.to_string())));
    app.on_transfer(|| post(Event::Toggle));
    app.on_pin(|| post(Event::Pin));
    app.on_pin_card(|i| post(Event::PinCard(i as usize)));
    app.on_action(|| post(Event::Show));
    app.on_select(|i| post(Event::Select(i as usize)));
    app.on_open_recent(|i| post(Event::Recent(i as usize)));
    app.on_step(|n| post(Event::Step(n)));
    app.on_choose(|i, id| post(Event::Choose(i as usize, id)));
    app.on_covers(|i, end| post(Event::Covers(i as usize, end as usize)));
    app.on_picture(|i| post(Event::Picture(i as usize)));
    app.on_details(|i| post(Event::Details(i as usize)));
    app.on_refine(|id, q, choice| post(Event::Refine(id, q.to_string(), choice)));
    app.on_mark(|id, i, mode| post(Event::Mark(id, i, mode)));
    app.on_clear_filters(|id| post(Event::ClearFilters(id)));
    app.on_side_act(|i, d| post(Event::Side(i as usize, d)));
    app.on_more(|| post(Event::More));
    app.on_inspect_recent(|i| post(Event::RecentMenu(i as usize)));
    app.on_inspect_file(|i| post(Event::FileMenu(i as usize)));
    app.on_seen_card(|i| post(Event::SeenCard(i)));
    app.on_settings(|| post(Event::Settings));
    app.on_dice(|| post(Event::Dice));
    #[cfg(target_os = "android")]
    {
        app.on_listen(|| {
            android::request("voz", "");
        });
        app.on_share(|i| post(Event::Share(i.max(0) as usize)));
    }
    app.on_country(|i| post(Event::Country(i.max(0) as usize)));
    app.on_browse(|order, genre| post(Event::Browse(order.max(0) as usize, genre.max(0) as usize)));
    let weak = app.as_weak();
    app.on_steer(move |key, before| {
        weak.upgrade().is_some_and(|app| {
            if before {
                foco::early(&app, &key)
            } else {
                foco::late(&app, &key)
            }
        })
    });
    device(&app);
    app.set_sound(painel::level(&data));
    app.on_cycle_sound(|| post(Event::Sound));
    let weak = app.as_weak();
    app.global::<Mascots>().on_frame(quadros::frame);
    app.global::<Sound>().on_play(move |name| {
        if let Some(app) = weak.upgrade() {
            sound(&app, &name);
        }
    });
    // Relógio do videocassete. Só redesenha quando o minuto muda.
    let clock = slint::Timer::default();
    app.set_clock(now());
    let weak = app.as_weak();
    clock.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            if let Some(app) = weak.upgrade()
                && app.get_clock() != now()
            {
                app.set_clock(now());
            }
        },
    );
    app.window().on_close_requested(|| {
        // No Android este pedido é o botão Voltar.
        post(if cfg!(target_os = "android") {
            Event::Return
        } else {
            Event::Exit
        });
        slint::CloseRequestResponse::KeepWindowShown
    });
    let mut damaged = false;
    let lib = match fs::read(data.join("library.json")) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(lib) => lib,
            // O arquivo estragado fica guardado ao lado, e o aplicativo abre vazio.
            Err(_) => {
                let day = chrono::Local::now().format("%Y%m%d-%H%M%S");
                fs::rename(
                    data.join("library.json"),
                    data.join(format!("library-danificada-{day}.json")),
                )?;
                damaged = true;
                Library::default()
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Library::default(),
        Err(err) => return Err(err.into()),
    };
    let mut state = State {
        app: app.clone_strong(),
        root,
        data: data.clone(),
        videos,
        lib,
        pool: art::Pool::new(covers),
        covers: Default::default(),
        page: 0,
        account: account::Account::read(&data),
        sync_id: 0,
        shelf: None,
        filter: None,
        generation: 0,
        token: 0,
        hero: 0,
        entries: vec![],
        stored: [Some(read(&data.join("movie.json"))), None, None],
        anime: false,
        repeated: 0,
        recent: vec![],
        actions: vec![],
        picker: Default::default(),
        taste: read(&data.join("filtros.json")),
        waiting: false,
        requested: Default::default(),
        job: None,
        running: false,
        player: None,
        close_after_playback: false,
        job_progress: 0,
        chosen_volume: None,
        chosen_place: None,
        loaded: vec![],
        prefs,
        floating: false,
        film: 0,
        season: vec![],
        next: None,
        previous: None,
        after: None,
        again: None,
        up_next: None,
        want: None,
        auto: None,
        straight: None,
        #[cfg(target_os = "android")]
        resolving_torrent: None,
        was_cinema: false,
        streak: 0,
        count: None,
        ticker: Default::default(),
        fade: Default::default(),
        side_acts: vec![],
        tracks: vec![],
        chapters: vec![],
        online: vec![],
        online_asked: false,
        online_done: false,
        online_now: None,
        tuning: Default::default(),
        sleep: Sleep::Off,
        speed: Default::default(),
        discard: false,
        preparing: None,
        notified: 4,
        shop: [(0, 0); 3],
        loading: false,
        asked: String::new(),
        complete: false,
        awake: (false, false),
        #[cfg(target_os = "android")]
        phone: Default::default(),
        stop: Arc::new(AtomicBool::new(false)),
    };
    state.apply_prefs();
    let legacy = state.lib.addons.clone();
    if !legacy.is_empty() {
        thread::spawn(move || {
            for url in legacy {
                if let Ok(d) = transport::install(&url) {
                    post(Event::Migrated(url, d));
                }
            }
        });
    }
    state.nav(0, "".into());
    if damaged {
        state.alert(
            "error",
            "A biblioteca local estava danificada. Guardei uma cópia dela e comecei outra.",
        );
    }
    if state.account.is_none() && data.join("addons.dpapi").is_file() {
        state.alert(
            "warning",
            "Não consegui ler a conta conectada. Conecte de novo em Addons para recuperar os complementos dela.",
        );
    }
    let file = data.join("series.json");
    thread::spawn(move || post(Event::Stored(read(&file))));
    state.sync_account();
    // Accept a manifest from a shortcut without taking over any Windows URL association.
    if let Ok(url) = catalog::manifest(&argument) {
        state.addons();
        state.app.set_manifest(url.into());
    } else if !argument.is_empty() && !argument.starts_with("--") {
        // Um magnet ou um arquivo aberto com o aplicativo.
        post(Event::Arg(argument));
    }
    STATE.with(|s| s.replace(Some(state)));
    #[cfg(feature = "diagnostics")]
    diagnostics(&app);
    // winit creates the HWND on Resumed. Keep standard controls until it exists.
    frame::attach_when_ready(app.as_weak(), 10);
    perf::mark("laco");
    let end = app.run();
    perf::save();
    #[cfg(mesa)]
    sistema::untray();
    // Solta a janela, a placa e o player aqui. Se ficassem para o fim do processo, o driver de vídeo
    // esperaria por fios que o Windows já encerrou.
    STATE.take();
    Ok(end?)
}

#[cfg(feature = "diagnostics")]
fn diagnostics(app: &App) {
    // Um arquivo `pedir` na pasta KAI_FOTO, com um nome dentro, vira `<nome>.png` com a janela atual.
    // Funciona até com a tela do Windows bloqueada.
    if let Some(dir) = std::env::var_os("KAI_FOTO").map(PathBuf::from) {
        let weak = app.as_weak();
        let timer = Box::leak(Box::new(slint::Timer::default()));
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(50),
            move || {
                let ask = dir.join("pedir");
                let Ok(name) = fs::read_to_string(&ask) else {
                    return;
                };
                let snap = weak.unwrap().window().take_snapshot().unwrap();
                image::save_buffer(
                    dir.join(format!("{}.png", name.trim())),
                    snap.as_bytes(),
                    snap.width(),
                    snap.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
                let _ = fs::remove_file(ask);
            },
        );
    }
    let Some(dir) = std::env::var_os("KAI_TEST_RUN").map(PathBuf::from) else {
        return;
    };
    for (seconds, name) in [
        (4, "inicio"),
        (5, "fontes"),
        (6, "lista"),
        (7, "compacta"),
        (11, "series"),
        (16, "episodios"),
        (21, "busca"),
        (22, "downloads"),
        (23, "estreita"),
        (25, "destaque"),
    ] {
        let weak = app.as_weak();
        let folder = dir.clone();
        slint::Timer::single_shot(std::time::Duration::from_secs(seconds), move || {
            let app = weak.unwrap();
            let snap = app.window().take_snapshot().unwrap();
            image::save_buffer(
                folder.join(format!("{name}.png")),
                snap.as_bytes(),
                snap.width(),
                snap.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
            let data = serde_json::json!({"heading":app.get_heading().as_str(),"title":app.get_title_text().as_str(),"cards":app.get_entries().row_count(),
                "notice":app.get_notice().as_str(),"panel":app.get_panel().as_str(),"hint":app.get_hint().as_str(),"actions":app.get_options().row_count()});
            fs::write(folder.join(format!("{name}.json")), data.to_string()).unwrap();
            match seconds {
                4 => app.invoke_manage(),
                5 => {
                    app.invoke_dismiss();
                    if !app.get_pinned() {
                        app.invoke_pin();
                    }
                    app.invoke_navigate(3);
                }
                6 => app.window().set_size(slint::LogicalSize::new(880., 620.)),
                7 => app.invoke_navigate(2),
                11 => app.invoke_action(),
                16 => {
                    app.invoke_dismiss();
                    app.invoke_search("Dune".into());
                }
                21 => app.invoke_navigate(4),
                22 => app.window().set_size(slint::LogicalSize::new(640., 590.)),
                23 => app.invoke_navigate(0),
                _ => slint::quit_event_loop().unwrap(),
            }
        });
    }
}

#[cfg(test)]
mod names {
    use super::{in_order, season_file, untagged};

    #[test]
    fn season_files_never_leave_the_folder() {
        assert_eq!(season_file("tt0903747").unwrap(), "episodes-tt0903747.json");
        assert_eq!(
            season_file("kitsu:7442").unwrap(),
            "episodes-kitsu-7442.json"
        );
        assert!(season_file("demo:a/b").is_none() && season_file("tt1/../../x").is_none());
        assert!(season_file("kitsu:1:2").is_none());
    }

    #[test]
    fn files_read_like_a_person_would() {
        assert_eq!(untagged("Cena 2 [0123456789ab-7].mkv"), "Cena 2.mkv");
        assert_eq!(untagged("Cena [BluRay].mkv"), "Cena [BluRay].mkv");
        assert_eq!(untagged("sem ponto"), "sem ponto");
        let mut list = vec!["Ep 10.mkv", "ep 2.mkv", "Ep 1.mkv"];
        list.sort_by_cached_key(|n| in_order(n));
        assert_eq!(list, ["Ep 1.mkv", "ep 2.mkv", "Ep 10.mkv"]);
    }
}
