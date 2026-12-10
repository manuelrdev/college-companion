use crate::error::{AppError, Result};
#[cfg(any(test, debug_assertions))]
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;
use zeroize::Zeroizing;

pub trait SecretStore: Send + Sync {
    fn put(&self, id: Uuid, key: &str) -> Result<()>;
    fn get(&self, id: Uuid) -> Result<Zeroizing<String>>;
    fn delete(&self, id: Uuid) -> Result<()>;
}
pub struct NativeKeychain;
#[cfg(target_os = "macos")]
const SERVICE: &str = "dev.manuelr.college-companion.providers";
fn keychain_error() -> AppError {
    AppError::new("keychain_unavailable","The provider credential could not be accessed in the system's secure storage. Allow access if asked, or reconnect this provider.")
}
impl SecretStore for NativeKeychain {
    fn put(&self, id: Uuid, key: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            security_framework::passwords::set_generic_password(
                SERVICE,
                &id.to_string(),
                key.as_bytes(),
            )
            .map_err(|_| keychain_error())
        }
        #[cfg(target_os = "windows")]
        {
            crate::windows_secrets::put("providers", id, key)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (id, key);
            Err(keychain_error())
        }
    }
    fn get(&self, id: Uuid) -> Result<Zeroizing<String>> {
        #[cfg(target_os = "macos")]
        {
            use security_framework::passwords::{generic_password, PasswordOptions};
            let bytes = Zeroizing::new(
                generic_password(PasswordOptions::new_generic_password(
                    SERVICE,
                    &id.to_string(),
                ))
                .map_err(|_| keychain_error())?,
            );
            Ok(Zeroizing::new(
                std::str::from_utf8(&bytes)
                    .map_err(|_| keychain_error())?
                    .to_string(),
            ))
        }
        #[cfg(target_os = "windows")]
        {
            crate::windows_secrets::get("providers", id)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = id;
            Err(keychain_error())
        }
    }
    fn delete(&self, id: Uuid) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            match security_framework::passwords::delete_generic_password(SERVICE, &id.to_string()) {
                Ok(()) => Ok(()),
                Err(error) if error.code() == -25300 => Ok(()),
                Err(_) => Err(keychain_error()),
            }
        }
        #[cfg(target_os = "windows")]
        {
            crate::windows_secrets::delete("providers", id)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = id;
            Err(keychain_error())
        }
    }
}
// Only used by injected tests or an explicitly isolated debug smoke-test process.
#[cfg(any(test, debug_assertions))]
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<Uuid, Zeroizing<String>>>);
#[cfg(any(test, debug_assertions))]
impl SecretStore for MemorySecrets {
    fn put(&self, id: Uuid, key: &str) -> Result<()> {
        self.0
            .lock()
            .map_err(|_| keychain_error())?
            .insert(id, Zeroizing::new(key.into()));
        Ok(())
    }
    fn get(&self, id: Uuid) -> Result<Zeroizing<String>> {
        self.0
            .lock()
            .map_err(|_| keychain_error())?
            .get(&id)
            .cloned()
            .ok_or_else(keychain_error)
    }
    fn delete(&self, id: Uuid) -> Result<()> {
        self.0.lock().map_err(|_| keychain_error())?.remove(&id);
        Ok(())
    }
}
