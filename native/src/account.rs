//! The optional account mirror is separate from local addon installations.
//! Only the user-confirmed sync option persists an API key.
use crate::{catalog::Result, transport};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use stremio_core::types::{addon::Descriptor, profile::AuthKey};

#[derive(Serialize, Deserialize)]
pub struct Account {
    pub key: AuthKey,
    pub items: Vec<Descriptor>,
}

/// Fora do Windows a proteção é a pasta privada do aplicativo e a permissão do arquivo.
#[cfg(not(win))]
fn dpapi(bytes: &[u8], _: bool) -> Result<Vec<u8>> {
    Ok(bytes.to_vec())
}
fn private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut open = fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open.open(path)?.write_all(bytes)
}
#[cfg(win)]
fn dpapi(bytes: &[u8], protect: bool) -> Result<Vec<u8>> {
    use std::ptr;
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    if bytes.is_empty() || bytes.len() > 32_000_000 {
        return Err("Perfil inválido.".into());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI borrows the input for this call and allocates a LocalFree-owned buffer.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err("Não foi possível acessar o perfil protegido do Windows.".into());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
impl Account {
    pub fn read(dir: &Path) -> Option<Self> {
        let data = fs::read(dir.join("addons.dpapi")).ok()?;
        serde_json::from_slice(&dpapi(&data, false).ok()?).ok()
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let bytes = serde_json::to_vec(self).map_err(|_| "Conta inválida.")?;
        let tmp = dir.join(format!("addons-{}.new", std::process::id()));
        private(&tmp, &dpapi(&bytes, true)?)
            .and_then(|_| fs::rename(tmp, dir.join("addons.dpapi")))
            .map_err(|_| "Não foi possível salvar a conexão.".into())
    }
    pub fn fetch(key: AuthKey) -> Result<Self> {
        let items = transport::collection(key.clone())?;
        Ok(Self { key, items })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(win)]
    #[test]
    fn protected_account_roundtrip() {
        let text = b"example account test";
        let blob = dpapi(text, true).unwrap();
        assert!(!blob.windows(text.len()).any(|s| s == text));
        assert_eq!(dpapi(&blob, false).unwrap(), text);
    }

    #[test]
    fn official_addons_in_protected_profile() {
        let items = stremio_core::constants::OFFICIAL_ADDONS.to_vec();
        assert!(!items.is_empty());
        let dir = std::env::temp_dir().join(format!(
            "kai-profile-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        std::fs::create_dir(&dir).unwrap();
        let account = Account {
            key: AuthKey("example".into()),
            items,
        };
        account.save(&dir).unwrap();
        account.save(&dir).unwrap();
        let loaded = Account::read(&dir).unwrap();
        assert_eq!(loaded.items.len(), account.items.len());
        assert_eq!(loaded.key, account.key);
        std::fs::remove_file(dir.join("addons.dpapi")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
