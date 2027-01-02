//! Ajustes, menus dos cartões, cópia de segurança e o que chega de fora do aplicativo.
use crate::{
    Action, Event, State, Waited,
    ajustes::{self, Key},
    catalog::{self, Entry, Library, Source},
    frame, lugar, post, read, sistema, som, write,
};
use slint::{ModelRc, SharedString, VecModel};
use std::{fs, path::Path, path::PathBuf, thread};

fn on(yes: bool) -> String {
    if yes { "Ligado" } else { "Desligado" }.into()
}
type Line = (&'static str, &'static str, String, Key, i32);

const SHORTCUTS: &str = "No catálogo: setas andam, Enter abre, Menu ou botão direito mostra mais, Ctrl+K busca, F1 mostra esta lista.";
const PLAYER_KEYS: [(&str, &str); 14] = [
    ("Pausar e continuar", "Espaço"),
    ("Voltar e avançar", "← →"),
    ("Volume", "↑ ↓ ou roda"),
    ("Sem som", "M"),
    ("Tela cheia", "F ou F11"),
    ("Player suspenso", "I"),
    ("Áudio, legendas, ajustes", "A, J, O"),
    ("Episódio anterior e próximo", "B, N"),
    ("Pular abertura", "Enter"),
    ("Mais devagar e mais rápido", "[ ]"),
    ("Salvar imagem", "S"),
    ("Quadro a quadro", "."),
    ("Informações do vídeo", "Tab"),
    ("Baixar", "Ctrl+D"),
];
const PAD_KEYS: [(&str, &str); 8] = [
    ("Andar e escolher", "Direcional e A"),
    ("Voltar", "B"),
    ("Mais opções de um título", "X"),
    ("Buscar", "Y"),
    ("Trocar de seção", "LB, RB"),
    ("Ajustes", "Menu"),
    ("No filme: pausar, legendas, opções", "A, X, Y"),
    ("No filme: episódios, tela cheia", "LB e RB, View"),
];

