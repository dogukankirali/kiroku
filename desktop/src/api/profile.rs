//! Profil sayfası uçları (web `Services/ProfileService.ts` + `AuthService.updateProfile` + `lib/push.ts`).
//!
//! - `PUT /profile`: yalnızca gönderilen alanlar değişir (Worker `has(k)`); şifre için
//!   `currentPassword` zorunlu. Yanıt güncel kullanıcı.
//! - `GET /profile/top-anime?limit=`: kullanıcının en yüksek puan verdiği animeler.
//! - `POST /profile/tokens` → `{token, id, name, createdAt}`; anahtar yalnızca bu yanıtta görünür.
//! - `GET|PUT /admin/airing`: yayın takibi genel anahtarı (yalnızca admin).
//! - `POST /push/test`: hesabın kayıtlı tarayıcılarına deneme bildirimi.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::ApiClient;
use crate::error::AppError;
use crate::models::{Anime, User};

/// `PUT /profile` gövdesi; `None` alanlar gönderilmez (sunucuda değişmez)
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    /// https bağlantısı ya da 300 KB'tan küçük `data:image`; boş metin avatarı kaldırır
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_recommendations: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify_new_episodes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_password: Option<String>,
}

/// Yeni anahtar: `token` yalnızca bu yanıtta gelir
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CreatedToken {
    pub token: String,
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

impl std::fmt::Debug for CreatedToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedToken").field("token", &"<gizli>").field("id", &self.id).field("name", &self.name).finish()
    }
}

#[derive(Deserialize)]
struct DataList<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

impl ApiClient {
    pub async fn update_profile(&self, update: &ProfileUpdate) -> Result<User, AppError> {
        self.put("/profile", update).await
    }

    pub async fn top_anime(&self, limit: usize) -> Result<Vec<Anime>, AppError> {
        let body: DataList<Anime> = self.get("/profile/top-anime", &[("limit", limit.to_string())]).await?;
        Ok(body.data)
    }

    pub async fn create_token(&self, name: &str) -> Result<CreatedToken, AppError> {
        self.post("/profile/tokens", &json!({ "name": name })).await
    }

    pub async fn airing_enabled(&self) -> Result<bool, AppError> {
        let body: Enabled = self.get("/admin/airing", &[]).await?;
        Ok(body.enabled)
    }

    pub async fn set_airing_enabled(&self, enabled: bool) -> Result<bool, AppError> {
        let body: Enabled = self.put("/admin/airing", &json!({ "enabled": enabled })).await?;
        Ok(body.enabled)
    }

    pub async fn send_test_push(&self) -> Result<(), AppError> {
        let _: serde_json::Value = self.post("/push/test", &json!({})).await?;
        Ok(())
    }
}

/// Web `saveProfile` doğrulamaları, aynı sıra ve metinlerle
pub fn validate_profile(email: &str, username: &str) -> Result<(), &'static str> {
    if !crate::api::auth::is_email(email.trim()) {
        return Err("Geçerli bir e-posta adresi gir");
    }
    if username.trim().chars().count() < 3 {
        return Err("Kullanıcı adı en az 3 karakter olmalı");
    }
    Ok(())
}

/// Web `savePassword` doğrulamaları
pub fn validate_password_change(new_password: &str, confirm: &str) -> Result<(), &'static str> {
    if new_password.chars().count() < 6 {
        return Err("Yeni şifre en az 6 karakter olmalı");
    }
    if new_password != confirm {
        return Err("Yeni şifreler eşleşmiyor");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_sends_only_given_fields_in_camel_case() {
        let u = ProfileUpdate { show_recommendations: Some(true), ..Default::default() };
        assert_eq!(serde_json::to_value(&u).unwrap(), json!({ "showRecommendations": true }));
        let u = ProfileUpdate { avatar_url: Some(String::new()), first_name: Some("A".into()), ..Default::default() };
        assert_eq!(serde_json::to_value(&u).unwrap(), json!({ "avatarUrl": "", "firstName": "A" }));
    }

    #[test]
    fn validation_matches_web() {
        assert_eq!(validate_profile("bad", "abc"), Err("Geçerli bir e-posta adresi gir"));
        assert_eq!(validate_profile("a@b.co", "ab"), Err("Kullanıcı adı en az 3 karakter olmalı"));
        assert_eq!(validate_profile("a@b.co", "abc"), Ok(()));
        assert_eq!(validate_password_change("12345", "12345"), Err("Yeni şifre en az 6 karakter olmalı"));
        assert_eq!(validate_password_change("123456", "123457"), Err("Yeni şifreler eşleşmiyor"));
        assert_eq!(validate_password_change("123456", "123456"), Ok(()));
    }

    #[test]
    fn created_token_debug_hides_secret() {
        let t = CreatedToken { token: "kk_secret".into(), id: 1, name: "x".into(), created_at: String::new() };
        assert!(!format!("{t:?}").contains("kk_secret"));
    }
}
