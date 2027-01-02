use image::{ImageFormat, imageops::FilterType};
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    // `portatil` compila no Windows o mesmo caminho das outras plataformas, para conferir sem sair dele.
    println!("cargo:rustc-check-cfg=cfg(win)");
    println!("cargo:rustc-check-cfg=cfg(mesa)");
    let system = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let windows = system == "windows";
    // `mesa` é qualquer computador: janela própria, MPV embutido, bandeja e controle.
    if system != "android" && system != "ios" {
        println!("cargo:rustc-cfg=mesa");
    }
    if windows && env::var_os("CARGO_FEATURE_PORTATIL").is_none() {
        println!("cargo:rustc-cfg=win");
    }
    if !windows {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Below 48 px the mascot fills the tile so its face stays legible.
    let large = image::load_from_memory(include_bytes!("assets/marca/icone.png")).unwrap();
    let small = image::load_from_memory(include_bytes!("assets/marca/icone-p.png")).unwrap();
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = vec![];
    for size in sizes {
        let art = if size < 48 { &small } else { &large };
        let mut png = std::io::Cursor::new(vec![]);
        art.resize_exact(size, size, FilterType::Lanczos3)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let offset = (6 + 16 * sizes.len() + pixels.len()) as u32;
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        pixels.extend(png);
    }
    ico.extend(pixels);
    fs::write(out.join("kai.ico"), ico).unwrap();
    fs::write(out.join("kai.rc"), "1 ICON \"kai.ico\"\r\n").unwrap();
    let mut rc = Command::new("rc.exe");
    if let Some(base) = env::var_os("ProgramFiles(x86)") {
        let sdk = PathBuf::from(base).join("Windows Kits/10/bin");
        if let Some(path) = fs::read_dir(sdk)
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join("x64/rc.exe"))
            .filter(|p| p.is_file())
            .max()
        {
            rc = Command::new(path);
        }
    }
    assert!(
        rc.current_dir(&out)
            .args(["/nologo", "/fokai.res", "kai.rc"])
            .status()
            .expect("Instale o Windows SDK com rc.exe")
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bins={}",
        out.join("kai.res").display()
    );
}
