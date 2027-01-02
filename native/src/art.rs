use crate::{Event, catalog, post};
use image::{ImageFormat, ImageReader, imageops::FilterType};
use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

/// Índices daqui para baixo são cenas de episódio.
pub const STILL: i32 = -1000;
pub struct Work {
    pub epoch: usize,
    pub index: i32,
    pub id: String,
    pub address: String,
}
#[derive(Default)]
struct Line {
    waiting: Vec<Work>,
    closed: bool,
}
impl Line {
    /// Destaque, continuar assistindo e cenas passam à frente da grade.
    fn next(&mut self) -> Option<Work> {
        if self.waiting.is_empty() {
            return None;
        }
        let first = self.waiting.iter().position(|w| w.index < 0).unwrap_or(0);
        Some(self.waiting.remove(first))
    }
    fn trim(&mut self, from: usize, to: usize) -> Vec<usize> {
        let mut gone = vec![];
        self.waiting.retain(|w| {
            let keep = w.index < 0 || (from..to).contains(&(w.index as usize));
            if !keep {
                gone.push(w.index as usize);
            }
            keep
        });
        gone
    }
}
pub struct Pool {
    line: Arc<(Mutex<Line>, Condvar)>,
    epoch: Arc<AtomicUsize>,
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.line.0.lock().unwrap().closed = true;
        self.line.1.notify_all();
    }
}
impl Pool {
    pub fn new(folder: PathBuf) -> Self {
        let line = Arc::<(Mutex<Line>, Condvar)>::default();
        let epoch = Arc::new(AtomicUsize::new(0));
        for _ in 0..3 {
            let tasks = line.clone();
            let current = epoch.clone();
            let dir = folder.clone();
            thread::spawn(move || {
                loop {
                    let task = {
                        let mut line = tasks.0.lock().unwrap();
                        loop {
                            if line.closed {
                                return;
                            }
                            if let Some(task) = line.next() {
                                break task;
                            }
                            line = tasks.1.wait(line).unwrap();
                        }
                    };
                    if task.epoch != current.load(Ordering::Relaxed) {
                        continue;
                    }
                    if let Some(pixels) = load(&dir, &task) {
                        if task.epoch == current.load(Ordering::Relaxed) {
                            post(Event::Image(task, pixels));
                        }
                    } else if task.index == -1 {
                        post(Event::Blank(task));
                    }
                }
            });
        }
        Self { line, epoch }
    }
    pub fn clear(&self, epoch: usize) {
        self.epoch.store(epoch, Ordering::Relaxed);
        self.line.0.lock().unwrap().waiting.clear();
    }
    /// Desiste das capas da grade fora deste trecho, que já saíram da tela. Devolve quais eram.
    pub fn trim(&self, from: usize, to: usize) -> Vec<usize> {
        self.line.0.lock().unwrap().trim(from, to)
    }
    pub fn queue(&self, task: Work) {
        if !task.address.is_empty() {
            self.line.0.lock().unwrap().waiting.push(task);
            self.line.1.notify_one();
        }
    }
}
fn decode(bytes: &[u8]) -> Option<image::DynamicImage> {
    let mut r = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(96 * 1024 * 1024);
    r.limits(limits);
    r.decode().ok()
}
/// Pronta para a interface, que só guarda a referência.
pub type Pixels = SharedPixelBuffer<Rgb8Pixel>;
fn pack(img: image::DynamicImage) -> Pixels {
    let img = img.into_rgb8();
    SharedPixelBuffer::clone_from_slice(img.as_raw(), img.width(), img.height())
}
fn key(id: &str, address: &str) -> String {
    if id.len() <= 96 && id.bytes().all(|c| c.is_ascii_alphanumeric()) {
        id.to_owned()
    } else {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        address.hash(&mut h);
        format!("addon-{:016x}", h.finish())
    }
}
/// Onde a capa de um título fica guardada.
#[cfg(target_os = "android")]
pub fn card(folder: &Path, e: &catalog::Entry) -> PathBuf {
    let address = if e.poster.is_empty() {
        &e.background
    } else {
        &e.poster
    };
    folder.join(format!("card-{}.jpg", key(&e.cover(), address)))
}
fn load(folder: &Path, task: &Work) -> Option<Pixels> {
    let key = key(&task.id, &task.address);
    let hero = task.index == -1;
    let wide = task.index <= STILL;
    let path = folder.join(format!(
        "{}-{}.jpg",
        if hero {
            "scene"
        } else if wide {
            "still"
        } else {
            "card"
        },
        key
    ));
    if let Some(img) = fs::read(&path).ok().and_then(|b| decode(&b)) {
        return Some(pack(img));
    }
    let bytes = catalog::get(&task.address, 8_000_000).ok()?;
    let img = decode(&bytes)?;
    let scaled = if hero {
        img.resize(1280, 720, FilterType::Triangle)
    } else if wide {
        img.resize(480, 270, FilterType::Triangle)
    } else {
        img.resize(248, 376, FilterType::Triangle)
    };
    let _ = scaled.save_with_format(path, ImageFormat::Jpeg);
    Some(pack(scaled))
}
pub fn clean(folder: &Path) {
    let mut files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".jpg"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect::<Vec<_>>();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, file) in files.into_iter().skip(400) {
        let _ = fs::remove_file(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_serves_the_screen_first() {
        let work = |index| Work {
            epoch: 1,
            index,
            id: String::new(),
            address: "x".into(),
        };
        let mut line = Line {
            waiting: [0, 1, 50, 51, -1].map(work).into(),
            closed: false,
        };
        assert_eq!(line.trim(40, 60), [0, 1]);
        let order: Vec<i32> = std::iter::from_fn(|| line.next())
            .map(|w| w.index)
            .collect();
        assert_eq!(order, [-1, 50, 51]);
    }
}
