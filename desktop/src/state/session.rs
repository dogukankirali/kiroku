//! Oturum: giriş, açılışta geri yükleme, çıkış ve 401 akışı.
//!
//! Web ile aynı davranış (`contexts/AuthContext.tsx`): açılışta saklı oturum varsa profil sunucudan
//! tazelenir; sunucu anahtarı reddederse (401) oturum düşer ve giriş ekranına dönülür. Masaüstüne
//! özgü fark: sunucuya **ulaşılamıyorsa** oturum düşürülmez (web her hatada çıkış yapıyor);
//! kullanıcı adı ve yetki saklı kayıttan gösterilir, "çevrimdışı" işaretiyle.

use dioxus::prelude::*;

use crate::api::ApiClient;
use crate::api::auth::device_token_name;
use crate::error::AppError;
use crate::models::User;
use crate::native::credentials::{CredentialStore, StoredSession};

#[derive(Clone, Debug, PartialEq)]
pub enum AuthState {
    /// Saklı oturum sunucuya soruluyor
    Checking,
    SignedOut,
    SignedIn {
        user: Box<User>,
        /// Profil sunucudan alınamadı (ağ yok); bilgiler saklı kayıttan
        offline: bool,
    },
}

#[derive(Clone, PartialEq)]
pub struct Auth {
    pub state: Signal<AuthState>,
    /// Giriş ekranında bir kez gösterilecek not (ör. "Oturumun sona erdi")
    pub notice: Signal<Option<String>>,
    pub api: ApiClient,
    pub store: CredentialStore,
}

impl Auth {
    pub fn new(api: ApiClient, store: CredentialStore) -> Self {
        let root = ScopeId::ROOT;
        Self { state: Signal::new_in_scope(AuthState::Checking, root), notice: Signal::new_in_scope(None, root), api, store }
    }

    pub fn user(&self) -> Option<User> {
        match &*self.state.read() {
            AuthState::SignedIn { user, .. } => Some((**user).clone()),
            _ => None,
        }
    }

    pub fn is_signed_in(&self) -> bool {
        matches!(*self.state.read(), AuthState::SignedIn { .. })
    }

    pub fn is_admin(&self) -> bool {
        self.user().is_some_and(|u| u.is_admin)
    }

    fn origin(&self) -> String {
        self.api.origin().to_string()
    }

    /// Açılışta: saklı anahtar varsa profili tazeler
    pub async fn restore(&self) {
        let mut state = self.state;
        let Some(saved) = self.store.load(&self.origin()) else {
            state.set(AuthState::SignedOut);
            return;
        };
        self.api.set_token(Some(saved.token.clone()));
        match self.api.profile().await {
            Ok(user) => {
                tracing::info!(user = %user.username, "oturum geri yüklendi");
                state.set(AuthState::SignedIn { user: Box::new(user), offline: false });
            }
            Err(AppError::Unauthorized) => {
                tracing::info!("saklı anahtar reddedildi (iptal edilmiş ya da silinmiş)");
                self.drop_session(Some("Oturumun sona erdi. Lütfen yeniden giriş yap."));
            }
            Err(err) => {
                tracing::warn!(err = %err.user_message(), "profil alınamadı, çevrimdışı devam ediliyor");
                let user = User { username: saved.username.clone(), is_admin: saved.is_admin, ..Default::default() };
                state.set(AuthState::SignedIn { user: Box::new(user), offline: true });
            }
        }
    }

