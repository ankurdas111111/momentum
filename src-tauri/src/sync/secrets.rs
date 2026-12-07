//! Where the refresh token lives: the OS credential store (macOS Keychain, Windows Credential
//! Manager) via the `keyring` crate. Never SQLite, never the webview.

use crate::error::{AppError, AppResult};

pub trait SecretStore: Send + Sync {
    fn get(&self) -> AppResult<Option<String>>;
    fn set(&self, value: &str) -> AppResult<()>;
    fn delete(&self) -> AppResult<()>;
}

pub struct KeyringStore {
    service: String,
    account: String,
}

impl KeyringStore {
    pub fn new(service: &str, account: &str) -> Self {
        KeyringStore { service: service.into(), account: account.into() }
    }
    fn entry(&self) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.account).map_err(|e| AppError::Platform(format!("keychain: {e}")))
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> AppResult<Option<String>> {
        match self.entry()?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Platform(format!("keychain: {e}"))),
        }
    }
    fn set(&self, value: &str) -> AppResult<()> {
        self.entry()?.set_password(value).map_err(|e| AppError::Platform(format!("keychain: {e}")))
    }
    fn delete(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Platform(format!("keychain: {e}"))),
        }
    }
}

#[cfg(test)]
pub struct MemoryStore(pub std::sync::Mutex<Option<String>>);

#[cfg(test)]
impl SecretStore for MemoryStore {
    fn get(&self) -> AppResult<Option<String>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, v: &str) -> AppResult<()> {
        *self.0.lock().unwrap() = Some(v.into());
        Ok(())
    }
    fn delete(&self) -> AppResult<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}
