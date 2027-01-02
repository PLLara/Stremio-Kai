//! Medidor opcional. Só existe quando KAI_PERF aponta para um arquivo.
use std::{cell::RefCell, path::PathBuf, time::Instant};

#[derive(Default, serde::Serialize)]
struct Trace {
    /// Início e fim de cada desenho em microssegundos, a posição da rolagem e o processador gasto nele.
    frames: Vec<(u64, u64, f32, u64)>,
    /// Início, duração e nome do que rodou no fio da interface.
    work: Vec<(u64, u64, String)>,
    marks: Vec<(u64, String)>,
}
struct Perf {
    start: Instant,
    file: PathBuf,
    drawing: (u64, u64),
    /// Ciclos por microssegundo.
    rate: u64,
    trace: Trace,
}
thread_local! {static PERF:RefCell<Option<Perf>>=const{RefCell::new(None)};}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
}
fn cycles() -> u64 {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut n = 0;
    #[cfg(windows)]
    unsafe {
        QueryThreadCycleTime(
            windows_sys::Win32::System::Threading::GetCurrentThread(),
            &mut n,
        );
    }
    n
}
fn with(f: impl FnOnce(&mut Perf, u64)) {
    PERF.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut() {
            let t = p.start.elapsed().as_micros() as u64;
            f(p, t);
        }
    });
}
pub fn start() {
    if let Some(file) = std::env::var_os("KAI_PERF") {
        let (t, c) = (Instant::now(), cycles());
        while t.elapsed().as_millis() < 5 {}
        let start = Instant::now();
        #[cfg(all(feature = "diagnostics", windows))]
        if std::env::var_os("KAI_PERF_PILHAS").is_some() {
            sampler::start(std::path::Path::new(&file).with_extension("pilhas"), start);
        }
        PERF.set(Some(Perf {
            rate: ((cycles() - c) / 5000).max(1),
            start,
            file: file.into(),
            drawing: (0, 0),
            trace: Trace::default(),
        }));
    }
}
pub fn on() -> bool {
    PERF.with(|p| p.borrow().is_some())
}
pub fn mark(name: &str) {
    with(|p, t| p.trace.marks.push((t, name.to_owned())));
}
/// Mede um trabalho no fio da interface.
pub fn work<T>(name: &str, f: impl FnOnce() -> T) -> T {
    if !on() {
        return f();
    }
    let mut from = 0;
    with(|_, t| from = t);
    let out = f();
    with(|p, t| p.trace.work.push((from, t - from, name.to_owned())));
    out
}
pub fn draw_begin() {
    with(|p, t| p.drawing = (t, cycles()));
}
pub fn draw_end(scroll: f32) {
    with(|p, t| {
        let cpu = (cycles() - p.drawing.1) / p.rate;
        p.trace.frames.push((p.drawing.0, t, scroll, cpu))
    });
}
pub fn save() {
    with(|p, _| {
        let _ = std::fs::write(&p.file, serde_json::to_vec(&p.trace).unwrap_or_default());
    });
}

/// Amostra a pilha do fio da interface a cada milissegundo. Só na compilação de diagnóstico.
#[cfg(all(feature = "diagnostics", windows))]
mod sampler {
    use std::{
        io::Write,
        path::PathBuf,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::{
        Diagnostics::Debug::{
            CONTEXT, CONTEXT_FULL_AMD64, GetThreadContext, RtlLookupFunctionEntry, RtlVirtualUnwind,
        },
        LibraryLoader::GetModuleHandleW,
        Threading::{
            GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_ALL_ACCESS,
        },
    };
    #[repr(align(16))]
    struct Aligned(CONTEXT);
    pub fn start(file: PathBuf, zero: Instant) {
        let id = unsafe { GetCurrentThreadId() };
        std::thread::spawn(move || unsafe {
            // Ao abrir, o carregador do Windows pode segurar a trava que o desenrolar da pilha usa.
            std::thread::sleep(Duration::from_millis(2500));
            let thread = OpenThread(THREAD_ALL_ACCESS, 0, id);
            let base = GetModuleHandleW(std::ptr::null()) as u64;
            let mut out = std::io::BufWriter::new(std::fs::File::create(file).unwrap());
            let _ = writeln!(out, "{base}");
            let mut stack: Vec<u64> = Vec::with_capacity(256);
            loop {
                std::thread::sleep(Duration::from_micros(500));
                stack.clear();
                let mut ctx = Aligned(std::mem::zeroed());
                ctx.0.ContextFlags = CONTEXT_FULL_AMD64;
                if SuspendThread(thread) == u32::MAX {
                    return;
                }
                if GetThreadContext(thread, &mut ctx.0) != 0 {
                    while ctx.0.Rip != 0 && stack.len() < 200 {
                        stack.push(ctx.0.Rip);
                        let (mut image, mut data, mut frame) = (0, std::ptr::null_mut(), 0);
                        let f = RtlLookupFunctionEntry(ctx.0.Rip, &mut image, std::ptr::null_mut());
                        if f.is_null() {
                            ctx.0.Rip = *(ctx.0.Rsp as *const u64);
                            ctx.0.Rsp += 8;
                            if stack.len() > 1 {
                                break;
                            }
                        } else {
                            RtlVirtualUnwind(
                                0,
                                image,
                                ctx.0.Rip,
                                f,
                                &mut ctx.0,
                                &mut data,
                                &mut frame,
                                std::ptr::null_mut(),
                            );
                        }
                    }
                }
                let t = zero.elapsed().as_micros();
                ResumeThread(thread);
                let _ = write!(out, "@{t} ");
                for a in &stack {
                    let _ = write!(out, "{a} ");
                }
                let _ = writeln!(out);
                let _ = out.flush();
            }
        });
    }
}
