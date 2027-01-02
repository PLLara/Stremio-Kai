//! Sistema sem integração própria. Serve para conferir o caminho portátil dentro do Windows.
use std::path::{Path, PathBuf};

pub fn tray() -> bool {
    false
}
pub fn has_tray() -> bool {
    false
}
pub fn tip(_: &str) {}
pub fn awake(_: bool, _: bool) {}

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
pub fn progress(_: Option<u32>, _: bool) {}
pub fn notify(_: &str, _: &str) -> bool {
    false
}
pub fn free_space(_: &Path) -> Option<u64> {
    None
}
pub fn single(argument: &str) -> bool {
    argument != "--sair"
}
pub fn untray() {}
pub fn playing(_: Option<&str>, _: bool) {}
