//! O MPV embutido: a `libmpv` toca dentro deste processo e desenha numa textura, que o Slint mostra
//! como uma imagem qualquer. Nada aqui depende de X11 ou Wayland.
use crate::ordens;
use libloading::Library;
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use serde_json::Value;
use slint::{GraphicsAPI, RenderingState};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_int, c_uint, c_void},
    num::NonZeroU32,
    path::Path,
    ptr,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type Handle = *mut c_void;
/// Par de tipo e valor da API de desenho. O último tem tipo zero.
#[repr(C)]
struct Param(c_int, *mut c_void);
#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    ticket: u64,
    data: *mut c_void,
}
#[repr(C)]
struct Message {
    count: c_int,
    args: *const *const c_char,
}
#[repr(C)]
struct GlInit {
    address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    context: *mut c_void,
}
#[repr(C)]
struct Target {
    fbo: c_int,
    width: c_int,
    height: c_int,
    format: c_int,
}
const API_TYPE: c_int = 1;
const GL_INIT: c_int = 2;
const GL_TARGET: c_int = 3;
const X11_DISPLAY: c_int = 8;
const WAYLAND_DISPLAY: c_int = 9;
const WAIT_FOR_TIME: c_int = 12;

macro_rules! library {
    ($($name:ident: $symbol:literal = fn($($arg:ty),*) $(-> $out:ty)?;)*) => {
        struct Api { $($name: unsafe extern "C" fn($($arg),*) $(-> $out)?,)* _library: Library }
        impl Api {
            unsafe fn load(library: Library) -> Result<Self, libloading::Error> {
                // SAFETY: as assinaturas são as de mpv/client.h e mpv/render.h, versão 2.
                unsafe { Ok(Self { $($name: *library.get($symbol)?,)* _library: library }) }
            }
        }
    };
}
library! {
    create: b"mpv_create\0" = fn() -> Handle;
    initialize: b"mpv_initialize\0" = fn(Handle) -> c_int;
    destroy: b"mpv_terminate_destroy\0" = fn(Handle);
    option: b"mpv_set_option_string\0" = fn(Handle, *const c_char, *const c_char) -> c_int;
    property: b"mpv_set_property_string\0" = fn(Handle, *const c_char, *const c_char) -> c_int;
    read: b"mpv_get_property_string\0" = fn(Handle, *const c_char) -> *mut c_char;
    free: b"mpv_free\0" = fn(*mut c_void);
    command: b"mpv_command_async\0" = fn(Handle, u64, *const *const c_char) -> c_int;
    wait: b"mpv_wait_event\0" = fn(Handle, f64) -> *mut RawEvent;
    render_create: b"mpv_render_context_create\0" = fn(*mut Handle, Handle, *mut Param) -> c_int;
    render_callback: b"mpv_render_context_set_update_callback\0" = fn(Handle, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
    render_update: b"mpv_render_context_update\0" = fn(Handle) -> u64;
    render: b"mpv_render_context_render\0" = fn(Handle, *mut Param) -> c_int;
    render_swap: b"mpv_render_context_report_swap\0" = fn(Handle);
    render_free: b"mpv_render_context_free\0" = fn(Handle);
}
/// A que acompanha o aplicativo vem antes da que o sistema tiver.
fn api(root: &Path) -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        let own = |name: &str| root.join("../lib").join(name).into_os_string();
        let names = if cfg!(windows) {
            // Só para conferir este caminho sem sair do Windows.
            vec![std::env::var_os("KAI_LIBMPV").unwrap_or_else(|| "libmpv-2.dll".into())]
        } else {
            vec![
                own("libmpv.so.2"),
                "libmpv.so.2".into(),
                "libmpv.so.1".into(),
                "libmpv.so".into(),
            ]
        };
        names
            .into_iter()
            .find_map(|n| unsafe { Api::load(Library::new(n).ok()?).ok() })
    })
    .as_ref()
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Um MPV vivo. Ele só termina quando ninguém mais o usa, nem para desenhar.
pub struct Core {
    api: &'static Api,
    handle: Handle,
}
// SAFETY: a API de cliente do MPV pode ser chamada de qualquer fio.
unsafe impl Send for Core {}
unsafe impl Sync for Core {}
impl Drop for Core {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.handle) }
    }
}
/// Como o vídeo acabou: se começou a passar e se demorou demais.
pub struct End {
    pub started: bool,
    pub late: bool,
}
impl Core {
    /// As opções que esta versão não conhece ficam de fora, para uma `libmpv` mais antiga também servir.
    pub fn new(root: &Path, options: &[(&str, String)]) -> Result<Arc<Self>, String> {
        let api = api(root).ok_or("Falta a libmpv. Instale o pacote mpv e tente de novo.")?;
        let failed = || "Não foi possível iniciar o player.".to_owned();
        unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                return Err(failed());
            }
            let core = Self { api, handle };
            for (name, value) in options {
                (api.option)(handle, c(name).as_ptr(), c(value).as_ptr());
            }
            if (api.initialize)(handle) < 0 {
                return Err(failed());
            }
            Ok(Arc::new(core))
        }
    }
    fn read(&self, name: &str) -> Option<String> {
        unsafe {
            let text = (self.api.read)(self.handle, c(name).as_ptr());
            if text.is_null() {
                return None;
            }
            let out = CStr::from_ptr(text).to_string_lossy().into_owned();
            (self.api.free)(text.cast());
            Some(out)
        }
    }
    /// A mesma lista que o MPV do Windows recebe por mensagem. Aqui `set_property` tem uma função própria.
    pub fn order(&self, command: &Value, ticket: u64) {
        let words: Vec<CString> = command
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_str().map_or_else(|| c(&v.to_string()), c))
            .collect();
        let result = match &words[..] {
            [first, name, value] if first.as_bytes() == b"set_property" => unsafe {
                (self.api.property)(self.handle, name.as_ptr(), value.as_ptr())
            },
            [] => return,
            _ => {
                let mut list: Vec<_> = words.iter().map(|w| w.as_ptr()).collect();
                list.push(ptr::null());
                unsafe { (self.api.command)(self.handle, ticket, list.as_ptr()) }
            }
        };
        if result < 0 {
            ordens::refused(ticket);
        }
    }
    /// Repassa os avisos até o MPV terminar. Roda num fio só dele.
    pub fn listen(&self, stopping: &AtomicBool) -> End {
        let (start, mut started) = (Instant::now(), false);
        loop {
            // SAFETY: o aviso vale até a próxima espera, e só este fio espera.
            let event = unsafe { &*(self.api.wait)(self.handle, 0.5) };
            match event.id {
                1 => {
                    return End {
                        started,
                        late: false,
                    };
                }
                5 if event.error < 0 => ordens::refused(event.ticket),
                16 if !event.data.is_null() => {
                    let words: Vec<_> = unsafe {
                        let m = &*(event.data as *const Message);
                        (0..m.count as usize)
                            .map(|i| CStr::from_ptr(*m.args.add(i)).to_string_lossy())
                            .collect()
                    };
                    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
                    started |= ordens::message(&words);
                }
                _ => (),
            }
            if !started
                && !stopping.load(Ordering::Relaxed)
                && start.elapsed() > Duration::from_secs(90)
            {
                return End {
                    started,
                    late: true,
                };
            }
        }
    }
}

