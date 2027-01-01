//! Kiroku Worker API istemcisi (`/api/*`). Sözleşme: docs/desktop/API_COMPATIBILITY.md.
//!
//! - Taban adres `AppConfig::api_base()` (üretim `https://app.dogukankirali.com/api`).
//! - Kimlik: `Authorization: Bearer kk_…` (eklenti/masaüstü anahtarı, uzun ömürlü).
//! - Hata gövdesi tutarsız: önce `message`, sonra `error` alanı okunur; ikisi de yoksa durum kodu.
//! - Oturumlu istekte 401 → `AppError::Unauthorized` (çağıran oturumu düşürür). Oturumsuz istekte
//!   (giriş) 401 sunucunun metniyle `AppError::Api` olur ("Geçersiz kullanıcı adı veya şifre").
//! - Loglara yalnızca yöntem, yol, durum ve süre yazılır; başlıklar, gövdeler ve sorgu değerleri asla.

pub mod anime;
pub mod auth;
pub mod books;
pub mod library;
pub mod lists;
pub mod manga;
pub mod notifications;
pub mod profile;
pub mod screen;
pub mod showcase;
pub mod sync;

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use reqwest::{Method, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::config::AppConfig;
use crate::error::AppError;

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone)]
pub struct ApiClient {
    base: String,
    origin: String,
    http: reqwest::Client,
    token: Arc<RwLock<Option<String>>>,
}

impl PartialEq for ApiClient {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base && Arc::ptr_eq(&self.token, &other.token)
    }
}

impl std::fmt::Debug for ApiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiClient").field("base", &self.base).field("token", &self.has_token().then_some("<gizli>")).finish()
    }
}

impl ApiClient {
    pub fn new(config: &AppConfig) -> Result<Self, AppError> {
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| AppError::Config(format!("HTTP istemcisi kurulamadı: {e}")))?;
        Ok(Self { base: config.api_base(), origin: config.api_origin.clone(), http, token: Arc::new(RwLock::new(None)) })
    }

    /// Sunucu kökü (göreli kapak adresleri için)
    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn set_token(&self, token: Option<String>) {
        *self.token.write().expect("token kilidi") = token;
    }

    pub fn has_token(&self) -> bool {
        self.token.read().map(|t| t.is_some()).unwrap_or(false)
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T, AppError> {
        self.send(Method::GET, path, query, None::<&()>).await
    }

    pub async fn post<B: Serialize + ?Sized, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T, AppError> {
        self.send(Method::POST, path, &[], Some(body)).await
    }

    pub async fn put<B: Serialize + ?Sized, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T, AppError> {
        self.send(Method::PUT, path, &[], Some(body)).await
    }

    pub async fn delete<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T, AppError> {
        self.send(Method::DELETE, path, query, None::<&()>).await
    }

    /// Ham gövde ve içerik türü (görsel vekili gibi JSON olmayan yanıtlar)
    pub async fn get_bytes(&self, path: &str, query: &[(&str, String)]) -> Result<(Vec<u8>, String), AppError> {
        let url = format!("{}{}", self.base, path);
        let token = self.token.read().ok().and_then(|t| t.clone());
        let authed = token.is_some();
        let mut req = self.http.get(&url).query(query);
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        let res = req.send().await.map_err(|e| {
            let e = e.without_url();
            tracing::warn!(path, err = %e, "istek gönderilemedi");
            AppError::Network(e.to_string())
        })?;
        let status = res.status();
        tracing::debug!(method = "GET", path, status = status.as_u16(), "api (ham)");
        let kind = res.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let bytes = res.bytes().await.map_err(|e| AppError::Network(e.without_url().to_string()))?;
        if status.is_success() {
            return Ok((bytes.to_vec(), kind));
        }
        Err(error_for(status, &bytes, authed))
    }

    async fn send<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&B>,
    ) -> Result<T, AppError> {
        let url = format!("{}{}", self.base, path);
        let token = self.token.read().ok().and_then(|t| t.clone());
        let authed = token.is_some();
        let mut req = self.http.request(method.clone(), &url).query(query);
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(b);
        }
        let started = Instant::now();
        let res = req.send().await.map_err(|e| {
            // Adres sorgu değerleri (arama metni vb.) içerebilir: hatadan çıkarılır
            let e = e.without_url();
            tracing::warn!(%method, path, err = %e, "istek gönderilemedi");
            AppError::Network(e.to_string())
        })?;
        let status = res.status();
        let ms = started.elapsed().as_millis() as u64;
        tracing::debug!(%method, path, status = status.as_u16(), ms, "api");
        let bytes = res.bytes().await.map_err(|e| AppError::Network(e.without_url().to_string()))?;
        if status.is_success() {
            return serde_json::from_slice(&bytes).map_err(|e| {
                tracing::warn!(%method, path, err = %e, "yanıt çözümlenemedi");
                AppError::Decode(e.to_string())
            });
        }
        Err(error_for(status, &bytes, authed))
    }
}

