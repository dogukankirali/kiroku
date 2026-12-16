//! Oturum anahtarının güvenli saklanması.
//!
//! Windows'ta **Kimlik Bilgileri Yöneticisi** (Credential Manager → Windows Kimlik Bilgileri →
//! "Kiroku Masaüstü"), Linux geliştirme ortamında çekirdek anahtarlığı (keyutils) kullanılır.
//! Şifre hiçbir zaman saklanmaz; yalnızca iptal edilebilir `kk_` anahtarı ve onu tanımlayan
//! bilgiler. Kayıt sunucu adresine göre ayrılır (yerel `wrangler dev` ile üretim karışmaz).
//! Testlerde ve `KIROKU_CREDENTIALS=memory` ile bellek içi depo kullanılır.
//!
//! `KIROKU_CREDENTIALS=file` yalnızca geliştirme içindir (Linux'ta uçtan uca betikler): kayıt
//! `<veri klasörü>/config/dev-session.json` dosyasına, yalnızca sahibinin okuyabileceği izinle
//! düz metin yazılır. Bu kapsayıcıdaki keyutils oturum anahtarlığı süreçler arasında kalıcı
//! olmadığı için açılışta geri yükleme bununla denenir. Windows sürümünde varsayılan her zaman
//! Kimlik Bilgileri Yöneticisi'dir.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const SERVICE: &str = "Kiroku Masaüstü";

/// Saklanan oturum. `Debug` anahtarı göstermez.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSession {
    pub token: String,
    /// `GET /profile/tokens` içindeki kimlik: çıkışta sunucudan iptal etmek için
    #[serde(default)]
    pub token_id: Option<i64>,
    pub username: String,
    #[serde(default)]
    pub is_admin: bool,
}

impl std::fmt::Debug for StoredSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredSession")
            .field("token", &"<gizli>")
            .field("token_id", &self.token_id)
            .field("username", &self.username)
            .field("is_admin", &self.is_admin)
            .finish()
    }
}

#[derive(Clone)]
pub enum CredentialStore {
    /// İşletim sisteminin kimlik deposu
    System,
    /// Bellek içi (testler, `KIROKU_CREDENTIALS=memory`)
    Memory(Arc<Mutex<HashMap<String, String>>>),
    /// Yalnızca geliştirme: düz metin dosya (`KIROKU_CREDENTIALS=file`)
    DevFile(PathBuf),
}

impl PartialEq for CredentialStore {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::System, Self::System) => true,
            (Self::Memory(a), Self::Memory(b)) => Arc::ptr_eq(a, b),
            (Self::DevFile(a), Self::DevFile(b)) => a == b,
            _ => false,
        }
    }
}

impl CredentialStore {
    pub fn from_env(config_dir: Option<&std::path::Path>) -> Self {
        match std::env::var("KIROKU_CREDENTIALS").as_deref() {
            Ok("memory") => Self::memory(),
            Ok("file") => match config_dir {
                Some(dir) => {
                    tracing::warn!("geliştirme kimlik deposu (düz metin dosya) kullanılıyor");
                    Self::DevFile(dir.join("dev-session.json"))
                }
                None => Self::memory(),
            },
            _ => Self::System,
        }
    }

