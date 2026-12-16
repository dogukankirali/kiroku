//! Kimlik uçları. Masaüstü, web'in 24 saatlik JWT'si yerine `POST /auth/extension-token` ile
//! uzun ömürlü `kk_` anahtarı alır (yenileme ucu yok; anahtar Profil → Anahtarlar'da görünür ve
//! iptal edilebilir). Kayıt `POST /auth/register` ile yapılır, ardından aynı bilgilerle anahtar alınır.

use serde_json::json;

use super::ApiClient;
use crate::error::AppError;
use crate::models::{ApiTokenInfo, IssuedToken, User};

#[derive(Debug, serde::Deserialize)]
struct MessageBody {
    #[serde(default)]
    message: String,
}

/// Anahtarın Profil → Anahtarlar listesinde görünen adı (worker 60 karakterde keser)
pub fn device_token_name() -> String {
    let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
    let host = host.trim();
    let name = if host.is_empty() { "Kiroku Masaüstü".to_string() } else { format!("Kiroku Masaüstü ({host})") };
    name.chars().take(60).collect()
}

impl ApiClient {
    /// Kullanıcı adı **ya da e-posta** + şifre → `kk_` anahtarı
    pub async fn issue_token(&self, login: &str, password: &str) -> Result<IssuedToken, AppError> {
        self.post("/auth/extension-token", &json!({ "username": login.trim(), "password": password, "name": device_token_name() })).await
    }

    /// Yeni hesap. Yanıttaki JWT kullanılmaz; çağıran ardından `issue_token` ile anahtar alır.
    pub async fn register(&self, username: &str, email: &str, password: &str) -> Result<User, AppError> {
        self.post("/auth/register", &json!({ "username": username.trim(), "email": email.trim(), "password": password })).await
    }

    /// Sıfırlama bağlantısı e-postayla gider (bağlantı web sitesini açar). Sunucu, hesap olsa da
    /// olmasa da aynı metni döndürür.
    pub async fn forgot_password(&self, email: &str) -> Result<String, AppError> {
        let body: MessageBody = self.post("/auth/forgot-password", &json!({ "email": email.trim() })).await?;
        Ok(body.message)
    }

    pub async fn profile(&self) -> Result<User, AppError> {
        self.get("/profile", &[]).await
    }

    pub async fn tokens(&self) -> Result<Vec<ApiTokenInfo>, AppError> {
        self.get("/profile/tokens", &[]).await
    }

    pub async fn revoke_token(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete("/profile/tokens", &[("id", id.to_string())]).await?;
        Ok(())
    }
}

/// Web'deki kayıt formu kuralları (`app/register/page.tsx`), aynı sıra ve metinlerle
pub fn validate_register(username: &str, email: &str, password: &str, confirm: &str) -> Result<(), &'static str> {
    if username.trim().is_empty() {
        return Err("Kullanıcı adı gerekli");
    }
    if email.trim().is_empty() {
        return Err("E-posta adresi gerekli");
    }
    if !is_email(email) {
        return Err("Geçerli bir e-posta adresi gir");
    }
    if password.is_empty() {
        return Err("Şifre gerekli");
    }
    if password.chars().count() < 6 {
        return Err("Şifre en az 6 karakter olmalı");
    }
    if password != confirm {
        return Err("Şifreler eşleşmiyor");
    }
    Ok(())
}

/// Web'deki `/^[^\s@]+@[^\s@]+\.[^\s@]+$/`
pub fn is_email(s: &str) -> bool {
    let s = s.trim();
    let Some((local, domain)) = s.split_once('@') else { return false };
    let ok = |p: &str| !p.is_empty() && !p.contains('@') && !p.chars().any(char::is_whitespace);
    let Some((name, tld)) = domain.rsplit_once('.') else { return false };
    ok(local) && ok(name) && ok(tld)
}

/// Şifre gücü 0–4 (web `passwordStrength`): uzunluk ≥6, ≥10, harf+rakam, sembol
pub fn password_strength(pw: &str) -> usize {
    if pw.is_empty() {
        return 0;
    }
    let letters = |c: char| c.is_ascii_alphabetic() || "çğıöşüÇĞİÖŞÜ".contains(c);
    let len = pw.chars().count();
    let mut s = 0;
    if len >= 6 {
        s += 1;
    }
    if len >= 10 {
        s += 1;
    }
    if pw.chars().any(letters) && pw.chars().any(|c| c.is_ascii_digit()) {
        s += 1;
    }
    if pw.chars().any(|c| !(letters(c) || c.is_ascii_digit())) {
        s += 1;
    }
    s
}

pub fn strength_label(s: usize) -> (&'static str, &'static str) {
    match s {
        0 => ("", "var(--text-faint)"),
        1 => ("Zayıf", "var(--danger)"),
        2 => ("Orta", "var(--warning)"),
        3 => ("İyi", "#60A5FA"),
        _ => ("Güçlü", "var(--success)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_rules_match_web() {
        assert_eq!(validate_register("", "a@b.c", "123456", "123456"), Err("Kullanıcı adı gerekli"));
        assert_eq!(validate_register("dogu", "", "123456", "123456"), Err("E-posta adresi gerekli"));
        assert_eq!(validate_register("dogu", "a@b", "123456", "123456"), Err("Geçerli bir e-posta adresi gir"));
        assert_eq!(validate_register("dogu", "a@b.c", "", ""), Err("Şifre gerekli"));
        assert_eq!(validate_register("dogu", "a@b.c", "12345", "12345"), Err("Şifre en az 6 karakter olmalı"));
        assert_eq!(validate_register("dogu", "a@b.c", "123456", "123457"), Err("Şifreler eşleşmiyor"));
        assert_eq!(validate_register("dogu", "a@b.c", "123456", "123456"), Ok(()));
    }

    #[test]
    fn email_shape() {
        assert!(is_email("dogu@example.com"));
        assert!(!is_email("dogu@example"));
        assert!(!is_email("do gu@example.com"));
        assert!(!is_email("@example.com"));
        assert!(!is_email("a@@b.com"));
    }

    #[test]
    fn strength_like_web() {
        assert_eq!(password_strength(""), 0);
        assert_eq!(password_strength("abcdef"), 1);
        assert_eq!(password_strength("abcdef12"), 2);
        assert_eq!(password_strength("abcdefgh1234"), 3);
        assert_eq!(password_strength("abcdefgh12!4"), 4);
        assert_eq!(password_strength("şifreöğü9"), 2);
    }

    #[test]
    fn token_name_is_bounded() {
        assert!(device_token_name().starts_with("Kiroku Masaüstü"));
        assert!(device_token_name().chars().count() <= 60);
    }
}