// ---- Desenho. Tudo daqui para baixo é do fio da interface. ----

/// Qual janela mostra o vídeo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Main,
    Mini,
}
macro_rules! opengl {
    ($($name:ident: $symbol:literal = fn($($arg:ty),*);)*) => {
        struct Gl { $($name: unsafe extern "system" fn($($arg),*),)* }
        impl Gl {
            fn load(find: &dyn Fn(&CStr) -> *const c_void) -> Option<Self> {
                // SAFETY: as assinaturas são as do OpenGL 3 e do OpenGL ES 2.
                unsafe { Some(Self { $($name: {
                    let p = find($symbol);
                    if p.is_null() { return None; }
                    std::mem::transmute::<*const c_void, unsafe extern "system" fn($($arg),*)>(p)
                },)* }) }
            }
        }
    };
}
opengl! {
    get: c"glGetIntegerv" = fn(c_uint, *mut c_int);
    disable: c"glDisable" = fn(c_uint);
    viewport: c"glViewport" = fn(c_int, c_int, c_int, c_int);
    unit: c"glActiveTexture" = fn(c_uint);
    textures: c"glGenTextures" = fn(c_int, *mut c_uint);
    drop_textures: c"glDeleteTextures" = fn(c_int, *const c_uint);
    bind_texture: c"glBindTexture" = fn(c_uint, c_uint);
    image: c"glTexImage2D" = fn(c_uint, c_int, c_int, c_int, c_int, c_int, c_uint, c_uint, *const c_void);
    parameter: c"glTexParameteri" = fn(c_uint, c_uint, c_int);
    frames: c"glGenFramebuffers" = fn(c_int, *mut c_uint);
    drop_frames: c"glDeleteFramebuffers" = fn(c_int, *const c_uint);
    bind_frame: c"glBindFramebuffer" = fn(c_uint, c_uint);
    attach: c"glFramebufferTexture2D" = fn(c_uint, c_uint, c_uint, c_uint, c_int);
    program: c"glUseProgram" = fn(c_uint);
    buffer: c"glBindBuffer" = fn(c_uint, c_uint);
}
const TEXTURE: c_uint = 0x0de1;
const FRAME: c_uint = 0x8d40;
const RGBA: c_uint = 0x1908;
/// O que o Slint deixou ligado e precisa encontrar igual depois.
struct Before {
    frame: c_int,
    program: c_int,
    buffer: c_int,
    unit: c_int,
    texture: c_int,
    view: [c_int; 4],
}
impl Before {
    fn keep(gl: &Gl) -> Self {
        let one = |name| {
            let mut n = 0;
            unsafe { (gl.get)(name, &mut n) };
            n
        };
        let mut view = [0; 4];
        unsafe { (gl.get)(0x0ba2, view.as_mut_ptr()) };
        Self {
            frame: one(0x8ca6),
            program: one(0x8b8d),
            buffer: one(0x8894),
            unit: one(0x84e0),
            texture: one(0x8069),
            view,
        }
    }
    fn restore(&self, gl: &Gl) {
        let [x, y, w, h] = self.view;
        unsafe {
            (gl.bind_frame)(FRAME, self.frame as _);
            (gl.program)(self.program as _);
            (gl.buffer)(0x8892, self.buffer as _);
            (gl.unit)(self.unit as _);
            (gl.bind_texture)(TEXTURE, self.texture as _);
            (gl.viewport)(x, y, w, h);
        }
    }
}
/// O MPV ligado ao OpenGL de uma janela.
struct Painter {
    core: Arc<Core>,
    handle: Handle,
    place: Place,
    gl: Gl,
    texture: c_uint,
    frame: c_uint,
    size: (u32, u32),
}
/// O filme atual e onde ele deve aparecer.
struct Film {
    core: Arc<Core>,
    place: Place,
    /// O que fazer quando houver onde desenhar. Antes disso o MPV abriria sem imagem.
    first: Option<Box<dyn FnOnce()>>,
    /// A faixa de vídeo, desligada enquanto o filme troca de janela.
    track: Option<String>,
}
thread_local! {
    static FILM: RefCell<Option<Film>> = const { RefCell::new(None) };
    static PAINTER: RefCell<Option<Painter>> = const { RefCell::new(None) };
}
/// Há imagem nova. Vale um pedido de desenho por vez.
static FRESH: AtomicBool = AtomicBool::new(false);

