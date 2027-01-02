//! MPV renders into a Win32 child, never a new top-level window. Only the
//! playback worker touches its IPC connection, and only Slint owns the HWND.
use crate::{
    App, Event,
    ajustes::{Place, Prefs},
    media::Video,
    mini,
    ordens::{FAILURES, command, message, refused, setup, subtitle, subtitle_file, ticket},
    post,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::{
    fs::{File, OpenOptions},
    hash::{BuildHasher, RandomState},
    io::{self, Read, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::Path,
    process::{Child, Command, Stdio},
    ptr,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::ScreenToClient,
        Storage::FileSystem::*,
        System::{Pipes::*, SystemServices::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

const SURFACE: i32 = 5170;
pub struct Player {
    parent: HWND,
    surface: HWND,
    commands: Sender<Value>,
    pub video: Video,
    pub stopping: bool,
    pub last_saved: u64,
    pub saved_offline: bool,
    /// Terminou sozinho, e não porque alguém fechou.
    pub finished: bool,
    /// O fluxo acabou longe do fim: a conexão caiu.
    pub dropped: bool,
    last_mouse: (i32, i32),
    last_motion: Option<Instant>,
    subtitles: Vec<std::path::PathBuf>,
}

pub fn layout(app: &App, parent: HWND) {
    // SAFETY: only accessed on the owner thread during the life of this HWND.
    unsafe {
        let child = GetDlgItem(parent, SURFACE);
        if child.is_null() || IsIconic(parent) != 0 {
            return;
        }
        let mut rect = RECT::default();
        GetClientRect(parent, &mut rect);
        let scale = app.window().scale_factor();
        let top = if app.get_cinema() {
            0
        } else {
            (54. * scale).round() as i32
        };
        let bottom = if app.get_controls_visible() {
            (94. * scale).round() as i32
        } else {
            0
        };
        // A gaveta de opções abre ao lado do filme, sem cobrir a imagem.
        let side = if app.get_side() > 0 {
            (app.get_side_width() * scale).round() as i32
        } else {
            0
        };
        let edge = if app.get_cinema() || IsZoomed(parent) != 0 {
            0
        } else {
            (5. * scale).round() as i32
        };
        SetWindowPos(
            child,
            ptr::null_mut(),
            edge,
            top,
            (rect.right - 2 * edge - side).max(1),
            (rect.bottom - top - bottom).max(1),
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

impl Player {
    pub fn start(
        app: &App,
        root: &Path,
        video: Video,
        prefs: &Prefs,
        tracks: (String, String),
    ) -> Result<Self, String> {
        let handle = app.window().window_handle();
        let Ok(raw) = handle.window_handle() else {
            return Err("Janela indisponível.".into());
        };
        let RawWindowHandle::Win32(h) = raw.as_raw() else {
            return Err("Janela incompatível.".into());
        };
        let parent = h.hwnd.get() as HWND;
        // SAFETY: this child belongs to the Slint thread and is destroyed on it.
        let surface = unsafe {
            let child = CreateWindowExW(
                0,
                w!("STATIC"),
                w!("Kai Video"),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | SS_BLACKRECT | SS_NOTIFY,
                0,
                0,
                1,
                1,
                parent,
                SURFACE as _,
                GetWindowLongPtrW(parent, GWLP_HINSTANCE) as _,
                ptr::null(),
            );
            if child.is_null() {
                return Err("Não foi possível criar a área de vídeo.".into());
            }
            SetWindowLongPtrW(
                parent,
                GWL_STYLE,
                GetWindowLongPtrW(parent, GWL_STYLE) | WS_CLIPCHILDREN as isize,
            );
            SetFocus(parent);
            child
        };
        let (commands, rx) = mpsc::channel();
        let player = Self {
            parent,
            surface,
            commands,
            video,
            stopping: false,
            last_saved: 0,
            saved_offline: false,
            finished: false,
            dropped: false,
            last_mouse: (0, 0),
            last_motion: None,
            subtitles: vec![],
        };
        app.set_playing(true);
        app.set_ready(false);
        app.set_controls_visible(true);
        app.set_can_download(player.video.downloadable());
        app.set_now_playing(player.video.entry.name.as_str().into());
        app.set_elapsed("0:00".into());
        app.set_length("–:––".into());
        app.set_progress(0.);
        app.set_paused(false);
        app.set_muted(false);
        app.set_buffering(false);
        let setup: Vec<String> = setup(app.get_volume(), prefs, &tracks)
            .into_iter()
            .map(|(k, v)| format!("--{k}={v}"))
            .collect();
        layout(app, parent);
        let wid = surface as u32;
        let root = root.to_owned();
        let video = player.video.clone();
        thread::spawn(move || {
            let result = run(&root, &video, wid, &setup, rx);
            post(Event::Ended(result));
        });
        Ok(player)
    }

    /// Leva o vídeo para a janelinha, sem reiniciar o MPV.
    pub fn float(&self, title: &str, next: bool, place: Option<Place>) -> bool {
        mini::open(self.surface, title, next, place)
    }
    pub fn dock(&self, app: &App) {
        mini::close(self.parent);
        layout(app, self.parent);
        self.show(true);
        unsafe {
            SetFocus(self.parent);
        }
    }
    pub fn relayout(&self, app: &App) {
        layout(app, self.parent);
    }
    /// Uma ordem pronta para o MPV. Com `failure`, um erro dele vira aviso na tela.
    pub fn order(&self, command: Value, failure: Option<&'static str>) {
        let id = ticket(failure);
        let _ = self.commands.send(json!([command, id]));
    }
    pub fn show(&self, visible: bool) {
        unsafe {
            ShowWindow(self.surface, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }

    pub fn fullscreen(&mut self, app: &App, yes: bool) {
        let mut point = POINT::default();
        unsafe {
            GetCursorPos(&mut point);
        }
        self.last_mouse = (point.x, point.y);
        self.last_motion = None;
        app.set_cinema(yes);
        // Antes da primeira imagem a barra fica, para dar para voltar.
        app.set_controls_visible(!yes || !app.get_ready());
        app.window().set_fullscreen(yes);
        layout(app, self.parent);
    }

    pub fn update_controls(&mut self, app: &App) {
        if !app.get_cinema() {
            return;
        }
        let mut p = POINT::default();
        let mut r = RECT::default();
        unsafe {
            GetCursorPos(&mut p);
            if (p.x, p.y) != self.last_mouse {
                self.last_mouse = (p.x, p.y);
                self.last_motion = Some(Instant::now());
            }
            ScreenToClient(self.parent, &mut p);
            GetClientRect(self.parent, &mut r);
        }
        let from_bottom = (r.bottom - p.y) as f32 / app.window().scale_factor();
        // Quem segura uma barra ou abriu a gaveta ainda está usando os controles.
        let busy = app.get_side() > 0
            || (app.get_controls_visible() && unsafe { GetKeyState(VK_LBUTTON as i32) } < 0);
        let visible = busy
            || self
                .last_motion
                .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
                && p.x >= 0
                && p.x < r.right
                && from_bottom >= 0.
                && from_bottom
                    < if app.get_controls_visible() {
                        110.
                    } else {
                        35.
                    };
        if visible != app.get_controls_visible() {
            app.set_controls_visible(visible);
            layout(app, self.parent);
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
        self.order(command, None);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.send("back", 0.);
        mini::close(self.parent);
        for path in self.subtitles.drain(..) {
            let _ = std::fs::remove_file(path);
        }
        unsafe {
            DestroyWindow(self.surface);
        }
    }
}

// Only the previously connected server handle goes to MPV. There is no
// listening IPC endpoint for other programs to connect to.
fn connection() -> io::Result<(OwnedHandle, File)> {
    let name = format!(
        r"\\.\pipe\kai-{}-{:016x}",
        std::process::id(),
        RandomState::new().hash_one(0u32)
    );
    let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
    unsafe {
        let raw = CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            65536,
            0,
            ptr::null(),
        );
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let server = OwnedHandle::from_raw_handle(raw);
        let client = OpenOptions::new().read(true).write(true).open(name)?;
        Ok((server, client))
    }
}

fn receive(line: &[u8]) -> bool {
    let Ok(event) = serde_json::from_slice::<Value>(line) else {
        return false;
    };
    if let Some(id) = event["request_id"]
        .as_u64()
        .filter(|_| event["error"].as_str().is_some_and(|e| e != "success"))
    {
        refused(id);
        return false;
    }
    if event["event"] != "client-message" {
        return false;
    }
    let args: Vec<&str> = event["args"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap_or_default()).collect())
        .unwrap_or_default();
    message(&args)
}

fn pump(child: &mut Child, mut pipe: File, rx: Receiver<Value>) -> io::Result<bool> {
    let mut buf = Vec::new();
    let mut bytes = [0; 8192];
    let mut stopping = None;
    let mut ready = false;
    let mut disconnect = None;
    let start = Instant::now();
    loop {
        let closed = child.try_wait()?;
        let mut available = 0;
        let connected = unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &mut available,
                ptr::null_mut(),
            )
        } != 0;
        if available > 0 {
            let limit = bytes.len().min(available as usize);
            let n = pipe.read(&mut bytes[..limit])?;
            buf.extend_from_slice(&bytes[..n]);
            while let Some(i) = buf.iter().position(|&b| b == b'\n') {
                ready |= receive(&buf[..i]);
                buf.drain(..=i);
            }
            if buf.len() > 1024 * 1024 {
                return Ok(false);
            }
            continue;
        }
        if let Some(status) = closed {
            return Ok(stopping.is_some() || (status.success() && ready));
        }
        if !connected
            && disconnect.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(2)
        {
            return Ok(stopping.is_some());
        }
        if stopping.is_some_and(|t: Instant| t.elapsed() > Duration::from_secs(2)) {
            return Ok(true);
        }
        if !ready && start.elapsed() > Duration::from_secs(90) {
            return Ok(false);
        }
        if stopping.is_none() && connected {
            match rx.recv_timeout(Duration::from_millis(30)) {
                Ok(command) => {
                    // Cada pedido chega como [ordem, número].
                    if command[0][0] == "quit" {
                        stopping = Some(Instant::now());
                    }
                    writeln!(
                        pipe,
                        "{}",
                        json!({"command":command[0],"request_id":command[1]})
                    )?;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(true),
                _ => (),
            }
        } else {
            thread::sleep(Duration::from_millis(30));
        }
    }
}

fn run(
    root: &Path,
    v: &Video,
    wid: u32,
    setup: &[String],
    rx: Receiver<Value>,
) -> Result<(), String> {
    let (server, pipe) = connection().map_err(|_| "Não foi possível conectar o player.")?;
    let mut options = Command::new(root.join("mpv.exe"));
    let headers = v
        .entry
        .hints
        .proxy_headers
        .as_ref()
        .filter(|h| !h.request.is_empty());
    // Signed URLs and proxy URLs may contain tokens. Keep them out of command lines.
    let remote =
        v.address.starts_with("https://") || v.address.starts_with("http://") || headers.is_some();
    if remote {
        options.arg("--idle=once");
    }
    let mut child = options
        .args([
            "--no-config",
            "--no-osc",
            "--no-input-default-bindings",
            "--no-input-terminal",
            "--no-terminal",
            "--no-window-dragging",
            "--no-border",
            "--focus-on=never",
            "--keep-open=no",
            "--cache=yes",
            "--demuxer-max-bytes=96MiB",
            "--demuxer-max-back-bytes=32MiB",
            "--stream-buffer-size=4MiB",
            "--hwdec=auto-safe",
            "--ytdl=no",
            "--audio-client-name=DESGRAÇAFLIX",
            "--osd-font=Segoe UI",
            "--osd-color=#FFF6E4",
        ])
        .arg(format!("--wid={wid}"))
        .args(setup)
        // This Kai build of MPV accepts an inherited duplex pipe as fd 0.
        .arg("--input-ipc-client=fd://0")
        .arg(format!("--script={}", root.join("player.lua").display()))
        .arg(format!("--start={}", v.entry.seconds))
        .args(if remote {
            vec![]
        } else {
            vec!["--", v.address.as_str()]
        })
        .stdin(Stdio::from(server))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .current_dir(root)
        .spawn()
        .map_err(|_| "MPV não encontrado.")?;
    let mut pipe = pipe;
    if let Some(headers) = headers {
        let values: Vec<_> = headers
            .request
            .iter()
            .filter(|(k, v)| {
                http::HeaderName::from_bytes(k.as_bytes()).is_ok()
                    && http::HeaderValue::from_str(v).is_ok()
            })
            .map(|(k, v)| format!("{k}: {v}"))
            .collect();
        if values.len() != headers.request.len()
            || writeln!(
                pipe,
                "{}",
                json!({"command":["set_property","http-header-fields",values]})
            )
            .is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cabeçalhos inválidos na fonte de vídeo.".into());
        }
    }
    // O nome aparece no painel de mídia do Windows.
    let _ = writeln!(
        pipe,
        "{}",
        json!({"command":["set_property","force-media-title",v.entry.name]})
    );
    if remote && writeln!(pipe, "{}", json!({"command":["loadfile",v.address]})).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Não foi possível enviar o endereço ao player.".into());
    }
    let result = pump(&mut child, pipe, rx);
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
    }
    if matches!(result, Ok(true)) {
        Ok(())
    } else {
        Err("Não foi possível reproduzir o vídeo. Tente outra fonte.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Cada ordem que a interface manda precisa ser aceita pelo MPV de verdade.
    #[test]
    #[ignore = "precisa do MPV em KAI_RUNTIME"]
    fn mpv_accepts_every_command() {
        let root = std::path::PathBuf::from(std::env::var_os("KAI_RUNTIME").unwrap());
        let (server, mut pipe) = connection().unwrap();
        let sub = std::env::temp_dir().join(format!("kai-teste-{}.srt", std::process::id()));
        std::fs::write(&sub, "1\n00:00:00,000 --> 00:01:00,000\nolá\n").unwrap();
        let mut child = Command::new(root.join("mpv.exe"))
            .args([
                "--no-config",
                "--no-terminal",
                "--vo=null",
                "--ao=null",
                "--volume-max=100",
                "--input-ipc-client=fd://0",
                "av://lavfi:testsrc=d=60",
            ])
            .stdin(Stdio::from(server))
            .spawn()
            .unwrap();
        let mut ask = |command: Value, id: i32| -> Value {
            writeln!(pipe, "{}", json!({"command":command,"request_id":id})).unwrap();
            let mut line = Vec::new();
            loop {
                let mut byte = [0];
                pipe.read_exact(&mut byte).unwrap();
                if byte[0] != b'\n' {
                    line.push(byte[0]);
                    continue;
                }
                let reply: Value = serde_json::from_slice(&line).unwrap();
                line.clear();
                if reply["request_id"] == id && reply.get("error").is_some() {
                    return reply;
                }
            }
        };
        let start = Instant::now();
        while ask(json!(["get_property", "time-pos"]), 1)["error"] != "success" {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "o vídeo não abriu"
            );
            thread::sleep(Duration::from_millis(50));
        }
        let mut id = 1;
        for (action, value) in [
            ("volume", 30.5),
            ("louder", 0.),
            ("quieter", 0.),
            ("mute", 0.),
            ("pause", 0.),
            ("seek", 0.5),
            ("forward", 0.),
            ("rewind", 0.),
            ("cycle-audio", 0.),
            ("cycle-sub", 0.),
            ("frame", 0.),
            ("stats", 0.),
        ] {
            id += 1;
            let reply = ask(command(action, value).unwrap(), id);
            assert_eq!(reply["error"], "success", "{action}");
            if action == "volume" {
                let now = ask(json!(["get_property", "volume"]), 900);
                assert_eq!(now["data"], 30.5);
            }
        }
        let reply = ask(subtitle(&sub, "Português", "pob"), 901);
        assert_eq!(reply["error"], "success", "legenda");
        let _ = writeln!(pipe, "{}", json!({"command":command("back", 0.)}));
        child.wait().unwrap();
        let _ = std::fs::remove_file(sub);
    }
}
