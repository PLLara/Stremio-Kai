//! Serviços do ambiente gráfico do Linux. Todo pedido tem prazo curto: um serviço parado não pode
//! travar a interface.
use crate::{Event, post};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    os::unix::{
        fs::MetadataExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use zbus::{
    blocking::{Connection, MessageIterator, connection::Builder, fdo::DBusProxy},
    interface,
    object_server::SignalEmitter,
    zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value},
};

const NAME: &str = "DESGRAÇAFLIX";
const ID: &str = "desgracaflix";
type Dict<'a> = HashMap<&'a str, Value<'a>>;

fn bus() -> Option<&'static Connection> {
    static BUS: OnceLock<Option<Connection>> = OnceLock::new();
    BUS.get_or_init(|| {
        Builder::session()
            .ok()?
            .method_timeout(Duration::from_secs(2))
            .build()
            .ok()
    })
    .as_ref()
}
/// Nome próprio de cada pasta de dados. Perfis de teste convivem com o da pessoa.
fn badge() -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::lugar::data().ok().hash(&mut h);
    format!("{ID}-{:016x}", h.finish())
}

// ---- Uma cópia só ----

/// Falso quando outra cópia já estava aberta e recebeu o pedido.
pub fn single(argument: &str) -> bool {
    let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return argument != "--sair";
    };
    let path = PathBuf::from(folder).join(badge() + ".sock");
    if let Ok(mut other) = UnixStream::connect(&path) {
        let _ = other.write_all(&argument.as_bytes()[..argument.len().min(8192)]);
        return false;
    }
    if argument == "--sair" {
        return false;
    }
    thread::spawn(shutdown);
    // Ninguém atendeu: o arquivo é resto de uma cópia que caiu.
    let _ = fs::remove_file(&path);
    if let Ok(door) = UnixListener::bind(&path) {
        thread::spawn(move || {
            for caller in door.incoming().flatten() {
                let _ = caller.set_read_timeout(Some(Duration::from_secs(2)));
                let mut text = String::new();
                if caller.take(8192).read_to_string(&mut text).is_ok() {
                    post(Event::Arg(text));
                }
            }
        });
    }
    true
}

// ---- Bandeja ----

static TRAY: AtomicBool = AtomicBool::new(false);
static TIP: Mutex<String> = Mutex::new(String::new());
static ROWS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
static REVISION: AtomicU32 = AtomicU32::new(1);
const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
type Picture = (i32, i32, Vec<u8>);

/// O ícone em ARGB, como o protocolo pede.
fn pictures() -> Vec<Picture> {
    static ART: OnceLock<Vec<Picture>> = OnceLock::new();
    ART.get_or_init(|| {
        let Ok(art) = image::load_from_memory(include_bytes!("../../assets/marca/icone-p.png"))
        else {
            return vec![];
        };
        [22, 32, 48, 64]
            .map(|n| {
                let small = image::imageops::resize(
                    &art.to_rgba8(),
                    n,
                    n,
                    image::imageops::FilterType::Lanczos3,
                );
                let bytes = small.pixels().flat_map(|p| {
                    let [r, g, b, a] = p.0;
                    [a, r, g, b]
                });
                (n as i32, n as i32, bytes.collect())
            })
            .into()
    })
    .clone()
}
struct Icon;
#[interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        ID
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        NAME
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Picture> {
        pictures()
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Picture>, String, String) {
        let text = TIP.lock().map(|t| t.clone()).unwrap_or_default();
        (String::new(), vec![], text, String::new())
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'_> {
        ObjectPath::from_static_str_unchecked(MENU)
    }
    fn activate(&self, _x: i32, _y: i32) {
        post(Event::Reveal);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        post(Event::Control("pause".into(), 0.));
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: &str) {}
    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}
