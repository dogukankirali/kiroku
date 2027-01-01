//! Gerçek Worker'a karşı API testleri. Yalnızca `KIROKU_TEST_API` verilince çalışır:
//!
//! ```sh
//! cd worker && cp .dev.vars.example .dev.vars && npm ci
//! npx wrangler d1 migrations apply kiroku --local
//! mkdir -p ../frontend/out && npx wrangler dev --port 8787   # ayrı terminalde
//! cd ../desktop && KIROKU_TEST_API=http://127.0.0.1:8787 cargo test --test api_integration -- --nocapture
//! ```
//!
//! Her çalıştırma yeni, rastgele adlı bir test kullanıcısı açar (yalnızca yerel D1'e yazılır).
//! Üretim sunucusuna karşı çalıştırılmaz: adres yerel değilse test durur.

use kiroku_desktop::api::ApiClient;
use kiroku_desktop::api::auth::device_token_name;
use kiroku_desktop::config::AppConfig;
use kiroku_desktop::error::AppError;
use kiroku_desktop::native::credentials::{CredentialStore, StoredSession};

fn local_api() -> Option<ApiClient> {
    let origin = std::env::var("KIROKU_TEST_API").ok()?;
    assert!(
        origin.starts_with("http://127.0.0.1") || origin.starts_with("http://localhost"),
        "entegrasyon testleri yalnızca yerel wrangler dev'e karşı çalışır"
    );
    Some(ApiClient::new(&AppConfig::with_origin(&origin).unwrap()).unwrap())
}

fn unique() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    format!("masaustu{}", n % 1_000_000_000)
}

#[tokio::test(flavor = "current_thread")]
async fn register_login_profile_revoke() {
    let Some(api) = local_api() else {
        eprintln!("KIROKU_TEST_API yok, atlandı");
        return;
    };
    let user = unique();
    let email = format!("{user}@example.com");
    let password = "test-sifre-123";

    // Kayıt
    let created = api.register(&user, &email, password).await.expect("kayıt");
    assert_eq!(created.username, user);
    // Aynı kullanıcı adı ikinci kez: 409, sunucunun Türkçe metni
    match api.register(&user, &format!("x{email}"), password).await {
        Err(AppError::Api(m)) => assert_eq!(m, "Bu kullanıcı adı zaten kullanılıyor"),
        other => panic!("beklenmeyen: {other:?}"),
    }

    // Yanlış şifre: oturumsuz istekte 401 → sunucunun metni
    match api.issue_token(&user, "yanlis").await {
        Err(AppError::Api(m)) => assert_eq!(m, "Geçersiz kullanıcı adı veya şifre"),
        other => panic!("beklenmeyen: {other:?}"),
    }

    // E-postayla anahtar al
    let issued = api.issue_token(&email, password).await.expect("anahtar");
    assert!(issued.token.starts_with("kk_"));
    assert_eq!(issued.username, user);
    api.set_token(Some(issued.token.clone()));

    // Profil
    let me = api.profile().await.expect("profil");
    assert_eq!(me.username, user);
    assert_eq!(me.email, email);
    assert!(!me.is_admin);

    // Anahtar listede cihaz adıyla görünür
    let tokens = api.tokens().await.expect("anahtarlar");
    let mine = tokens.iter().find(|t| t.name == device_token_name()).expect("cihaz anahtarı listede");

    // Kimlik deposu (bellek içi) gidiş-dönüş
    let store = CredentialStore::memory();
    let origin = api.origin().to_string();
    store
        .save(&origin, &StoredSession { token: issued.token.clone(), token_id: Some(mine.id), username: user.clone(), is_admin: false })
        .unwrap();
    assert_eq!(store.load(&origin).unwrap().token_id, Some(mine.id));

    // İptal → aynı anahtarla istek 401 → oturum düşer
    api.revoke_token(mine.id).await.expect("iptal");
    match api.profile().await {
        Err(AppError::Unauthorized) => {}
        other => panic!("iptal edilmiş anahtar kabul edildi: {other:?}"),
    }

    // Şifre sıfırlama: hesap olsa da olmasa da aynı metin
    api.set_token(None);
    let msg = api.forgot_password(&email).await.expect("sıfırlama");
    assert!(msg.contains("şifre sıfırlama bağlantısı"), "{msg}");
}

#[tokio::test(flavor = "current_thread")]
async fn unknown_route_and_missing_auth() {
    let Some(api) = local_api() else { return };
    // Oturumsuz korumalı uç: 401 ama oturum yokken Unauthorized değil, sunucu metni
    match api.profile().await {
        Err(AppError::Api(m)) => assert_eq!(m, "Yetkilendirme başlığı eksik"),
        other => panic!("beklenmeyen: {other:?}"),
    }
    // Bilinmeyen /api yolu: 404 {message: "Bulunamadı"}
    match api.get::<serde_json::Value>("/yok-boyle-bir-uc", &[]).await {
        Err(AppError::Api(m)) => assert_eq!(m, "Bulunamadı"),
        other => panic!("beklenmeyen: {other:?}"),
    }
}
