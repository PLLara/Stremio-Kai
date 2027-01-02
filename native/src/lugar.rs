//! Pastas do aplicativo em cada sistema.
use std::{io, path::Path, path::PathBuf, sync::OnceLock};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
/// No Android o sistema entrega as pastas ao abrir o aplicativo.
pub static GIVEN: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

fn var(name: &str) -> Result<PathBuf> {
    Ok(std::env::var_os(name).ok_or(name)?.into())
}
/// Biblioteca, capas e preferências.
pub fn data() -> Result<PathBuf> {
    if let Some((data, _)) = GIVEN.get() {
        return Ok(data.clone());
    }
    Ok(if cfg!(windows) {
        var("LOCALAPPDATA")?.join("Kai Native")
    } else if cfg!(target_vendor = "apple") {
        var("HOME")?.join("Library/Application Support/Kai Native")
    } else {
        match var("XDG_DATA_HOME") {
            Ok(p) => p.join("kai-native"),
            _ => var("HOME")?.join(".local/share/kai-native"),
        }
    })
}
pub fn videos() -> Result<PathBuf> {
    if let Some((_, videos)) = GIVEN.get() {
        return Ok(videos.clone());
    }
    let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Ok(home
        .join(if cfg!(target_vendor = "apple") {
            "Movies"
        } else {
            "Videos"
        })
        .join("Stremio Kai"))
}
/// Mostra uma pasta no gerenciador de arquivos.
pub fn open(folder: &Path) -> io::Result<()> {
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(any(target_os = "android", target_os = "ios")) {
        return Err(io::ErrorKind::Unsupported.into());
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(folder).spawn()?;
    Ok(())
}