pub fn play(core: Arc<Core>, first: impl FnOnce() + 'static) {
    FILM.with(|f| {
        f.replace(Some(Film {
            core,
            place: Place::Main,
            first: Some(Box::new(first)),
            track: None,
        }))
    });
    redraw();
}
/// Leva o filme para a outra janela, sem recomeçar.
pub fn carry(place: Place) {
    FILM.with(|f| {
        if let Some(f) = f.borrow_mut().as_mut()
            && f.place != place
        {
            f.place = place;
            if let Some(track) = f.core.read("vid").filter(|v| v != "no") {
                f.track = Some(track);
                // Perder a saída com a faixa ligada é um erro para o MPV, que encerra um filme sem som.
                f.core
                    .order(&serde_json::json!(["set_property", "vid", "no"]), 0);
            }
        }
    });
    redraw();
}
pub fn stop() {
    FILM.with(|f| f.replace(None));
    redraw();
}
/// As duas janelas: uma solta o desenho e a outra assume.
fn redraw() {
    crate::frame::redraw();
    crate::mini::redraw();
}
unsafe extern "C" fn updated(_: *mut c_void) {
    if !FRESH.swap(true, Ordering::AcqRel) {
        let _ = slint::invoke_from_event_loop(|| {
            match PAINTER.with(|p| p.borrow().as_ref().map(|p| p.place)) {
                Some(Place::Main) => crate::frame::redraw(),
                Some(Place::Mini) => crate::mini::redraw(),
                None => (),
            }
        });
    }
}
unsafe extern "C" fn address(find: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `find` é a referência passada em `Painter::new`, viva durante a criação.
    unsafe {
        let find = &*(find as *const &dyn Fn(&CStr) -> *const c_void);
        find(CStr::from_ptr(name)).cast_mut()
    }
}
impl Painter {
    fn new(
        core: Arc<Core>,
        place: Place,
        display: Option<RawDisplayHandle>,
        find: &dyn Fn(&CStr) -> *const c_void,
    ) -> Option<Self> {
        let gl = Gl::load(find)?;
        let before = Before::keep(&gl);
        let mut init = GlInit {
            address,
            context: &find as *const _ as *mut c_void,
        };
        let mut params = vec![
            Param(API_TYPE, c"opengl".as_ptr().cast_mut().cast()),
            Param(GL_INIT, (&mut init as *mut GlInit).cast()),
        ];
        // Com ela o decodificador da placa entrega a imagem sem passar pela memória.
        match display {
            Some(RawDisplayHandle::Xlib(d)) => {
                if let Some(d) = d.display {
                    params.push(Param(X11_DISPLAY, d.as_ptr()));
                }
            }
            Some(RawDisplayHandle::Wayland(d)) => {
                params.push(Param(WAYLAND_DISPLAY, d.display.as_ptr()));
            }
            _ => (),
        }
        params.push(Param(0, ptr::null_mut()));
        let mut handle = ptr::null_mut();
        unsafe {
            let result = (core.api.render_create)(&mut handle, core.handle, params.as_mut_ptr());
            before.restore(&gl);
            if result < 0 {
                return None;
            }
            (core.api.render_callback)(handle, Some(updated), ptr::null_mut());
        }
        Some(Self {
            core,
            handle,
            place,
            gl,
            texture: 0,
            frame: 0,
            size: (0, 0),
        })
    }
    /// Devolve a imagem quando ela é outra. A mesma textura só precisa ser redesenhada.
    fn paint(&mut self, size: (u32, u32)) -> Option<slint::Image> {
        let (w, h) = (size.0.clamp(1, 8192), size.1.clamp(1, 8192));
        FRESH.store(false, Ordering::Release);
        let fresh = unsafe { (self.core.api.render_update)(self.handle) } & 1 != 0;
        let resized = self.size != (w, h);
        if !fresh && !resized {
            return None;
        }
        let gl = &self.gl;
        let before = Before::keep(gl);
        unsafe {
            if resized {
                self.size = (w, h);
                let old = self.texture;
                (gl.textures)(1, &mut self.texture);
                (gl.bind_texture)(TEXTURE, self.texture);
                (gl.image)(
                    TEXTURE,
                    0,
                    RGBA as _,
                    w as _,
                    h as _,
                    0,
                    RGBA,
                    0x1401,
                    ptr::null(),
                );
                for (name, value) in [
                    (0x2801, 0x2601),
                    (0x2800, 0x2601),
                    (0x2802, 0x812f),
                    (0x2803, 0x812f),
                ] {
                    (gl.parameter)(TEXTURE, name, value);
                }
                if self.frame == 0 {
                    (gl.frames)(1, &mut self.frame);
                }
                (gl.bind_frame)(FRAME, self.frame);
                (gl.attach)(FRAME, 0x8ce0, TEXTURE, self.texture, 0);
                if old != 0 {
                    (gl.drop_textures)(1, &old);
                }
            }
            // O MPV conta com o estado de um OpenGL recém-criado.
            for name in [0x0be2, 0x0b44, 0x0b71, 0x0c11, 0x0b90] {
                (gl.disable)(name);
            }
            let mut target = Target {
                fbo: self.frame as _,
                width: w as _,
                height: h as _,
                format: 0,
            };
            let mut wait: c_int = 0;
            let mut params = [
                Param(GL_TARGET, (&mut target as *mut Target).cast()),
                Param(WAIT_FOR_TIME, (&mut wait as *mut c_int).cast()),
                Param(0, ptr::null_mut()),
            ];
            (self.core.api.render)(self.handle, params.as_mut_ptr());
            before.restore(gl);
            resized.then(|| {
                // SAFETY: a textura vive até a próxima imagem tomar o lugar desta.
                slint::BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(
                    NonZeroU32::new(self.texture).unwrap(),
                    (w, h).into(),
                )
                .build()
            })
        }
    }
    /// Precisa do OpenGL da mesma janela ativo.
    fn release(self) {
        let before = Before::keep(&self.gl);
        unsafe {
            (self.core.api.render_callback)(self.handle, None, ptr::null_mut());
            (self.core.api.render_free)(self.handle);
            (self.gl.drop_textures)(1, &self.texture);
            (self.gl.drop_frames)(1, &self.frame);
        }
        before.restore(&self.gl);
        // Se este for o último dono, o MPV demora um pouco para encerrar.
        let core = self.core;
        std::thread::spawn(move || drop(core));
    }
}

