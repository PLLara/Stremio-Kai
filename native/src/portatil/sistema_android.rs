pub use crate::android::{free_space, notify};
use std::path::{Path, PathBuf};

pub fn tray() -> bool {
    false
}
pub fn has_tray() -> bool {
    false
}
pub fn tip(_: &str) {}
pub fn progress(percent: Option<u32>, _: bool) {
    use std::sync::atomic::{AtomicI32, Ordering};
    static LAST: AtomicI32 = AtomicI32::new(-1);
    let n = percent.map_or(-1, |n| n as i32);
    if LAST.swap(n, Ordering::Relaxed) != n {
        crate::android::downloading(percent);
    }
}
pub fn awake(_: bool, _: bool) {}
pub fn show() {}
pub fn autostart() -> bool {
    false
}
pub fn set_autostart(_: bool) -> bool {
    false
}
pub fn links() -> bool {
    false
}
pub fn set_links(_: bool) -> bool {
    false
}
pub fn trash(file: &Path) -> bool {
    std::fs::remove_file(file).is_ok()
}
pub fn reveal(file: &Path) -> bool {
    file.parent().is_some_and(|p| crate::lugar::open(p).is_ok())
}
pub fn pick_file(_: &str, _: &[&str], _: Option<&str>) -> Option<PathBuf> {
    None
}
pub fn pick_folder(_: &str) -> Option<PathBuf> {
    None
}
