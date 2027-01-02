use super::{Action, Event, State, account, addons, host, post, transport};
use crate::catalog::{self, Entry, Result};
use std::thread;
use stremio_core::{
    constants::CINEMETA_URL,
    types::{addon::*, api::LinkCodeResponse},
};

#[derive(Clone)]
pub struct Shelf {
    pub name: String,
    pub provider: String,
    pub catalog: ManifestCatalog,
    pub request: ResourceRequest,
    pub offset: usize,
}
impl Shelf {
    fn new(d: &Descriptor, c: &ManifestCatalog, directory: bool) -> Self {
        let mut params = c.default_required_extra().unwrap_or_default();
        // Há catálogos que exigem dizer de onde começar, mesmo na primeira página.
        if c.extra.iter().any(|p| p.name == "skip" && p.is_required)
            && !params.iter().any(|p| p.name == "skip")
        {
            params.push(addons::extra("skip", 0));
        }
        let path = ResourcePath::with_extra(
            if directory {
                "addon_catalog"
            } else {
                "catalog"
            },
            &c.r#type,
            &c.id,
            &params,
        );
        Self {
            provider: d.manifest.name.clone(),
            name: format!(
                "{} · {} · {}",
                d.manifest.name,
                c.name.as_ref().unwrap_or(&c.id),
                c.r#type
            ),
            catalog: c.clone(),
            request: ResourceRequest::new(d.transport_url.clone(), path),
            offset: 0,
        }
    }
    pub fn with(mut self, prop: &ExtraProp, value: Option<String>) -> Self {
        let path = &mut self.request.path;
        path.extra = std::mem::take(&mut path.extra).extend_one(prop, value);
        path.extra.retain(|x| x.name != "skip");
        self.offset = 0;
        if self
            .catalog
            .extra
            .iter()
            .any(|p| p.name == "skip" && p.is_required)
        {
            return self.page(0);
        }
        self
    }
    /// O addon aceita pedir a partir de um ponto da lista.
    pub fn pages(&self) -> bool {
        self.catalog.extra.iter().any(|p| p.name == "skip")
    }
    pub fn page(mut self, skip: usize) -> Self {
        self.offset = skip;
        self.request.path.extra.retain(|x| x.name != "skip");
        self.request.path.extra.push(addons::extra("skip", skip));
        self
    }
}
pub enum Page {
    Catalogs,
    Detail(String),
    Delete(String),
    Forget(String),
    Refresh(String),
    Official,
    Directory(ResourceRequest),
    Candidates(Vec<Descriptor>),
    Preview(Descriptor),
    Service,
    Account,
    Code(LinkCodeResponse),
    Read(String),
    Imported(account::Account),
    Apply(Vec<Descriptor>),
    Connect(account::Account),
    Disconnect,
    Sync,
    Filters(Shelf),
    Edit(Shelf, ExtraProp),
    Open(Shelf),
    Loaded(Shelf, Vec<Entry>),
    External(String),
}
fn row(label: impl Into<String>, page: Page) -> (String, Action) {
    (label.into(), Action::Hub(Box::new(page)))
}
fn description(d: &Descriptor) -> String {
    let m = &d.manifest;
    let mut features = vec![];
    if !m.catalogs.is_empty() {
        features.push("Catálogos");
    }
    if !m.addon_catalogs.is_empty() {
        features.push("Diretório");
    }
    for r in &m.resources {
        match r.name() {
            "stream" => features.push("Vídeos"),
            "meta" => features.push("Detalhes"),
            "subtitles" => features.push("Legendas"),
            _ => (),
        }
    }
    if m.behavior_hints.configuration_required {
        features.push("Requer configuração");
    }
    format!("{}  ·  {}", m.name, features.join(", "))
}
fn configure(d: &Descriptor) -> Option<(String, Action)> {
    let url = d.transport_url.as_str().strip_suffix("/manifest.json")?;
    Some(row(
        "Configurar no navegador",
        Page::External(format!("{url}/configure")),
    ))
}
impl State {
    pub fn descriptors(&self) -> Vec<Descriptor> {
        let mut list = self.lib.installed.clone();
        if let Some(account) = &self.account {
            for item in &account.items {
                if !list.iter().any(|d| d.transport_url == item.transport_url) {
                    list.push(item.clone());
                }
            }
        }
        list
    }
    pub fn sync_account(&mut self) {
        if let Some(account) = &self.account {
            self.sync_id += 1;
            let id = self.sync_id;
            let key = account.key.clone();
            thread::spawn(move || post(Event::Synced(id, account::Account::fetch(key))));
        }
    }
    pub fn addons(&mut self) {
        let mut rows = vec![
            row("Explorar catálogos", Page::Catalogs),
            if self.account.is_some() {
                row("Atualizar da conta Stremio", Page::Sync)
            } else {
                row("Importar da conta Stremio", Page::Account)
            },
            row("Addons oficiais do Stremio", Page::Official),
            row(
                "Descobrir addons da comunidade",
                Page::Directory(ResourceRequest::new(
                    CINEMETA_URL.clone(),
                    ResourcePath::without_extra("addon_catalog", "all", "community"),
                )),
            ),
        ];
        if self.account.is_some() {
            rows.push(row(
                "Desconectar conta e retirar os addons sincronizados",
                Page::Disconnect,
            ));
        }
        let list = self.descriptors();
        let (first, count) = (rows.len(), list.len());
        for d in &list {
            rows.push(row(
                description(d),
                Page::Detail(d.transport_url.to_string()),
            ));
        }
        for url in &self.lib.addons {
            rows.push(row(
                format!("Verificar novamente · {}", host(url)),
                Page::Refresh(url.clone()),
            ));
            rows.push(row(
                format!("Remover link antigo · {}", host(url)),
                Page::Forget(url.clone()),
            ));
        }
        rows.push(row(
            format!(
                "Stremio Service local · {}",
                if self.lib.service {
                    "Ativado"
                } else {
                    "Desativado"
                }
            ),
            Page::Service,
        ));
        self.dialog("Addons","Cole o manifesto de um addon de confiança. O link fica salvo só aqui. Selecione um addon instalado para gerenciá-lo.",rows);
        self.app
            .set_installed_from(if count > 0 { first as i32 } else { -1 });
        self.app.set_installed_count(count as i32);
        self.app.set_edit_addon(true);
        self.app.invoke_focus_dialog();
    }
    pub fn verify(&mut self, url: String) {
        self.app.set_hint("Verificando complemento…".into());
        self.wait(true);
        self.token += 1;
        let id = self.token;
        thread::spawn(move || post(Event::Addon(id, transport::install(&url))));
    }
    pub fn register(&mut self, d: Descriptor) {
        self.lib
            .addons
            .retain(|url| url != d.transport_url.as_str());
        if let Some(existing) = self
            .lib
            .installed
            .iter_mut()
            .find(|item| item.transport_url == d.transport_url)
        {
            *existing = d;
        } else {
            self.lib.installed.push(d);
        }
    }
    fn wait_for(&mut self, title: &str, worker: impl FnOnce() -> Result<Page> + Send + 'static) {
        self.dialog(title, "Consultando o serviço…", vec![]);
        let id = self.token;
        thread::spawn(move || post(Event::Hub(id, worker().map(Box::new))));
    }
    pub fn hub(&mut self, page: Page) {
        use Page::*;
        match page {
            Catalogs => {
                let mut rows = vec![];
                for d in &self.descriptors() {
                    if d.manifest.behavior_hints.configuration_required {
                        continue;
                    }
                    for c in &d.manifest.catalogs {
                        let shelf = Shelf::new(d, c, false);
                        let options = c.extra.iter().any(|p| p.name != "skip");
                        rows.push(row(
                            shelf.name.clone(),
                            if options { Filters(shelf) } else { Open(shelf) },
                        ));
                    }
                }
                let hint = if rows.is_empty() {
                    "Instale um addon de catálogo para explorar outras coleções."
                } else {
                    "Escolha uma coleção. Os filtros disponíveis dependem do addon."
                };
                rows.push(("Gerenciar addons".into(), Action::Addons));
                self.dialog("Catálogos", hint, rows);
            }
            Detail(n) => {
                let list = self.descriptors();
                let Some(d) = list.iter().find(|d| d.transport_url.as_str() == n) else {
                    return;
                };
                let mut rows = vec![];
                if d.manifest.behavior_hints.configurable
                    || d.manifest.behavior_hints.configuration_required
                {
                    rows.extend(configure(d));
                }
                for c in &d.manifest.catalogs {
                    let shelf = Shelf::new(d, c, false);
                    rows.push(row(shelf.name.clone(), Filters(shelf)));
                }
                for c in &d.manifest.addon_catalogs {
                    let shelf = Shelf::new(d, c, true);
                    rows.push(row(shelf.name.clone(), Filters(shelf)));
                }
                if self
                    .lib
                    .installed
                    .iter()
                    .any(|local| local.transport_url == d.transport_url)
                {
                    rows.push(row(
                        "Atualizar manifesto",
                        Refresh(d.transport_url.to_string()),
                    ));
                    rows.push(row("Remover deste dispositivo", Delete(n)));
                } else {
                    rows.push(row("Atualizar da conta", Sync));
                }
                rows.push(("Voltar aos addons".into(), Action::Addons));
                let title = d.manifest.name.clone();
                let hint = format!(
                    "{} · v{} · {}",
                    host(d.transport_url.as_str()),
                    d.manifest.version,
                    d.manifest.description.as_deref().unwrap_or("")
                );
                self.dialog(&title, &hint, rows);
            }
            Delete(n) => {
                self.lib.installed.retain(|d| d.transport_url.as_str() != n);
                self.save();
                self.addons()
            }
            Forget(s) => {
                self.lib.addons.retain(|u| u != &s);
                self.save();
                self.addons();
            }
            Refresh(url) => {
                self.addons();
                self.verify(url);
            }
            Official => self.hub(Candidates(
                stremio_core::constants::OFFICIAL_ADDONS.to_vec(),
            )),
            Directory(r) => self.wait_for("Descobrir addons", move || {
                let ResourceResponse::Addons { addons } = transport::request(&r.base, &r.path)?
                else {
                    return Err("Diretório inválido.".into());
                };
                Ok(Candidates(addons))
            }),
            Candidates(result) => {
                let mut rows = vec![];
                for d in result {
                    if catalog::manifest(d.transport_url.as_str()).is_ok() {
                        rows.push(row(description(&d), Preview(d)));
                    }
                }
                rows.push(("Voltar aos addons".into(), Action::Addons));
                self.dialog(
                    "Descobrir addons",
                    "Selecione um complemento para ver a origem e as opções de instalação.",
                    rows,
                );
            }
            Preview(d) => {
                let mut rows = vec![];
                if d.manifest.behavior_hints.configurable
                    || d.manifest.behavior_hints.configuration_required
                {
                    rows.extend(configure(&d));
                }
                if !d.manifest.behavior_hints.configuration_required {
                    rows.push(row(
                        "Instalar neste dispositivo",
                        Refresh(d.transport_url.to_string()),
                    ));
                }
                rows.push(("Voltar aos addons".into(), Action::Addons));
                let hint = format!(
                    "{} · {}",
                    host(d.transport_url.as_str()),
                    if d.manifest.behavior_hints.configuration_required {
                        "Configure no site e cole o link gerado em Addons."
                    } else {
                        d.manifest.description.as_deref().unwrap_or("")
                    }
                );
                self.dialog(&d.manifest.name, &hint, rows);
            }
            Service => {
                self.lib.service = !self.lib.service;
                self.save();
                self.addons();
                self.app.set_hint("O serviço em 127.0.0.1:11470 precisa estar instalado e ativo para processar arquivos compactados, NZB e proxies.".into());
            }
            Account => self.wait_for("Conta Stremio", || transport::link().map(Code)),
            Code(link) => {
                let mut rows = vec![];
                if url::Url::parse(&link.link).is_ok_and(|u| {
                    u.scheme() == "https"
                        && u.host_str().is_some_and(|h| {
                            ["stremio.com", "strem.io"]
                                .iter()
                                .any(|d| h == *d || h.ends_with(&format!(".{d}")))
                        })
                }) {
                    rows.push((
                        "Autorizar no navegador".into(),
                        Action::Visit(link.link.clone()),
                    ));
                }
                rows.push(row(
                    "Já autorizei · Ler meus addons",
                    Read(link.code.clone()),
                ));
                rows.push(("Cancelar".into(), Action::Addons));
                self.dialog(&format!("Código · {}",link.code),"Autorize esta sessão pelo Stremio. O DESGRAÇAFLIX só lê seus addons. Em seguida, escolha importar uma vez ou sincronizar.",rows);
            }
            Read(code) => {
                self.app.set_hint("Aguardando autorização…".into());
                self.token += 1;
                let id = self.token;
                thread::spawn(move || {
                    post(Event::Hub(
                        id,
                        transport::import(code).map(|ds| Box::new(Imported(ds))),
                    ))
                });
            }
            Imported(account) => {
                let count = account.items.len();
                self.dialog("Importar addons",&format!("A sincronização guarda a chave {} e lê a conta ao abrir o DESGRAÇAFLIX. A importação única grava os links locais e descarta a chave.",if cfg!(win) {"protegida pelo Windows"} else {"na pasta privada do aplicativo"}),
                vec![row(format!("Importar {count} addons uma vez"),Apply(account.items.clone())),row("Sincronizar ao abrir o DESGRAÇAFLIX",Connect(account)),("Cancelar".into(),Action::Addons)]);
            }
            Sync => {
                self.sync_account();
                self.addons();
                self.app.set_hint("Atualizando da conta…".into());
            }
            Connect(account) => {
                if let Err(m) = account.save(&self.data) {
                    self.dialog("Conta Stremio", &m, vec![]);
                    return;
                }
                self.account = Some(account);
                self.addons();
                self.answer(
                    "success",
                    "Sincronização ativada. As alterações locais não são enviadas ao Stremio.",
                );
            }
            Disconnect => {
                if std::fs::remove_file(self.data.join("addons.dpapi")).is_err() {
                    self.dialog(
                        "Conta Stremio",
                        "Não foi possível remover o perfil protegido.",
                        vec![],
                    );
                    return;
                }
                self.sync_id += 1;
                self.account = None;
                self.addons();
            }
            Apply(ds) => {
                for d in ds {
                    self.register(d);
                }
                let kept = self.save();
                self.addons();
                if kept {
                    self.answer("success", "Importação concluída. A conta não foi alterada.");
                } else {
                    self.answer(
                        "error",
                        "Os addons funcionam agora, mas não consegui guardá-los no disco.",
                    );
                }
            }
            Filters(s) => {
                let mut rows = vec![];
                if s.catalog.is_extra_supported(&s.request.path.extra) {
                    rows.push(row("Abrir coleção", Open(s.clone())));
                }
                if s.catalog.extra.iter().any(|p| p.name == "skip")
                    && self.page == 6
                    && self
                        .shelf
                        .as_ref()
                        .is_some_and(|old| old.request == s.request)
                {
                    if s.offset > 0 {
                        rows.push(row("Primeira página", Open(s.clone().page(0))));
                    }
                    if !self.entries.is_empty() {
                        rows.push(row(
                            "Próxima página",
                            Open(s.clone().page(s.offset + self.entries.len())),
                        ));
                    }
                }
                for prop in s.catalog.extra.iter().filter(|p| p.name != "skip") {
                    let label = match prop.name.as_str() {
                        "genre" => "Gênero",
                        "search" => "Busca",
                        x => x,
                    };
                    let value = s
                        .request
                        .path
                        .extra
                        .iter()
                        .filter(|x| x.name == prop.name)
                        .map(|x| x.value.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let value = if value.is_empty() {
                        if prop.is_required {
                            "Obrigatório"
                        } else {
                            "Todos"
                        }
                    } else {
                        &value
                    };
                    rows.push(row(
                        format!("{label}  ·  {value}"),
                        Edit(s.clone(), prop.into_owned()),
                    ));
                }
                rows.push(row("Outros catálogos", Catalogs));
                self.dialog(&s.name, "Escolha os filtros e abra a coleção.", rows);
            }
            Edit(s, p) => {
                let mut rows = vec![];
                if !p.is_required {
                    rows.push(row("Limpar filtro", Filters(s.clone().with(&p, None))));
                }
                for v in &p.options {
                    rows.push(row(v.clone(), Filters(s.clone().with(&p, Some(v.clone())))));
                }
                rows.push(row("Voltar", Filters(s.clone())));
                self.dialog(&s.name, &format!("Filtro · {}", p.name), rows);
                if p.options.is_empty() {
                    self.app.set_edit_addon(true);
                    self.app.set_filtering(true);
                    self.app.invoke_focus_dialog();
                    self.filter = Some((s, p));
                }
            }
            Open(s) => {
                if s.request.path.resource == "addon_catalog" {
                    self.hub(Directory(s.request));
                    return;
                }
                self.wait_for(&s.name.clone(), move || {
                    let list = addons::catalog_page(&s.request, &s.provider)?;
                    Ok(Loaded(s, list))
                });
            }
            Loaded(s, list) => {
                self.dismiss();
                self.page = 6;
                self.app.set_section(6);
                self.app.set_query("".into());
                self.hero = 0;
                self.note(if list.is_empty() {
                    "Fim da coleção. Ajuste os filtros para continuar."
                } else {
                    ""
                });
                self.show(list, &s.name);
                self.shelf = Some(s);
            }

            External(u) => {
                if (catalog::https(&u) || catalog::local(&u)) && !crate::visit(&u) {
                    self.note("Não foi possível abrir o navegador.");
                }
            }
        }
    }
}