/// Chame uma vez por janela. `size` diz o tamanho do vídeo em pixels e `show` recebe a imagem.
pub fn install(
    window: &slint::Window,
    place: Place,
    display: impl Fn() -> Option<RawDisplayHandle> + 'static,
    size: impl Fn() -> Option<(u32, u32)> + 'static,
    show: impl Fn(slint::Image) + 'static,
) {
    let _ = window.set_rendering_notifier(move |state, api| {
        let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
            return;
        };
        let mine = |p: &Painter| p.place == place;
        let take = || PAINTER.with(|p| p.borrow_mut().take_if(|p| mine(p)));
        match state {
            RenderingState::BeforeRendering => {
                let film = FILM.with(|f| {
                    let f = f.borrow();
                    f.as_ref().map(|f| (f.core.clone(), f.place))
                });
                let wanted = film.as_ref().filter(|f| f.1 == place);
                let stale = PAINTER.with(|p| {
                    p.borrow().as_ref().is_some_and(|p| {
                        mine(p) && wanted.is_none_or(|f| !Arc::ptr_eq(&f.0, &p.core))
                    })
                });
                if stale && let Some(old) = take() {
                    show(slint::Image::default());
                    old.release();
                    // A outra janela pode estar esperando a vez dela.
                    let _ = slint::invoke_from_event_loop(redraw);
                }
                let Some((core, _)) = wanted else { return };
                let Some(size) = size() else { return };
                if PAINTER.with(|p| p.borrow().is_none()) {
                    let Some(new) = Painter::new(core.clone(), place, display(), get_proc_address)
                    else {
                        return;
                    };
                    PAINTER.with(|p| p.replace(Some(new)));
                    FILM.with(|f| {
                        if let Some(f) = f.borrow_mut().as_mut() {
                            if let Some(track) = f.track.take() {
                                let order = serde_json::json!(["set_property", "vid", track]);
                                f.core.order(&order, 0);
                            }
                            if let Some(first) = f.first.take() {
                                first();
                            }
                        }
                    });
                }
                let image = PAINTER.with(|p| {
                    p.borrow_mut()
                        .as_mut()
                        .filter(|p| mine(p))
                        .and_then(|p| p.paint(size))
                });
                if let Some(image) = image {
                    show(image);
                }
            }
            RenderingState::AfterRendering => PAINTER.with(|p| {
                if let Some(p) = p.borrow().as_ref().filter(|p| mine(p)) {
                    unsafe { (p.core.api.render_swap)(p.handle) };
                }
            }),
            RenderingState::RenderingTeardown => {
                if let Some(old) = take() {
                    old.release();
                }
            }
            _ => (),
        }
    });
}
/// De que sistema gráfico é esta janela.
pub fn display(window: &slint::Window) -> Option<RawDisplayHandle> {
    let handle = window.window_handle();
    handle.display_handle().ok().map(|d| d.as_raw())
}
