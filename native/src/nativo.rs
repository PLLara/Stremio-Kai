//! O que só o celular tem: sensores, rede, voz, galeria, atalhos do ícone, widget e trava.
//! O outro lado está em `java/app/desgracaflix/Nativo.java`.
use crate::{Event, State, Waited, android, som, write};
use slint::Model;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Phone {
    /// Um download espera a rede voltar ou mudar.
    pub held: bool,
    /// A pessoa mandou usar os dados móveis. Vale até trocar de rede.
    over: bool,
    /// O aparelho pediu economia de bateria ou menos movimento.
    saving: bool,
}
pub fn can(what: &str) -> bool {
    android::request("tem", what) == "sim"
}

impl State {
    /// Um recado do aparelho.
    pub fn native(&mut self, what: &str, value: String) {
        match what {
            "sacudiu" => self.shaken(),
            "voz" if !value.trim().is_empty() && !self.app.get_playing() => {
                self.handle(Event::Search(value));
            }
            "rede" => self.network(),
            "baixar" => self.handle(Event::Toggle),
            "economia" => {
                let saving = value == "sim";
                if saving != self.phone.saving {
                    self.phone.saving = saving;
                    self.apply_prefs();
                }
            }
            "guardou" if value == "sim" => {
                self.app.set_hint("Cópia salva. Ela inclui os endereços dos seus addons: não mande para qualquer um.".into());
                self.cue("success");
            }
            "guardou" if value == "nao" => {
                self.app
                    .set_hint("Não foi possível salvar nessa pasta.".into());
                self.cue("error");
            }
            "escolheu" if !value.is_empty() => {
                let file = PathBuf::from(value);
                self.file(Waited::Import, Some(file.clone()));
                let _ = std::fs::remove_file(file);
            }
            "bloco" => self.app.set_hint(
                if value == "1" {
                    "O bloco já está no painel rápido."
                } else {
                    "Bloco no painel rápido. Arraste o alto da tela para ver."
                }
                .into(),
            ),
            "galeria" if value == "sim" => {
                self.announce("Vídeo na galeria", "A cópia está na pasta DESGRACAFLIX.", 4);
                self.cue("success");
            }
            "galeria" => self.alert(
                "error",
                "Não consegui copiar para a galeria. Confira o espaço livre.",
            ),
            _ => (),
        }
    }
    /// Sacudir sorteia um título. Com a ficha de um aberta, sorteia outro.
    fn shaken(&mut self) {
        let quiet = self.app.get_panel().is_empty() || self.app.get_inspecting();
        if !self.prefs.shake || !quiet || self.app.get_playing() || self.entries.is_empty() {
            return;
        }
        self.handle(Event::Dice);
        // Por último, para o painel que abre não cortar a batida do sorteio.
        android::haptic("sorte");
    }

    // ---- Rede ----