    /// Kullanıcı adı ya da e-posta + şifre. Başarıda anahtar kimlik deposuna yazılır.
    pub async fn login(&self, login: &str, password: &str) -> Result<(), AppError> {
        let issued = self.api.issue_token(login, password).await?;
        self.api.set_token(Some(issued.token.clone()));
        let user = match self.api.profile().await {
            Ok(u) => u,
            Err(e) => {
                self.api.set_token(None);
                return Err(e);
            }
        };
        // Çıkışta sunucudan iptal edebilmek için anahtarın kimliği (liste en yeniden eskiye)
        let name = device_token_name();
        let token_id = match self.api.tokens().await {
            Ok(list) => list.into_iter().find(|t| t.name == name).map(|t| t.id),
            Err(err) => {
                tracing::warn!(err = %err.user_message(), "anahtar listesi alınamadı");
                None
            }
        };
        let saved = StoredSession { token: issued.token, token_id, username: user.username.clone(), is_admin: user.is_admin };
        if let Err(err) = self.store.save(&self.origin(), &saved) {
            // Oturum bu açılış için sürer; bir sonraki açılışta yeniden giriş gerekir
            tracing::warn!(%err, "oturum saklanamadı");
        }
        tracing::info!(user = %user.username, "giriş yapıldı");
        let mut notice = self.notice;
        notice.set(None);
        let mut state = self.state;
        state.set(AuthState::SignedIn { user: Box::new(user), offline: false });
        Ok(())
    }

    /// Yeni hesap, ardından aynı bilgilerle giriş
    pub async fn register(&self, username: &str, email: &str, password: &str) -> Result<(), AppError> {
        self.api.register(username, email, password).await?;
        self.login(username, password).await
    }

    /// Çıkış: anahtar sunucuda iptal edilir (ağ yoksa yerelde silinir), kimlik deposu temizlenir
    pub async fn logout(&self) {
        if let Some(id) = self.store.load(&self.origin()).and_then(|s| s.token_id)
            && let Err(err) = self.api.revoke_token(id).await
        {
            tracing::warn!(err = %err.user_message(), "anahtar sunucuda iptal edilemedi");
        }
        self.drop_session(None);
        tracing::info!("çıkış yapıldı");
    }

    /// Profil kaydedilince üst çubuk ve kenar çubuğu da güncellensin (web `updateProfile({})`).
    /// Kullanıcı adı değiştiyse çevrimdışı açılış için saklanan ad da güncellenir.
    pub fn set_user(&self, user: User) {
        if let Some(mut saved) = self.store.load(&self.origin())
            && (saved.username != user.username || saved.is_admin != user.is_admin)
        {
            saved.username = user.username.clone();
            saved.is_admin = user.is_admin;
            if let Err(err) = self.store.save(&self.origin(), &saved) {
                tracing::warn!(%err, "oturum kaydı güncellenemedi");
            }
        }
        let mut state = self.state;
        state.set(AuthState::SignedIn { user: Box::new(user), offline: false });
    }

    /// Bu bilgisayarın anahtarının sunucudaki kimliği (Profil → Eklenti anahtarları'nda işaretlenir)
    pub fn current_token_id(&self) -> Option<i64> {
        self.store.load(&self.origin()).and_then(|s| s.token_id)
    }

    /// Bu bilgisayarın anahtarı Profil'den iptal edildi: oturum yerelde kapanır
    pub fn token_revoked(&self) {
        self.drop_session(Some("Bu bilgisayarın anahtarını iptal ettin. Yeniden giriş yapabilirsin."));
    }

    /// Herhangi bir istekte 401 gelince çağrılır
    pub fn handle_error(&self, err: &AppError) {
        if matches!(err, AppError::Unauthorized) && self.is_signed_in() {
            self.drop_session(Some("Oturumun sona erdi. Lütfen yeniden giriş yap."));
        }
    }

    fn drop_session(&self, notice_text: Option<&str>) {
        self.api.set_token(None);
        if let Err(err) = self.store.clear(&self.origin()) {
            tracing::warn!(%err, "oturum kaydı silinemedi");
        }
        let mut notice = self.notice;
        notice.set(notice_text.map(str::to_string));
        let mut state = self.state;
        state.set(AuthState::SignedOut);
    }
}

pub fn use_auth() -> Auth {
    use_context::<Auth>()
}