    fn read_file(path: &PathBuf) -> HashMap<String, String> {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn write_file(path: &PathBuf, map: &HashMap<String, String>) -> Result<(), AppError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| AppError::io("kimlik klasörü", e))?;
        }
        std::fs::write(path, serde_json::to_vec(map).expect("harita")).map_err(|e| AppError::io("kimlik dosyası", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn memory() -> Self {
        Self::Memory(Arc::new(Mutex::new(HashMap::new())))
    }

    /// Hesap adı: sunucu kökü (ör. `https://app.dogukankirali.com`)
    fn account(origin: &str) -> String {
        origin.trim_end_matches('/').to_string()
    }

    pub fn load(&self, origin: &str) -> Option<StoredSession> {
        let raw = match self {
            Self::System => match keyring::Entry::new(SERVICE, &Self::account(origin)).and_then(|e| e.get_password()) {
                Ok(v) => v,
                Err(keyring::Error::NoEntry) => return None,
                Err(err) => {
                    tracing::warn!(%err, "kimlik deposu okunamadı");
                    return None;
                }
            },
            Self::Memory(m) => m.lock().ok()?.get(&Self::account(origin))?.clone(),
            Self::DevFile(p) => Self::read_file(p).get(&Self::account(origin))?.clone(),
        };
        match serde_json::from_str::<StoredSession>(&raw) {
            Ok(s) if s.token.starts_with("kk_") => Some(s),
            _ => {
                tracing::warn!("kimlik deposundaki kayıt tanınmadı, siliniyor");
                let _ = self.clear(origin);
                None
            }
        }
    }

    pub fn save(&self, origin: &str, session: &StoredSession) -> Result<(), AppError> {
        let raw = serde_json::to_string(session).expect("oturum serileştirilebilir");
        match self {
            Self::System => keyring::Entry::new(SERVICE, &Self::account(origin))
                .and_then(|e| e.set_password(&raw))
                .map_err(|e| AppError::Config(format!("Oturum Windows Kimlik Bilgileri Yöneticisi'ne kaydedilemedi: {e}"))),
            Self::Memory(m) => {
                m.lock().expect("bellek deposu").insert(Self::account(origin), raw);
                Ok(())
            }
            Self::DevFile(p) => {
                let mut map = Self::read_file(p);
                map.insert(Self::account(origin), raw);
                Self::write_file(p, &map)
            }
        }
    }

    /// Oturum dışı gizli değer (ör. manga kütüphanesi WebDAV şifresi). Hesap adı `secret:<anahtar>`;
    /// değer loglara yazılmaz.
    pub fn load_secret(&self, key: &str) -> Option<String> {
        let account = format!("secret:{key}");
        match self {
            Self::System => match keyring::Entry::new(SERVICE, &account).and_then(|e| e.get_password()) {
                Ok(v) => Some(v),
                Err(keyring::Error::NoEntry) => None,
                Err(err) => {
                    tracing::warn!(%err, "kimlik deposundan gizli değer okunamadı");
                    None
                }
            },
            Self::Memory(m) => m.lock().ok()?.get(&account).cloned(),
            Self::DevFile(p) => Self::read_file(p).get(&account).cloned(),
        }
    }

    /// Boş değer kaydı siler
    pub fn save_secret(&self, key: &str, value: &str) -> Result<(), AppError> {
        let account = format!("secret:{key}");
        match self {
            Self::System => {
                let entry =
                    keyring::Entry::new(SERVICE, &account).map_err(|e| AppError::Config(format!("Kimlik deposu açılamadı: {e}")))?;
                let res = if value.is_empty() {
                    match entry.delete_credential() {
                        Err(keyring::Error::NoEntry) => Ok(()),
                        r => r,
                    }
                } else {
                    entry.set_password(value)
                };
                res.map_err(|e| AppError::Config(format!("Şifre Windows Kimlik Bilgileri Yöneticisi'ne kaydedilemedi: {e}")))
            }
            Self::Memory(m) => {
                let mut map = m.lock().expect("bellek deposu");
                if value.is_empty() {
                    map.remove(&account);
                } else {
                    map.insert(account, value.to_string());
                }
                Ok(())
            }
            Self::DevFile(p) => {
                let mut map = Self::read_file(p);
                if value.is_empty() {
                    map.remove(&account);
                } else {
                    map.insert(account, value.to_string());
                }
                Self::write_file(p, &map)
            }
        }
    }

    pub fn clear(&self, origin: &str) -> Result<(), AppError> {
        match self {
            Self::System => match keyring::Entry::new(SERVICE, &Self::account(origin)).and_then(|e| e.delete_credential()) {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(AppError::Config(format!("Oturum kaydı silinemedi: {e}"))),
            },
            Self::Memory(m) => {
                m.lock().expect("bellek deposu").remove(&Self::account(origin));
                Ok(())
            }
            Self::DevFile(p) => {
                let mut map = Self::read_file(p);
                map.remove(&Self::account(origin));
                Self::write_file(p, &map)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> StoredSession {
        StoredSession { token: "kk_0123456789".into(), token_id: Some(7), username: "dogu".into(), is_admin: true }
    }

    #[test]
    fn memory_round_trip_is_per_origin() {
        let store = CredentialStore::memory();
        store.save("https://app.dogukankirali.com/", &session()).unwrap();
        assert_eq!(store.load("https://app.dogukankirali.com"), Some(session()));
        assert_eq!(store.load("http://127.0.0.1:8787"), None);
        store.clear("https://app.dogukankirali.com").unwrap();
        assert_eq!(store.load("https://app.dogukankirali.com"), None);
    }

    #[test]
    fn secrets_round_trip_and_clear() {
        let store = CredentialStore::memory();
        assert_eq!(store.load_secret("manga-library"), None);
        store.save_secret("manga-library", "gizli").unwrap();
        assert_eq!(store.load_secret("manga-library").as_deref(), Some("gizli"));
        // Oturum kaydını etkilemez
        assert_eq!(store.load("manga-library"), None);
        store.save_secret("manga-library", "").unwrap();
        assert_eq!(store.load_secret("manga-library"), None);
    }

    #[test]
    fn dev_file_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = CredentialStore::DevFile(dir.path().join("dev-session.json"));
        store.save("http://127.0.0.1:8787", &session()).unwrap();
        // Yeni bir depo nesnesi (yeni süreç gibi) aynı kaydı okur
        let again = CredentialStore::DevFile(dir.path().join("dev-session.json"));
        assert_eq!(again.load("http://127.0.0.1:8787"), Some(session()));
        again.clear("http://127.0.0.1:8787").unwrap();
        assert_eq!(store.load("http://127.0.0.1:8787"), None);
    }

    #[test]
    fn rejects_non_kiroku_tokens() {
        let store = CredentialStore::memory();
        store.save("x", &StoredSession { token: "eyJhbGciOi.jwt".into(), ..session() }).unwrap();
        assert_eq!(store.load("x"), None);
    }

    /// Gerçek Windows Kimlik Bilgileri Yöneticisi (CI'daki Windows işinde çalışır)
    #[cfg(windows)]
    #[test]
    fn windows_credential_manager_round_trip() {
        let origin = "https://kiroku-ci-test.invalid";
        let store = CredentialStore::System;
        store.save(origin, &session()).expect("Credential Manager'a yazılamadı");
        assert_eq!(store.load(origin), Some(session()));
        store.clear(origin).unwrap();
        assert_eq!(store.load(origin), None);
    }

    #[test]
    fn debug_hides_token() {
        assert!(!format!("{:?}", session()).contains("kk_0123456789"));
    }
}