    /// O que segura os downloads agora.
    pub fn barred(&self) -> Option<&'static str> {
        match android::request("rede", "").as_str() {
            "nenhuma" => Some("Sem internet. Continua sozinho quando ela voltar."),
            "medida" if self.prefs.wifi_only && !self.phone.over => Some("Esperando o Wi-Fi."),
            _ => None,
        }
    }
    /// A rede mudou, ou a preferência de só baixar no Wi-Fi.
    pub fn network(&mut self) {
        let now = android::request("rede", "");
        if now == "livre" {
            self.phone.over = false;
        }
        match self.barred() {
            None if self.phone.held && !self.running => self.release(),
            // Sem rede nenhuma o motor espera sozinho. Só a rede paga precisa parar.
            Some(_) if self.running && !self.phone.held && now == "medida" => {
                self.phone.held = true;
                self.pause();
            }
            _ => (),
        }
        if now != "nenhuma" && self.app.get_trouble() == 1 {
            self.handle(Event::Again(None));
        }
    }
    /// Mostra o download parado e o motivo. Ele continua no começo da fila.
    pub fn wait_network(&mut self, why: &str) {
        self.phone.held = true;
        let first = self.lib.queue.first().cloned().unwrap_or_default();
        let card = self
            .lib
            .partials
            .iter()
            .find(|e| e.pending.as_ref().is_some_and(|t| t.filename == first))
            .cloned();
        if let Some(e) = card {
            self.name_job(&e, &first);
        }
        self.app.set_job(why.into());
        self.app.set_job_detail(why.into());
        self.app.set_job_value(-1);
        self.app.set_job_action(
            if why.starts_with("Sem") {
                "Retomar"
            } else {
                "Usar dados"
            }
            .into(),
        );
        self.sync_download();
        self.relist();
        android::waiting(why);
    }
    /// O toque no botão do download que esperava a rede.
    pub fn insist(&mut self) {
        self.phone.over = true;
        self.release();
    }
    pub fn release(&mut self) {
        self.phone.held = false;
        self.clear_job();
        self.app.set_job_action("".into());
        match self.job.take() {
            Some(v) if v.torrent.as_ref().is_some_and(|t| t.ready()) => {
                self.enqueue(&v.filename.clone(), true);
            }
            Some(v) => {
                let free = self.app.get_panel().is_empty();
                self.start_quietly(v, free);
            }
            None => self.advance(),
        }
    }

    // ---- O que aparece fora do aplicativo ----

    /// O último filme vai para o widget e para os atalhos do ícone.
    pub fn shelf_out(&self) {
        let secret = self.prefs.private || (self.prefs.lock && can("trava"));
        let last = self.lib.recent(1).into_iter().next().filter(|_| !secret);
        let text = last.map_or(String::new(), |e| {
            let left = e.duration.saturating_sub(e.seconds).div_ceil(60);
            let line: Vec<_> = [
                e.code(),
                if e.seconds > 0 && left > 0 {
                    format!("Faltam {left} min")
                } else {
                    String::new()
                },
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
            serde_json::json!({
                "title": e.name,
                "text": if line.is_empty() { "Toque para assistir".into() } else { line.join(" · ") },
                "cover": self.cover_file(&e),
                "part": (e.seconds * 100).checked_div(e.duration).unwrap_or(0),
            })
            .to_string()
        });
        android::request("continuar", &text);
    }
    fn cover_file(&self, e: &crate::catalog::Entry) -> PathBuf {
        crate::art::card(&self.data.join("covers"), e)
    }
    /// Um atalho do ícone, o widget ou o bloco do painel rápido.
    pub fn called(&mut self, what: &str) {
        match what {
            "continuar" => {
                let Some(e) = self.lib.recent(1).into_iter().next() else {
                    return;
                };
                if let Some(p) = self.player.as_mut() {
                    // O catálogo só volta à frente quando a tela do filme sai.
                    self.after = Some(e);
                    p.send("back", 0.);
                } else {
                    self.open(e);
                }
            }
            "lista" if self.player.is_none() => {
                self.app.set_part(0);
                self.handle(Event::Navigate(3));
            }
            "voz" => {
                android::request("voz", "");
            }
            _ => (),
        }
    }

    // ---- Ajustes ----

    pub fn tell_phone(&self) {
        let p = &self.prefs;
        let order = serde_json::json!({
            "haptics": p.haptics,
            "shake": p.shake,
            "tilt": p.tilt && !p.calm && !self.phone.saving,
            "lock": p.lock && can("trava"),
        });
        android::request("configurar", &order.to_string());
        self.shelf_out();
    }
    pub fn saving(&self) -> bool {
        self.phone.saving
    }
    pub fn save_copy(&self) {
        let file = self.data.join("desgracaflix-biblioteca.json");
        if write(&file, &self.lib).is_err()
            || android::request("guardar", &file.to_string_lossy()).is_empty()
        {
            self.app
                .set_hint("Este aparelho não tem onde salvar a cópia.".into());
        }
    }
    pub fn to_gallery(&mut self, file: &Path) {
        self.dismiss();
        self.note("Copiando para a galeria…");
        android::request("galeria", &file.to_string_lossy());
    }
    /// Nome e página do título, para mandar a alguém. Nada da biblioteca vai junto.
    pub fn share(&self, i: usize) {
        let Some(e) = self.entries.get(i) else { return };
        let page = if e.id.starts_with("tt") && e.id[2..].bytes().all(|c| c.is_ascii_digit()) {
            format!("\nhttps://www.imdb.com/title/{}/", e.id)
        } else {
            String::new()
        };
        android::request("compartilhar", &format!("{}{page}", e.name));
    }
}
/// O aparelho inclinou. Só vale enquanto a capa do destaque ou o balde da tela vazia estão à vista.
pub fn tilted(app: &crate::App, x: f32, y: f32) {
    let empty = app.get_entries().row_count() == 0;
    let hero = matches!(app.get_section(), 0..=2 | 8) && app.get_scroll_offset() > -260.;
    if app.get_panel().is_empty() && !app.get_playing() && (empty || hero) {
        app.set_tilt_x(x);
        app.set_tilt_y(y);
    }
}
/// A vibração acompanha a deixa, mesmo com os sons desligados.
pub fn felt(name: &str) {
    android::haptic(name);
    som::play(name);
}