/// As opções do menu mudam com o que está tocando, então a interface responde na hora.
fn rows() -> Vec<(u32, String)> {
    let (send, answer) = mpsc::channel();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(app) = crate::frame::view() {
            let _ = send.send(crate::tray_rows(&app));
        }
    });
    let fresh = answer.recv_timeout(Duration::from_millis(400)).ok();
    let Ok(mut rows) = ROWS.lock() else {
        return vec![];
    };
    if let Some(fresh) = fresh
        && *rows != fresh
    {
        *rows = fresh;
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
    rows.clone()
}
/// Cada linha leva a posição e o número da ação. Assim dois traços não têm o mesmo nome.
fn line(i: usize, id: u32, name: &str) -> (i32, HashMap<String, OwnedValue>) {
    let value = |v: Value<'_>| v.try_to_owned().ok();
    let mut map = HashMap::new();
    let mut put = |k: &str, v: Value<'_>| {
        if let Some(v) = value(v) {
            map.insert(k.to_owned(), v);
        }
    };
    if name.is_empty() {
        put("type", "separator".into());
    } else {
        // Um sublinhado viraria atalho de teclado.
        put("label", name.replace('_', "__").into());
        put("enabled", (id != 0).into());
    }
    put("visible", true.into());
    ((i as i32 + 1) * 100 + id as i32, map)
}
type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
struct Menu;
#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Layout) {
        let mut children = vec![];
        let mut own = HashMap::new();
        if parent == 0 {
            for (i, (id, name)) in rows().iter().enumerate() {
                let (number, map) = line(i, *id, name);
                let row: Layout = (number, map, vec![]);
                children.extend(Value::from(row).try_to_owned().ok());
            }
            own.extend(
                Value::from("submenu")
                    .try_to_owned()
                    .ok()
                    .map(|v| ("children-display".to_owned(), v)),
            );
        }
        (REVISION.load(Ordering::Relaxed), (parent, own, children))
    }
    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        let rows = ROWS.lock().map(|r| r.clone()).unwrap_or_default();
        rows.iter()
            .enumerate()
            .map(|(i, (id, name))| line(i, *id, name))
            .filter(|(n, _)| ids.is_empty() || ids.contains(n))
            .collect()
    }
    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<OwnedValue> {
        self.get_group_properties(vec![id], vec![])
            .into_iter()
            .next()
            .and_then(|(_, mut map)| map.remove(name))
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(name.to_owned()))
    }
    fn event(&self, id: i32, kind: &str, _data: Value<'_>, _time: u32) {
        if kind == "clicked" {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = crate::frame::view() {
                    crate::tray_pick(&app, (id % 100) as u32);
                }
            });
        }
    }
    fn event_group(&self, events: Vec<(i32, String, Value<'_>, u32)>) -> Vec<i32> {
        for (id, kind, data, time) in events {
            self.event(id, &kind, data, time);
        }
        vec![]
    }
    /// Verdadeiro pede ao ambiente que leia o menu de novo.
    fn about_to_show(&self, _id: i32) -> bool {
        let old = REVISION.load(Ordering::Relaxed);
        rows();
        REVISION.load(Ordering::Relaxed) != old
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (
            if self.about_to_show(0) {
                vec![0]
            } else {
                vec![]
            },
            vec![],
        )
    }
    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
fn present(bus: &Connection) -> bool {
    let Some(own) = bus.unique_name() else {
        return false;
    };
    let call = |method: &str| {
        bus.call_method(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            Some(WATCHER),
            method,
            &own.as_str(),
        )
    };
    if call("RegisterStatusNotifierItem").is_err() {
        return false;
    }
    // Há ambientes com o serviço de pé e nenhum lugar para mostrar o ícone. Nesse caso fechar
    // a janela não pode escondê-la para sempre.
    bus.call_method(
        Some(WATCHER),
        "/StatusNotifierWatcher",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(WATCHER, "IsStatusNotifierHostRegistered"),
    )
    .ok()
    .and_then(|m| m.body().deserialize::<OwnedValue>().ok())
    .and_then(|v| bool::try_from(v).ok())
    .unwrap_or(true)
}
/// Falso quando o ambiente não tem bandeja, como o GNOME sem a extensão de ícones.
pub fn tray() -> bool {
    let Some(bus) = bus() else { return false };
    let server = bus.object_server();
    let _ = server.at(ITEM, Icon);
    let _ = server.at(MENU, Menu);
    let there = present(bus);
    TRAY.store(there, Ordering::Relaxed);
    static WATCH: OnceLock<()> = OnceLock::new();
    WATCH.get_or_init(|| {
        // A barra do ambiente pode abrir depois do aplicativo, ou reiniciar e perder os ícones.
        thread::spawn(move || {
            let changes = DBusProxy::new(bus)
                .and_then(|p| Ok(p.receive_name_owner_changed_with_args(&[(0, WATCHER)])?));
            for change in changes.into_iter().flatten() {
                let here = change.args().is_ok_and(|a| a.new_owner().is_some());
                TRAY.store(here && present(bus), Ordering::Relaxed);
            }
        });
    });
    there
}
pub fn has_tray() -> bool {
    TRAY.load(Ordering::Relaxed)
}
/// O ícone some quando a conexão termina, junto com o processo.
pub fn untray() {
    TRAY.store(false, Ordering::Relaxed);
}
/// Texto que aparece com o cursor sobre o ícone.
pub fn tip(text: &str) {
    if let Ok(mut t) = TIP.lock() {
        text.clone_into(&mut t);
    }
    if has_tray()
        && let Some(bus) = bus()
        && let Ok(icon) = bus.object_server().interface::<_, Icon>(ITEM)
    {
        let _ = zbus::block_on(Icon::new_tool_tip(icon.signal_emitter()));
    }
}

// ---- Avisos ----

const NOTICES: &str = "org.freedesktop.Notifications";
pub fn notify(title: &str, text: &str) -> bool {
    let Some(bus) = bus() else { return false };
    static CLICKS: OnceLock<()> = OnceLock::new();
    static MINE: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    CLICKS.get_or_init(|| {
        let rule = "type='signal',interface='org.freedesktop.Notifications',member='ActionInvoked'";
        if let Ok(list) = MessageIterator::for_match_rule(rule, bus, None) {
            thread::spawn(move || {
                for m in list.flatten() {
                    let id = m.body().deserialize::<(u32, String)>();
                    if id.is_ok_and(|(id, _)| MINE.lock().is_ok_and(|m| m.contains(&id))) {
                        post(Event::Notified);
                    }
                }
            });
        }
    });
    let hints = Dict::from([
        ("desktop-entry", ID.into()),
        ("suppress-sound", true.into()),
    ]);
    // O texto aceita marcação, e um nome de filme pode ter & ou <.
    let safe = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let sent = bus.call_method(
        Some(NOTICES),
        "/org/freedesktop/Notifications",
        Some(NOTICES),
        "Notify",
        &(
            NAME,
            0u32,
            icon_file().unwrap_or_default(),
            title,
            safe,
            vec!["default", "Abrir"],
            hints,
            -1i32,
        ),
    );
    let id = sent.ok().and_then(|m| m.body().deserialize::<u32>().ok());
    if let Some(id) = id
        && let Ok(mut mine) = MINE.lock()
    {
        mine.push(id);
        let extra = mine.len().saturating_sub(20);
        mine.drain(..extra);
    }
    id.is_some()
}
/// Avisos e atalhos pedem o ícone num arquivo.
fn icon_file() -> Option<String> {
    let path = crate::lugar::data().ok()?.join("icone.png");
    if !path.is_file() {
        fs::write(&path, include_bytes!("../../assets/marca/icone.png")).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

// ---- Teclas de mídia e painel do sistema ----

#[derive(Default)]
struct Show {
    title: String,
    paused: bool,
}
static SHOW: Mutex<Option<Show>> = Mutex::new(None);
const MEDIA: &str = "/org/mpris/MediaPlayer2";
struct Root;
#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        NAME
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        ID
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
    fn raise(&self) {
        post(Event::Reveal);
    }
    fn quit(&self) {
        post(Event::Quit);
    }
}
struct Deck;
impl Deck {
    fn press(name: &str) {
        post(Event::Control(name.into(), 0.));
    }
    fn paused() -> Option<bool> {
        SHOW.lock().ok()?.as_ref().map(|s| s.paused)
    }
}
#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Deck {
    fn play_pause(&self) {
        Self::press("pause");
    }
    fn play(&self) {
        if Self::paused() == Some(true) {
            Self::press("pause");
        }
    }
    fn pause(&self) {
        if Self::paused() == Some(false) {
            Self::press("pause");
        }
    }
    fn stop(&self) {
        Self::press("back");
    }
    fn next(&self) {
        Self::press("next");
    }
    fn previous(&self) {
        Self::press("previous");
    }
    fn seek(&self, offset: i64) {
        Self::press(if offset > 0 { "forward" } else { "rewind" });
    }
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        match Self::paused() {
            Some(true) => "Paused",
            Some(false) => "Playing",
            None => "Stopped",
        }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let title = SHOW
            .lock()
            .ok()
            .and_then(|s| s.as_ref().map(|s| s.title.clone()))
            .unwrap_or_default();
        let id = ObjectPath::from_static_str_unchecked("/org/desgracaflix/filme");
        [
            ("mpris:trackid", Value::from(id)),
            ("xesam:title", title.into()),
        ]
        .into_iter()
        .filter_map(|(k, v)| Some((k.to_owned(), v.try_to_owned().ok()?)))
        .collect()
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}
/// Conta ao sistema o que está passando. `None` quando o filme fecha.
pub fn playing(title: Option<&str>, paused: bool) {
    let Ok(mut show) = SHOW.lock() else { return };
    let same = match (show.as_ref(), title) {
        (Some(s), Some(t)) => s.paused == paused && s.title == t,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    *show = title.map(|t| Show {
        title: t.into(),
        paused,
    });
    drop(show);
    let over = title.is_none();
    let Some(bus) = bus() else { return };
    // Fora do fio da interface, que não precisa esperar o ambiente responder.
    thread::spawn(move || {
        // O processo no nome permite dois perfis abertos.
        let name = format!("org.mpris.MediaPlayer2.{ID}.instance{}", std::process::id());
        if over {
            let _ = bus.release_name(name);
            return;
        }
        let server = bus.object_server();
        let _ = server.at(MEDIA, Root);
        let _ = server.at(MEDIA, Deck);
        let _ = bus.request_name(name);
        if let Ok(deck) = server.interface::<_, Deck>(MEDIA) {
            let out = deck.signal_emitter();
            let deck = deck.get();
            let _ = zbus::block_on(deck.playback_status_changed(out));
            let _ = zbus::block_on(deck.metadata_changed(out));
        }
    });
}

// ---- Energia e progresso ----

const LOGIN: &str = "org.freedesktop.login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
/// Pede ao sistema que não faça algo enquanto o arquivo devolvido estiver aberto.
fn hold(bus: &Connection, what: &str, why: &str, mode: &str) -> Option<OwnedFd> {
    bus.call_method(
        Some(LOGIN),
        "/org/freedesktop/login1",
        Some(MANAGER),
        "Inhibit",
        &(what, NAME, why, mode),
    )
    .ok()?
    .body()
    .deserialize()
    .ok()
}
/// Ao desligar o computador, guarda a posição do filme antes de o sistema fechar tudo.
fn shutdown() {
    let Ok(bus) = Connection::system() else {
        return;
    };
    let rule =
        "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForShutdown'";
    let Ok(list) = MessageIterator::for_match_rule(rule, &bus, None) else {
        return;
    };
    let mut held = hold(&bus, "shutdown", "Guardar a posição do filme", "delay");
    for m in list.flatten() {
        if m.body().deserialize::<bool>().unwrap_or(false) {
            let (send, done) = mpsc::channel();
            let _ = slint::invoke_from_event_loop(move || {
                crate::farewell();
                let _ = send.send(());
            });
            let _ = done.recv_timeout(Duration::from_secs(3));
            held.take();
        }
    }
}

/// Não deixa o computador dormir, nem a tela quando há filme.
pub fn awake(work: bool, film: bool) {
    static SCREEN: Mutex<Option<u32>> = Mutex::new(None);
    static SLEEP: Mutex<Option<OwnedFd>> = Mutex::new(None);
    const SAVER: &str = "org.freedesktop.ScreenSaver";
    thread::spawn(move || {
        if let Ok(mut held) = SCREEN.lock()
            && let Some(bus) = bus()
            && held.is_some() != film
        {
            let path = "/org/freedesktop/ScreenSaver";
            *held = match held.take() {
                Some(cookie) => {
                    let _ = bus.call_method(Some(SAVER), path, Some(SAVER), "UnInhibit", &cookie);
                    None
                }
                None => bus
                    .call_method(Some(SAVER), path, Some(SAVER), "Inhibit", &(NAME, "Filme"))
                    .ok()
                    .and_then(|m| m.body().deserialize().ok()),
            };
        }
        if let Ok(mut held) = SLEEP.lock()
            && held.is_some() != (work || film)
        {
            // Fechar o arquivo devolve o sono ao computador.
            *held = match held.take() {
                Some(_) => None,
                None => Connection::system().ok().and_then(|bus| {
                    hold(
                        &bus,
                        "sleep:idle",
                        "Filme ou download em andamento",
                        "block",
                    )
                }),
            };
        }
    });
}
/// Barra no ícone do dock, nos ambientes que entendem (KDE, Ubuntu e outros).
pub fn progress(percent: Option<u32>, _: bool) {
    let Some(bus) = bus() else { return };
    let facts = Dict::from([
        ("progress", (f64::from(percent.unwrap_or(0)) / 100.).into()),
        ("progress-visible", percent.is_some().into()),
    ]);
    let _ = bus.emit_signal(
        None::<&str>,
        "/com/canonical/unity/launcherentry/desgracaflix",
        "com.canonical.Unity.LauncherEntry",
        "Update",
        &(format!("application://{ID}.desktop"), facts),
    );
}

// ---- Atalhos: só por escolha da pessoa ----

/// O AppImage roda de uma pasta temporária. O arquivo de verdade vem nesta variável.
fn exe() -> String {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn folder(variable: &str, home: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(home)))
}
/// Uma palavra da linha Exec, com as escapadas que o formato pede.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out + "\""
}
fn entry(argument: &str, extra: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={NAME}\nExec={} {argument}\nIcon={}\nCategories=AudioVideo;Video;Player;\nTerminal=false\n{extra}",
        quoted(&exe()),
        icon_file().unwrap_or_default(),
    )
}
fn start_file() -> Option<PathBuf> {
    Some(folder("XDG_CONFIG_HOME", ".config")?.join(format!("autostart/{ID}.desktop")))
}
pub fn autostart() -> bool {
    start_file()
        .and_then(|p| fs::read_to_string(p).ok())
        .is_some_and(|s| s == entry("--bandeja", ""))
}
fn put(path: Option<PathBuf>, text: &str) -> bool {
    path.is_some_and(|p| {
        p.parent().is_some_and(|d| fs::create_dir_all(d).is_ok()) && fs::write(p, text).is_ok()
    })
}
pub fn set_autostart(on: bool) -> bool {
    if on {
        return put(start_file(), &entry("--bandeja", ""));
    }
    start_file().is_some_and(|p| fs::remove_file(p).is_ok())
}
/// Os endereços que o aplicativo sabe abrir.
const LINKS: [&str; 2] = ["x-scheme-handler/magnet", "x-scheme-handler/stremio"];
fn ask(args: &[&str]) -> Option<String> {
    let out = Command::new("xdg-mime").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn link_file() -> Option<PathBuf> {
    Some(folder("XDG_DATA_HOME", ".local/share")?.join(format!("applications/{ID}.desktop")))
}
pub fn links() -> bool {
    let own = format!("{ID}.desktop");
    link_file().is_some_and(|p| p.is_file())
        && LINKS
            .iter()
            .all(|k| ask(&["query", "default", k]).is_some_and(|v| v == own))
}
pub fn set_links(on: bool) -> bool {
    let own = format!("{ID}.desktop");
    let Ok(data) = crate::lugar::data() else {
        return false;
    };
    let kept = data.join("links-antes.json");
    if on {
        // Guarda quem abria antes, para devolver ao desligar.
        let old: Vec<String> = LINKS
            .iter()
            .map(|k| ask(&["query", "default", k]).unwrap_or_default())
            .map(|v| if v == own { String::new() } else { v })
            .collect();
        if !kept.is_file() {
            let _ = fs::write(&kept, serde_json::to_vec(&old).unwrap_or_default());
        }
        let extra = format!("MimeType={};\n", LINKS.join(";"));
        return put(link_file(), &entry("%u", &extra))
            && LINKS.iter().all(|k| ask(&["default", &own, k]).is_some());
    }
    let old: Vec<String> = fs::read(&kept)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    for (k, v) in LINKS.iter().zip(&old) {
        // Outro programa pode ter assumido depois. Esse não é nosso para trocar.
        if !v.is_empty() && ask(&["query", "default", k]).is_some_and(|now| now == own) {
            ask(&["default", v, k]);
        }
    }
    let _ = fs::remove_file(kept);
    link_file().is_none_or(|p| !p.exists() || fs::remove_file(p).is_ok())
}

// ---- Arquivos ----

pub fn free_space(folder: &Path) -> Option<u64> {
    // A pasta pode ainda não existir. Vale o primeiro pedaço do caminho que existe.
    let folder = folder.ancestors().find(|p| p.is_dir())?;
    let s = rustix::fs::statvfs(folder).ok()?;
    Some(s.f_bavail * s.f_frsize)
}
/// Manda para a Lixeira, pela regra que todos os gerenciadores de arquivos seguem.
pub fn trash(file: &Path) -> bool {
    let Ok(file) = file.canonicalize() else {
        return false;
    };
    let Some(home) = folder("XDG_DATA_HOME", ".local/share").map(|d| d.join("Trash")) else {
        return false;
    };
    if discard(&file, &home, &file) {
        return true;
    }
    // Outro disco tem a própria Lixeira, na raiz dele.
    let Ok(disk) = file.metadata().map(|m| m.dev()) else {
        return false;
    };
    let top = file
        .ancestors()
        .skip(1)
        .take_while(|p| p.metadata().is_ok_and(|m| m.dev() == disk))
        .last();
    top.is_some_and(|top| {
        let user = rustix::process::getuid().as_raw();
        let inside = file.strip_prefix(top).unwrap_or(&file);
        discard(&file, &top.join(format!(".Trash-{user}")), inside)
    })
}
fn discard(file: &Path, trash: &Path, origin: &Path) -> bool {
    let (files, info) = (trash.join("files"), trash.join("info"));
    if fs::create_dir_all(&files).is_err() || fs::create_dir_all(&info).is_err() {
        return false;
    }
    let Some(name) = file.file_name().map(|n| n.to_string_lossy()) else {
        return false;
    };
    let path: String = origin
        .to_string_lossy()
        .split('/')
        .map(|s| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>())
        .collect::<Vec<_>>()
        .join("/")
        .replace('+', "%20");
    let note = format!(
        "[Trash Info]\nPath={path}\nDeletionDate={}\n",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    );
    for n in 0..1000 {
        let name = if n == 0 {
            name.to_string()
        } else {
            format!("{n}-{name}")
        };
        let card = info.join(format!("{name}.trashinfo"));
        // Criar a ficha primeiro reserva o nome.
        let Ok(mut f) = fs::File::create_new(&card) else {
            continue;
        };
        if f.write_all(note.as_bytes()).is_ok() && fs::rename(file, files.join(&name)).is_ok() {
            return true;
        }
        let _ = fs::remove_file(card);
        return false;
    }
    false
}
fn address(path: &Path) -> Option<String> {
    url::Url::from_file_path(path).ok().map(String::from)
}
/// Abre a pasta com o arquivo já escolhido.
pub fn reveal(file: &Path) -> bool {
    const FILES: &str = "org.freedesktop.FileManager1";
    let shown = bus().zip(address(file)).is_some_and(|(bus, a)| {
        bus.call_method(
            Some(FILES),
            "/org/freedesktop/FileManager1",
            Some(FILES),
            "ShowItems",
            &(vec![a], ""),
        )
        .is_ok()
    });
    shown || file.parent().is_some_and(|p| crate::lugar::open(p).is_ok())
}
/// Janela de arquivos do ambiente. Espera a pessoa escolher, então chame fora do fio da interface.
fn choose(method: &str, title: &str, mut options: Dict<'_>) -> Option<PathBuf> {
    const DESKTOP: &str = "org.freedesktop.portal.Desktop";
    // Uma conexão só dela: a comum desiste em dois segundos, e a escolha pode levar minutos.
    let bus = Connection::session().ok()?;
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let token = format!(
        "{ID}{}_{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    );
    let own = bus.unique_name()?.trim_start_matches(':').replace('.', "_");
    let path = format!("/org/freedesktop/portal/desktop/request/{own}/{token}");
    let rule = format!(
        "type='signal',interface='org.freedesktop.portal.Request',member='Response',path='{path}'"
    );
    // A resposta pode chegar antes do retorno do pedido, por isso a escuta começa primeiro.
    let mut answers = MessageIterator::for_match_rule(rule.as_str(), &bus, None).ok()?;
    options.insert("handle_token", token.into());
    bus.call_method(
        Some(DESKTOP),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.FileChooser"),
        method,
        &("", title, options),
    )
    .ok()?
    .body()
    .deserialize::<OwnedObjectPath>()
    .ok()?;
    let m = answers.next()?.ok()?;
    let body = m.body();
    let (code, mut facts) = body
        .deserialize::<(u32, HashMap<String, OwnedValue>)>()
        .ok()?;
    if code != 0 {
        return None;
    }
    let list: Vec<String> = facts.remove("uris")?.try_into().ok()?;
    url::Url::parse(list.first()?).ok()?.to_file_path().ok()
}
/// `filter` alterna nome e máscara. Com `name`, é a janela de salvar.
pub fn pick_file(title: &str, filter: &[&str], name: Option<&str>) -> Option<PathBuf> {
    let filters: Vec<(String, Vec<(u32, String)>)> = filter
        .chunks_exact(2)
        .map(|f| {
            let masks = f[1].split(';').map(|m| (0, m.to_owned())).collect();
            (f[0].to_owned(), masks)
        })
        .collect();
    let mut options = Dict::from([("filters", Value::from(filters))]);
    let Some(name) = name else {
        return choose("OpenFile", title, options);
    };
    options.insert("current_name", name.into());
    let path = choose("SaveFile", title, options)?;
    Some(if path.extension().is_none() {
        path.with_extension("json")
    } else {
        path
    })
}
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    choose("OpenFile", title, Dict::from([("directory", true.into())]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exec_line_survives_odd_paths() {
        assert_eq!(quoted("/opt/a b/100%"), "\"/opt/a b/100%%\"");
        assert_eq!(quoted("a$b"), "\"a\\\\$b\"");
    }
    #[test]
    fn trash_keeps_the_file_and_its_origin() {
        let base = std::env::temp_dir().join(format!("desgracaflix-lixo-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        for _ in 0..2 {
            let file = base.join("um filme.mkv");
            fs::write(&file, "x").unwrap();
            assert!(discard(&file, &base.join("Trash"), &file));
            assert!(!file.exists());
        }
        assert!(base.join("Trash/files/um filme.mkv").is_file());
        assert!(base.join("Trash/files/1-um filme.mkv").is_file());
        let note = fs::read_to_string(base.join("Trash/info/um filme.mkv.trashinfo")).unwrap();
        assert!(note.contains("/um%20filme.mkv\n"));
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn disk_space_of_a_folder_that_does_not_exist_yet() {
        assert!(free_space(Path::new("/tmp/desgracaflix/nao/existe")).unwrap() > 0);
    }
}