/// Başarısız yanıtı uygulama hatasına çevirir
pub fn error_for(status: StatusCode, body: &[u8], authed: bool) -> AppError {
    let message = server_message(body);
    match status {
        StatusCode::UNAUTHORIZED if authed => AppError::Unauthorized,
        StatusCode::FORBIDDEN => AppError::Forbidden(message.unwrap_or_else(|| "Bu işlem için yetkin yok".into())),
        s if s.is_server_error() => {
            tracing::warn!(status = s.as_u16(), "sunucu hatası");
            AppError::Api(message.unwrap_or_else(|| "Sunucu hatası oluştu".into()))
        }
        s => AppError::Api(message.unwrap_or_else(|| format!("İstek başarısız oldu (HTTP {})", s.as_u16()))),
    }
}

/// Gövdedeki `message`, yoksa `error` alanı (worker'da ikisi de kullanılıyor)
pub fn server_message(body: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    ["message", "error"].iter().find_map(|k| v.get(k).and_then(|m| m.as_str()).map(str::to_string)).filter(|m| !m.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_message_then_error_field() {
        assert_eq!(server_message(r#"{"message":"Bulunamadı"}"#.as_bytes()).as_deref(), Some("Bulunamadı"));
        assert_eq!(server_message(r#"{"error":"Yetkilendirme başlığı eksik"}"#.as_bytes()).as_deref(), Some("Yetkilendirme başlığı eksik"));
        assert_eq!(server_message(r#"{"success":false,"error":"x"}"#.as_bytes()).as_deref(), Some("x"));
        assert_eq!(server_message(b"<html>"), None);
    }

    #[test]
    fn maps_statuses() {
        let unauthorized = r#"{"message":"Geçersiz kullanıcı adı veya şifre"}"#.as_bytes();
        // Giriş denemesi: sunucunun metni gösterilir
        assert!(matches!(error_for(StatusCode::UNAUTHORIZED, unauthorized, false), AppError::Api(m) if m.contains("Geçersiz")));
        // Oturumlu istek: oturum düşer
        assert!(matches!(error_for(StatusCode::UNAUTHORIZED, unauthorized, true), AppError::Unauthorized));
        assert!(matches!(
            error_for(StatusCode::FORBIDDEN, r#"{"error":"Bu işlem için admin yetkisi gerekiyor"}"#.as_bytes(), true),
            AppError::Forbidden(_)
        ));
        assert!(
            matches!(error_for(StatusCode::CONFLICT, r#"{"message":"Bu kullanıcı adı zaten kullanılıyor"}"#.as_bytes(), false), AppError::Api(m) if m.contains("kullanıcı adı"))
        );
        assert!(matches!(error_for(StatusCode::BAD_GATEWAY, b"", true), AppError::Api(m) if m == "Sunucu hatası oluştu"));
    }

    #[test]
    fn debug_hides_token() {
        let c = ApiClient::new(&AppConfig::default()).unwrap();
        c.set_token(Some("kk_supersecret".into()));
        assert!(!format!("{c:?}").contains("supersecret"));
    }
}
