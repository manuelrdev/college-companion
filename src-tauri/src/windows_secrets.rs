//! Per-user Windows DPAPI storage. Only encrypted bytes enter local app data;
//! secrets never enter the portable learner library or the webview.
use crate::error::{AppError, Result};
use std::{fs, io::Write, path::PathBuf, ptr};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};
use zeroize::{Zeroize, Zeroizing};

fn unavailable() -> AppError {
    AppError::new("credential_unavailable", "Windows could not unlock this app credential. Sign in to your Windows account and reconnect the provider or paired computer.")
}
fn path(service: &str, id: Uuid) -> Result<PathBuf> {
    if !["providers", "sync"].contains(&service) {
        return Err(unavailable());
    }
    let base = std::env::var_os("LOCALAPPDATA").ok_or_else(unavailable)?;
    Ok(PathBuf::from(base)
        .join("dev.manuelr.college-companion")
        .join("credentials")
        .join(service)
        .join(format!("{id}.dpapi")))
}
fn transform(bytes: &[u8], service: &str, id: Uuid, encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    if bytes.is_empty() || bytes.len() > 1024 * 1024 {
        return Err(unavailable());
    }
    let entropy = format!("dev.manuelr.college-companion/{service}/{id}");
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let extra = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // No LOCAL_MACHINE flag: only this Windows user's logon can decrypt.
    // DPAPI authenticates the ciphertext; purpose + UUID also bind its identity.
    let success = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                &extra,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                &extra,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if success == 0 {
        return Err(unavailable());
    }
    if output.pbData.is_null() || output.cbData == 0 {
        unsafe { LocalFree(output.pbData.cast()) };
        return Err(unavailable());
    }
    // Both DPAPI APIs allocate with LocalAlloc, even for empty output.
    let result = unsafe {
        let memory = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let owned = Zeroizing::new(memory.to_vec());
        memory.zeroize();
        LocalFree(output.pbData.cast());
        owned
    };
    Ok(result)
}
pub fn put(service: &str, id: Uuid, value: &str) -> Result<()> {
    let target = path(service, id)?;
    put_at(&target, service, id, value)
}
fn put_at(target: &std::path::Path, service: &str, id: Uuid, value: &str) -> Result<()> {
    let encrypted = transform(value.as_bytes(), service, id, true)?;
    let parent = target.parent().ok_or_else(unavailable)?;
    fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(&encrypted)?;
    staged.as_file().sync_all()?;
    staged.persist(target).map_err(|e| e.error)?;
    Ok(())
}
pub fn get(service: &str, id: Uuid) -> Result<Zeroizing<String>> {
    let target = path(service, id)?;
    let metadata = fs::symlink_metadata(&target).map_err(|_| unavailable())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 1024 * 1024 {
        return Err(unavailable());
    }
    let bytes = fs::read(target).map_err(|_| unavailable())?;
    let plaintext = transform(&bytes, service, id, false)?;
    Ok(Zeroizing::new(
        std::str::from_utf8(&plaintext)
            .map_err(|_| unavailable())?
            .to_owned(),
    ))
}
pub fn delete(service: &str, id: Uuid) -> Result<()> {
    match fs::remove_file(path(service, id)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(unavailable()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dpapi_roundtrip_handles_long_oauth_tokens_and_rejects_swapped_or_damaged_blobs() {
        let id = Uuid::new_v4();
        let secret = Zeroizing::new("synthetic-oauth-token-".repeat(2000));
        let encrypted = transform(secret.as_bytes(), "providers", id, true).unwrap();
        assert!(!encrypted.windows(20).any(|b| b == b"synthetic-oauth-token"));
        assert_eq!(
            &*transform(&encrypted, "providers", id, false).unwrap(),
            secret.as_bytes()
        );
        assert!(transform(&encrypted, "sync", id, false).is_err());
        assert!(transform(&encrypted, "providers", Uuid::new_v4(), false).is_err());
        let mut damaged = encrypted.to_vec();
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        assert!(transform(&damaged, "providers", id, false).is_err());
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("secret.dpapi");
        put_at(&file, "providers", id, &secret).unwrap();
        put_at(&file, "providers", id, "replacement").unwrap();
        assert_eq!(
            &*transform(&fs::read(file).unwrap(), "providers", id, false).unwrap(),
            b"replacement"
        );
    }
}
