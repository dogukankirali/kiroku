//! Çalışma zamanı yapılandırması. Gizli bilgi yok: API kökü herkese açık bir adres, kimlik
//! bilgileri ise Faz 3'te Windows Kimlik Bilgileri Yöneticisi'nde tutulacak (koda ya da
//! dosyaya yazılmaz).

use crate::error::AppError;

/// Web uygulamasıyla aynı Worker (worker/wrangler.jsonc → routes)
pub const DEFAULT_API_ORIGIN: &str = "https://app.dogukankirali.com";
pub const API_PREFIX: &str = "/api";

#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    /// Örn. `https://app.dogukankirali.com` (sonda `/` yok)
    pub api_origin: String,
}

impl AppConfig {
    /// `KIROKU_API_ORIGIN` ile yerel Worker'a (`http://localhost:8787`) yönlendirilebilir.
    pub fn from_env() -> Result<Self, AppError> {
        let origin = std::env::var("KIROKU_API_ORIGIN").unwrap_or_else(|_| DEFAULT_API_ORIGIN.to_string());
        Self::with_origin(&origin)
    }

    pub fn with_origin(origin: &str) -> Result<Self, AppError> {
        let origin = origin.trim().trim_end_matches('/');
        let local = origin.starts_with("http://localhost") || origin.starts_with("http://127.0.0.1");
        if !(origin.starts_with("https://") || local) || origin.len() <= "https://".len() {
            return Err(AppError::Config(format!("API adresi https:// ile başlamalı (yerel geliştirme için http://localhost): {origin}")));
        }
        Ok(Self { api_origin: origin.to_string() })
    }

    pub fn api_base(&self) -> String {
        format!("{}{}", self.api_origin, API_PREFIX)
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { api_origin: DEFAULT_API_ORIGIN.to_string() }
    }
}

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn renderer_name() -> &'static str {
    if cfg!(feature = "cpu") { "CPU (Vello CPU + softbuffer)" } else { "GPU (wgpu + Vello)" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_validation() {
        assert_eq!(AppConfig::with_origin("https://example.com/").unwrap().api_base(), "https://example.com/api");
        assert!(AppConfig::with_origin("http://localhost:8787").is_ok());
        assert!(AppConfig::with_origin("http://example.com").is_err());
        assert!(AppConfig::with_origin("https://").is_err());
        assert!(AppConfig::with_origin("ftp://x").is_err());
    }
}
