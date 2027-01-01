//! Uygulama hata türleri. Kullanıcıya gösterilen metin Türkçe ve eyleme dönüktür; teknik
//! ayrıntı yalnızca loga yazılır. Hata metinleri asla belirteç, parola ya da tam istek
//! gövdesi içermez.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Yapılandırma hatası: {0}")]
    Config(String),
    #[error("Dosya işlemi başarısız: {context}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
    #[error("Sunucuya ulaşılamadı. İnternet bağlantını kontrol edip tekrar dene.")]
    Network(String),
    #[error("Oturumun sona erdi. Lütfen yeniden giriş yap.")]
    Unauthorized,
    /// 403: yetki yok (ör. admin işlemi). Metin sunucudan gelir.
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    Api(String),
    #[error("Beklenmeyen yanıt alındı.")]
    Decode(String),
}

impl AppError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io { context: context.into(), source }
    }

    /// Kullanıcıya gösterilecek kısa metin
    pub fn user_message(&self) -> String {
        self.to_string()
    }

    /// Sunucunun metni varsa o, yoksa verilen metin (web `err?.response?.data?.message || "…"`)
    pub fn user_message_or(&self, fallback: &str) -> String {
        match self {
            Self::Api(m) | Self::Forbidden(m) if !m.trim().is_empty() => m.clone(),
            Self::Network(_) | Self::Unauthorized => self.to_string(),
            _ => fallback.to_string(),
        }
    }

    /// Yeniden denemek anlamlı mı (ağ hataları evet, yetki/doğrulama hayır)
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Network(_) | Self::Io { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_user_facing() {
        let e = AppError::Network("dns error: secret-host".into());
        assert!(!e.user_message().contains("secret-host"), "teknik ayrıntı kullanıcı metnine sızmamalı");
        assert!(e.is_retryable());
        assert!(!AppError::Unauthorized.is_retryable());
    }
}