impl State {
    fn lines(&self) -> Vec<Line> {
        let p = &self.prefs;
        let desk = cfg!(mesa);
        let phone = cfg!(target_os = "android");
        let mut out: Vec<Line> = vec![];
        if desk {
            out.push((
                "Janela",
                "Fechar no X deixa o app na bandeja",
                on(p.tray),
                Key::Tray,
                13,
            ));
            out.push((
                "",
                if cfg!(windows) {
                    "Abrir junto com o Windows"
                } else {
                    "Abrir ao ligar o computador"
                },
                on(sistema::autostart()),
                Key::Autostart,
                13,
            ));
            out.push((
                "",
                "Abrir links magnet: e stremio:",
                on(sistema::links()),
                Key::Links,
                12,
            ));
            out.push((
                "",
                "Tamanho da interface",
                format!("{}%", p.zoom),
                Key::Zoom,
                18,
            ));
            out.push(("", "Controle de videogame", on(p.pad), Key::Pad, 13));
        }
        let head = if desk { "" } else { "Janela" };
        out.push((head, "Menos animações", on(p.calm), Key::Calm, 13));
        let level = ["Mudo", "Baixo", "Normal"][self.app.get_sound().clamp(0, 2) as usize];
        out.push(("", "Sons da interface", level.into(), Key::Sound, 16));
        if desk || phone {
            out.push(("Avisos", "Notificações", on(p.notify), Key::Notify, 15));
            out.push((
                "",
                "Avisar de episódios novos da Minha lista",
                on(p.episodes),
                Key::Episodes,
                15,
            ));
        }
        #[cfg(target_os = "android")]
        if !crate::android::tv() {
            use crate::nativo::can;
            let mut own: Vec<Line> = vec![];
            if can("vibrar") {
                let level = ["Desligada", "Leve", "Normal"][p.haptics.clamp(0, 2) as usize];
                own.push(("", "Vibração ao tocar", level.into(), Key::Haptics, 20));
            }
            if can("movimento") {
                own.push(("", "Sacudir sorteia um título", on(p.shake), Key::Shake, 20));
                own.push(("", "Inclinar mexe a capa do destaque", on(p.tilt), Key::Tilt, 20));
                own.push(("", "Virar a tela para baixo pausa o filme", on(p.flip), Key::Flip, 20));
            }
            if can("trava") {
                own.push(("", "Trancar com a digital ou senha", on(p.lock), Key::Lock, 21));
            }
            if can("widget") {
                let label = "Pôr o widget na tela inicial";
                own.push(("", label, String::new(), Key::Widget, 20));
            }
            if can("bloco") {
                let label = "Pôr o bloco no painel rápido";
                own.push(("", label, String::new(), Key::Tile, 20));
            }
            if let Some(first) = own.first_mut() {
                first.0 = "Celular";
            }
            out.append(&mut own);
        }
        out.push((
            "Player",
            "Próximo episódio automático",
            on(p.autoplay),
            Key::Autoplay,
            17,
        ));
        if desk {
            out.push((
                "",
                "Idioma do áudio",
                ajustes::language(&p.audio).into(),
                Key::Audio,
                16,
            ));
        }
        if desk || phone {
            out.push((
                "",
                "Idioma da legenda",
                ajustes::language(&p.subs).into(),
                Key::Subs,
                7,
            ));
            out.push((
                "",
                "Tamanho da legenda",
                format!("{}%", p.sub_size),
                Key::SubSize,
                7,
            ));
        }
        if desk {
            out.push((
                "",
                "Altura da legenda",
                if p.sub_pos == 100 {
                    "No pé".into()
                } else {
                    format!("{}% acima", 100 - p.sub_pos)
                },
                Key::SubPos,
                7,
            ));
        }
        if desk || phone {
            out.push((
                "",
                "Botões de voltar e avançar",
                format!("{} s", p.jump),
                Key::Jump,
                17,
            ));
        }
        if desk {
            out.push(("", "Volume até 150%", on(p.boost), Key::Boost, 16));
            let folder = self.videos.to_string_lossy();
            let tail: String = folder
                .chars()
                .rev()
                .take(34)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            out.push((
                "Downloads",
                "Pasta dos vídeos",
                if tail.len() < folder.len() {
                    format!("…{tail}")
                } else {
                    tail
                },
                Key::Folder,
                4,
            ));
        }
        if phone {
            out.push((
                "Downloads",
                "Continuar a fila ao abrir",
                on(p.resume),
                Key::Resume,
                1,
            ));
            out.push((
                "",
                "Baixar só no Wi-Fi",
                on(p.wifi_only),
                Key::WifiOnly,
                1,
            ));
        }
        if desk {
            out.push((
                "",
                "Continuar a fila ao abrir",
                on(p.resume),
                Key::Resume,
                1,
            ));
            out.push((
                "",
                "Guardar legenda em português junto",
                on(p.keep_subs),
                Key::KeepSubs,
                7,
            ));
        }
        out.push((
            "Privacidade e dados",
            "Não guardar o que assisto nem busco",
            on(p.private),
            Key::Private,
            11,
        ));
        out.push((
            "",
            "Limpar histórico, vistos e buscas",
            String::new(),
            Key::Forget,
            2,
        ));
        out.push(("", "Limpar capas guardadas", String::new(), Key::Covers, 2));
        #[cfg(target_os = "android")]
        let copies = !crate::android::tv();
        #[cfg(not(target_os = "android"))]
        let copies = desk;
        if copies {
            out.push((
                "",
                "Salvar uma cópia da biblioteca…",
                String::new(),
                Key::Export,
                4,
            ));
            out.push(("", "Restaurar uma cópia…", String::new(), Key::Import, 4));
        }
        if desk {
            out.push((
                "Ajuda",
                "Atalhos do teclado e do controle",
                String::new(),
                Key::Keys,
                19,
            ));
        }
        out.push((
            if desk { "" } else { "Ajuda" },
            "Sobre o DESGRAÇAFLIX",
            String::new(),
            Key::About,
            19,
        ));
        out
    }
    pub fn settings(&mut self) {
        let lines = self.lines();
        self.dialog(
            "Ajustes",
            "Cada mudança vale na hora.",
            lines
                .iter()
                .map(|l| (l.1.to_owned(), Action::Set(l.3)))
                .collect(),
        );
        self.app.set_option_icons(ModelRc::new(VecModel::from(
            lines.iter().map(|l| l.4).collect::<Vec<_>>(),
        )));
        self.set_heads(lines.iter().map(|l| l.0.into()).collect());
        self.set_values(lines.iter().map(|l| l.2.as_str().into()).collect());
    }
    pub fn set_heads(&self, heads: Vec<SharedString>) {
        self.app
            .set_option_heads(ModelRc::new(VecModel::from(heads)));
    }
    pub fn set_values(&self, values: Vec<SharedString>) {
        use slint::Model;
        // Troca só o texto de cada linha. A lista, a rolagem e o foco ficam como estão.
        let old = self.app.get_option_values();
        if old.row_count() == values.len() && !values.is_empty() {
            for (i, v) in values.into_iter().enumerate() {
                if old.row_data(i).as_ref() != Some(&v) {
                    old.set_row_data(i, v);
                }
            }
        } else {
            self.app
                .set_option_values(ModelRc::new(VecModel::from(values)));
        }
    }
    pub fn save_prefs(&self) {
        if write(&self.data.join("ajustes.json"), &self.prefs).is_err() {
            self.alert("error", "Não foi possível guardar os ajustes.");
        }
    }
    /// Aplica no sistema o que as preferências dizem.
    pub fn apply_prefs(&self) {
        #[cfg(target_os = "android")]
        let still = self.saving();
        #[cfg(not(target_os = "android"))]
        let still = false;
        self.app
            .set_motion(frame::animations_enabled() && !self.prefs.calm && !still);
        self.app
            .set_loudest(if self.prefs.boost { 150. } else { 100. });
        #[cfg(mesa)]
        crate::controle::enable(self.prefs.pad);
        #[cfg(target_os = "android")]
        self.tell_phone();
    }
    pub fn refresh_settings(&self) {
        if self.app.get_panel() == "Ajustes" {
            self.set_values(self.lines().iter().map(|l| l.2.as_str().into()).collect());
        }
    }
    pub fn set(&mut self, key: Key) {
        let refresh = |s: &mut State| s.refresh_settings();
        if self.prefs.turn(key) {
            self.save_prefs();
            self.apply_prefs();
            match key {
                Key::Zoom => post(Event::Scale),
                Key::Tray if self.prefs.tray => {
                    sistema::tray();
                }
                Key::Episodes if self.prefs.episodes => self.look_for_episodes(),
                #[cfg(target_os = "android")]
                Key::WifiOnly => self.network(),
                _ => (),
            }
            self.cue("toggle-liga");
            refresh(self);
            return;
        }
        match key {
            Key::Sound => {
                post(Event::Sound);
                post(Event::Refresh);
                return;
            }
            Key::Autostart => {
                if !sistema::set_autostart(!sistema::autostart()) {
                    self.app.set_hint("O sistema não deixou mudar o início automático.".into());
                }
                self.cue("toggle-liga");
            }
            Key::Links => {
                if !sistema::set_links(!sistema::links()) {
                    self.app.set_hint("O sistema não deixou mudar os links.".into());
                }
                self.cue("toggle-liga");
            }
            Key::Folder => {
                thread::spawn(|| {
                    let folder = sistema::pick_folder("Onde guardar os vídeos baixados");
                    post(Event::File(Waited::Folder, folder));
                });
            }
            #[cfg(target_os = "android")]
            Key::Widget | Key::Tile => {
                crate::android::request(if key == Key::Tile { "bloco" } else { "widget" }, "");
            }
            #[cfg(target_os = "android")]
            Key::Export => self.save_copy(),
            #[cfg(target_os = "android")]
            Key::Import => {
                crate::android::request("escolher", "application/json");
            }
            #[cfg(not(target_os = "android"))]
            Key::Export => {
                thread::spawn(|| {
                    let file = sistema::pick_file(
                        "Salvar cópia da biblioteca",
                        &["Biblioteca", "*.json"],
                        Some("desgracaflix-biblioteca.json"),
                    );
                    post(Event::File(Waited::Export, file));
                });
            }
            #[cfg(not(target_os = "android"))]
            Key::Import => {
                thread::spawn(|| {
                    let file = sistema::pick_file(
                        "Escolha a cópia da biblioteca",
                        &["Biblioteca", "*.json"],
                        None,
                    );
                    post(Event::File(Waited::Import, file));
                });
            }
            Key::Forget => self.dialog(
                "Limpar histórico?",
                "Apaga Continuar assistindo, as marcas de visto e as buscas recentes. Minha lista e os downloads ficam.",
                vec![
                    ("Voltar aos ajustes".into(), Action::Settings),
                    ("Limpar".into(), Action::Forget),
                ],
            ),
            Key::Covers => {
                let n = fs::read_dir(self.data.join("covers"))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|f| f.path().extension().is_some_and(|e| e == "jpg"))
                    .filter(|f| fs::remove_file(f.path()).is_ok())
                    .count();
                self.app.set_hint(
                    format!("{n} imagens apagadas. Elas voltam quando você abrir o catálogo.").as_str().into(),
                );
                self.cue("success-leve");
            }
            Key::Keys => {
                let list: Vec<_> = PLAYER_KEYS.iter().chain(&PAD_KEYS).collect();
                self.dialog(
                    "Atalhos",
                    SHORTCUTS,
                    list.iter().map(|k| (k.0.to_owned(), Action::Nothing)).collect(),
                );
                self.set_heads(
                    (0..list.len())
                        .map(|i| match i {
                            0 => "No filme, pelo teclado".into(),
                            n if n == PLAYER_KEYS.len() => "Controle de videogame".into(),
                            _ => "".into(),
                        })
                        .collect(),
                );
                self.set_values(list.iter().map(|k| k.1.into()).collect());
            }
            Key::About => {
                self.dialog(
                    "DESGRAÇAFLIX",
                    &format!(
                        "Versão {}. Programa livre, licença GPL-3.0. Usa stremio-core, Slint e mpv. Não hospeda vídeo nenhum: quem entrega são os addons que você instala.",
                        env!("CARGO_PKG_VERSION")
                    ),
                    vec![
                        ("Abrir a pasta de dados".into(), Action::Data),
                        ("Voltar aos ajustes".into(), Action::Settings),
                    ],
                );
            }
            _ => (),
        }
        refresh(self);
    }
    pub fn forget_all(&mut self) {
        self.lib.history.clear();
        self.lib.watched.clear();
        self.lib.searches.clear();
        self.lib.tracks.clear();
        if self.save() {
            self.nav(
                if matches!(self.page, 5..=7) {
                    3
                } else {
                    self.page
                },
                String::new(),
            );
            self.alert("success", "Histórico limpo.");
        }
    }
    /// Resposta de uma janela do sistema. Nada escolhido não muda nada.
    pub fn file(&mut self, what: Waited, file: Option<PathBuf>) {
        let Some(file) = file else { return };
        match what {
            Waited::Folder => {
                self.videos = file.clone();
                self.prefs.folder = Some(file);
                self.save_prefs();
                self.settings();
                self.app.set_hint(
                    "Os próximos downloads vão para a pasta nova. Os antigos continuam onde estavam.".into(),
                );
            }
            Waited::Subtitle => self.local_subtitle(&file),
            Waited::Export => {
                let done = write(&file, &self.lib).is_ok();
                self.app.set_hint(
                    if done {
                        "Cópia salva. Ela inclui os endereços dos seus addons: não mande para qualquer um."
                    } else {
                        "Não foi possível salvar nessa pasta."
                    }
                    .into(),
                );
                self.cue(if done { "success" } else { "error" });
            }
            Waited::Import => {
                let lib = fs::read(&file)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Library>(&b).ok());
                let Some(lib) = lib else {
                    self.app
                        .set_hint("Este arquivo não é uma cópia da biblioteca.".into());
                    self.cue("error");
                    return;
                };
                // A atual fica ao lado, para desfazer.
                let _ = fs::copy(
                    self.data.join("library.json"),
                    self.data.join("library-antes-de-restaurar.json"),
                );
                self.lib = lib;
                if self.save() {
                    self.nav(0, String::new());
                    self.alert("success", "Biblioteca restaurada.");
                }
            }
        }
    }
    pub fn local_subtitle(&mut self, file: &Path) {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let ok = fs::metadata(file).is_ok_and(|m| m.len() < 12_000_000)
            && fs::read(file).ok().is_some_and(|data| {
                self.player
                    .as_mut()
                    .is_some_and(|p| p.load_subtitle(&data, "", &name).is_ok())
            });
        self.tell(if ok {
            "Legenda carregada"
        } else {
            "Não consegui abrir essa legenda"
        });
    }

    // ---- Menus dos cartões ----

    pub fn recent_menu(&mut self, i: usize) {
        let Some(e) = self.recent.get(i).cloned() else {
            return;
        };
        let mut rows = vec![];
        let fresh = Entry {
            seconds: 0,
            ..e.clone()
        };
        rows.push((
            if e.seconds > 0 {
                format!("Continuar de {}", crate::clock(e.seconds as f64))
            } else {
                "Assistir".into()
            },
            Action::Open(e.clone()),
        ));
        if e.seconds > 0 {
            rows.push(("Assistir desde o começo".into(), Action::Restart(fresh)));
        }
        if e.season.is_some() {
            rows.push(("Ver todos os episódios".into(), Action::Series(e.clone())));
        }
        rows.push(("Marcar como visto".into(), Action::Seen(e.clone())));
        rows.push((
            "Tirar de Continuar assistindo".into(),
            Action::Drop(e.clone()),
        ));
        let icons = rows
            .iter()
            .map(|(_, a)| match a {
                Action::Seen(_) => 14,
                Action::Drop(_) => 2,
                Action::Series(_) => 8,
                _ => 0,
            })
            .collect::<Vec<_>>();
        self.dialog(&e.name.clone(), &e.card_meta(), rows);
        self.app
            .set_option_icons(ModelRc::new(VecModel::from(icons)));
    }
    pub fn file_menu(&mut self, i: usize) {
        let Some(e) = self.entries.get(i).cloned() else {
            return;
        };
        let mut rows = vec![];
        if let Some(file) = e.local.clone() {
            rows.push(("Assistir".into(), Action::Open(e.clone())));
            if e.seconds > 0 {
                rows.push((
                    "Assistir desde o começo".into(),
                    Action::Restart(Entry {
                        seconds: 0,
                        ..e.clone()
                    }),
                ));
            }
            rows.push(("Mostrar na pasta".into(), Action::Show(file.clone())));
            rows.push(("Apagar este vídeo".into(), Action::Ask(e.clone())));
        } else if let Some(t) = &e.pending {
            let now = self.running && self.job.as_ref().is_some_and(|j| j.filename == t.filename);
            if now {
                rows.push(("Pausar".into(), Action::Pause));
            } else {
                rows.push(("Baixar agora".into(), Action::Open(e.clone())));
                if self.lib.queue.contains(&t.filename) {
                    rows.push(("Tirar da fila".into(), Action::Unqueue(t.filename.clone())));
                }
            }
            rows.push((
                "Mostrar na pasta".into(),
                Action::Show(self.videos.join(format!("{}.part", t.filename))),
            ));
            rows.push((
                "Desistir e apagar o que já baixou".into(),
                Action::Ask(e.clone()),
            ));
        }
        // No Android a pasta do aplicativo não abre em outro lugar. A galeria abre.
        #[cfg(target_os = "android")]
        {
            rows.retain(|(_, a)| !matches!(a, Action::Show(_)));
            if let Some(file) = e.local.clone().filter(|_| crate::nativo::can("galeria")) {
                rows.insert(
                    rows.len() - 1,
                    ("Copiar para a galeria".into(), Action::Gallery(file)),
                );
            }
        }
        let icons = rows
            .iter()
            .map(|(_, a)| match a {
                Action::Ask(_) => 2,
                Action::Show(_) => 4,
                Action::Open(e) if e.pending.is_some() => 1,
                #[cfg(target_os = "android")]
                Action::Gallery(_) => 4,
                _ => 0,
            })
            .collect::<Vec<_>>();
        self.dialog(&e.name.clone(), &e.card_meta(), rows);
        self.app
            .set_option_icons(ModelRc::new(VecModel::from(icons)));
    }
    pub fn ask_delete(&mut self, e: Entry) {
        let partial = e.pending.is_some();
        self.dialog(
            if partial {
                "Desistir do download?"
            } else {
                "Apagar o vídeo?"
            },
            &if partial {
                format!("{} sai da fila e o que já baixou é apagado.", e.name)
            } else if cfg!(target_os = "android") {
                // O Android não tem Lixeira para os arquivos do aplicativo.
                format!("{} é apagado de vez.", e.name)
            } else {
                format!("{} vai para a Lixeira.", e.name)
            },
            vec![
                ("Deixar como está".into(), Action::Back),
                (
                    if partial {
                        "Apagar o parcial"
                    } else if cfg!(target_os = "android") {
                        "Apagar"
                    } else {
                        "Mandar para a Lixeira"
                    }
                    .into(),
                    Action::Delete(e),
                ),
            ],
        );
    }
    pub fn delete(&mut self, e: Entry) {
        let file = match (&e.local, &e.pending) {
            (Some(file), _) => file.clone(),
            (_, Some(t)) => self.videos.join(format!("{}.part", t.filename)),
            _ => return,
        };
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let busy = self
            .player
            .as_ref()
            .is_some_and(|p| Path::new(&p.video.address) == file);
        if busy {
            self.alert(
                "warning",
                "Este vídeo está aberto no player. Feche antes de apagar.",
            );
            return;
        }
        if let Some(t) = &e.pending {
            // Um download em andamento solta o arquivo ao parar, e o apagamento acontece lá.
            if self.running && self.job.as_ref().is_some_and(|j| j.filename == t.filename) {
                self.discard = true;
                self.pause();
                return;
            }
            if file.exists() && fs::remove_file(&file).is_err() {
                self.alert("error", "Não foi possível apagar. O arquivo está em uso.");
                return;
            }
            let name = t.filename.clone();
            self.drop_partial(&name);
        } else if !sistema::trash(&file) {
            self.alert("error", "Não foi possível apagar. O arquivo está em uso.");
            return;
        } else {
            self.lib.files.remove(&name);
        }
        self.save();
        self.reload();
        self.alert("success-leve", "Apagado.");
    }
    pub fn drop_partial(&mut self, name: &str) {
        self.lib
            .partials
            .retain(|e| e.pending.as_ref().is_some_and(|t| t.filename != name));
        self.lib.queue.retain(|q| q != name);
        if self.job.as_ref().is_some_and(|j| j.filename == name) {
            self.job = None;
            self.clear_job();
            self.app.set_job_action("".into());
        }
    }

    // ---- O que chega de fora ----

    /// Um link, um arquivo solto na janela ou o pedido de outra cópia do aplicativo.
    pub fn arrive(&mut self, text: &str) {
        let text = text.trim().trim_matches('"');
        if text == "--bandeja" {
            return;
        }
        if text == "--sair" {
            self.quit();
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(what) = text.strip_prefix("desgracaflix:") {
            self.called(what);
            return;
        }
        let path = Path::new(text);
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        // Uma legenda solta em cima do filme não precisa trazer a janela para a frente.
        if matches!(ext.as_str(), "srt" | "ass" | "ssa" | "vtt") && path.is_file() {
            if self.player.is_some() {
                self.local_subtitle(path);
            } else {
                self.alert("warning-leve", "Abra um filme antes de soltar a legenda.");
            }
            return;
        }
        sistema::show();
        if text.is_empty() {
            return;
        }
        if path.is_file() {
            if catalog::video(path) {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let e = Entry {
                    id: format!("local-{name}"),
                    kind: "local".into(),
                    name,
                    local: Some(path.to_path_buf()),
                    ..Default::default()
                };
                self.open(e);
            } else {
                self.alert("warning", "Solte um vídeo, uma legenda ou um link magnet.");
            }
            return;
        }
        let text = catalog::scheme(text);
        if text.starts_with("magnet:") || text.starts_with("stremio:") || text.starts_with("http") {
            self.handle(Event::Search(text.into_owned()));
        }
    }
    /// Uma série da lista ganhou episódio. Roda ao abrir e a cada meio dia.
    pub fn look_for_episodes(&mut self) {
        let list = crate::addons::usable(&self.descriptors());
        let series: Vec<Entry> = self
            .lib
            .saved
            .iter()
            .filter(|e| e.kind == "series")
            .take(40)
            .cloned()
            .collect();
        if series.is_empty() {
            return;
        }
        thread::spawn(move || {
            let mut out = vec![];
            for e in series {
                let Ok(rows) = crate::addons::metadata(&e, &list) else {
                    continue;
                };
                out.push((e, rows));
            }
            post(Event::Air(out));
        });
    }
    pub fn aired(&mut self, found: Vec<(Entry, Vec<Entry>)>) {
        let today = chrono::Local::now().date_naive();
        let mut news = vec![];
        for (e, mut rows) in found {
            rows.retain(|r| r.season.is_some_and(|s| s > 0));
            rows.sort_by_key(|r| (r.season, r.number));
            let coming = rows.iter().find(|r| r.unaired(today));
            let last = rows
                .iter()
                .rev()
                .find(|r| !r.unaired(today) && !r.airdate.is_empty());
            if let Some(last) = last {
                let old = self
                    .lib
                    .known
                    .insert(e.id.clone(), last.identifier().to_owned());
                // Na primeira consulta só anota, para não avisar de série antiga.
                if old.is_some_and(|o| o != last.identifier()) {
                    news.push((e.name.clone(), last.code()));
                }
                let text = if !self.lib.seen(last) && rows.iter().any(|r| self.lib.seen(r)) {
                    format!("Novo para você   •   {}", last.code())
                } else if let Some(c) = coming {
                    format!("{}   •   {}", c.code(), c.airdate)
                } else {
                    String::new()
                };
                if text.is_empty() {
                    self.lib.air.remove(&e.id);
                } else {
                    self.lib.air.insert(e.id.clone(), text);
                }
            }
        }
        self.save();
        if self.player.is_none() {
            self.relist();
        }
        match news.as_slice() {
            [] => (),
            [(name, code)] => self.announce("Episódio novo", &format!("{name} · {code}"), 3),
            many => self.announce(
                "Episódios novos",
                &many
                    .iter()
                    .map(|n| n.0.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                3,
            ),
        }
    }
    /// Aviso do Windows quando a janela não está na frente. Clicar nele abre a seção.
    pub fn announce(&mut self, title: &str, text: &str, page: i32) {
        self.note(&format!("{title}: {text}"));
        self.notified = page;
        if self.prefs.notify && !frame::focused() {
            sistema::notify(title, text);
        }
    }
    pub fn open_data(&self) {
        let _ = lugar::open(&self.data);
    }
}
/// Lidas antes da janela existir.
pub fn prefs(data: &Path) -> ajustes::Prefs {
    read(&data.join("ajustes.json"))
}
pub fn level(data: &Path) -> i32 {
    let level = fs::read(data.join("som.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<i32>(&b).ok())
        .unwrap_or(2)
        .clamp(0, 2);
    som::start(level);
    level
}
/// Um magnet vira a fonte direto; o resto passa pela busca.
pub fn torrent(e: &Entry) -> Source {
    let (hash, index) = e.episode.split_once(':').unwrap_or((&e.id, ""));
    Source::Torrent {
        hash: hash.to_owned(),
        index: index.parse().ok(),
        trackers: e.magnet_trackers.clone(),
    }
}
