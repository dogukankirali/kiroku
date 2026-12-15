//! Hesap: giriş, kayıt, şifre sıfırlama (web `app/login`, `app/register`, `app/forgot-password`)
//! ve giriş yapılmışsa hesap özeti + çıkış.
//!
//! Web ile aynı alanlar, doğrulamalar ve metinler. Farklar (masaüstüne özgü):
//! - Giriş alanı kullanıcı adı **ya da e-posta** kabul eder (`/auth/extension-token` ikisini de
//!   arıyor; web'in `/auth/login`'i yalnızca kullanıcı adı).
//! - Google ile giriş yok: Worker'daki akış web çerezine bağlı (API_COMPATIBILITY §11.1, karar bekliyor).

use dioxus::prelude::*;

use crate::api::auth::{device_token_name, is_email, password_strength, strength_label, validate_register};
use crate::components::*;
use crate::router::Route;
use crate::state::session::{AuthState, use_auth};
use crate::state::ui::{use_nav, use_ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Login,
    Register,
    Forgot,
}

#[component]
pub fn AccountPage() -> Element {
    let auth = use_auth();
    let state = auth.state.read().clone();
    rsx! {
        div { class: "content account-page", id: "content",
            match state {
                AuthState::Checking => rsx! {
                    div { class: "auth-card", aria_busy: "true",
                        div { class: "skeleton auth-sk-title" }
                        div { class: "skeleton auth-sk-line" }
                        div { class: "skeleton auth-sk-line" }
                    }
                },
                AuthState::SignedOut => rsx! { AuthForms {} },
                AuthState::SignedIn { user, offline } => rsx! { AccountSummary { user: *user, offline } },
            }
        }
    }
}

#[component]
fn AuthShell(#[props(into)] title: String, #[props(into)] subtitle: String, footer: Element, children: Element) -> Element {
    rsx! {
        div { class: "auth-card",
            div { class: "auth-brand", div { class: "brand-mark jp", "記" } span { class: "brand-name", "Kiroku" } }
            div { class: "col gap-1",
                h1 { class: "t-title", "{title}" }
                span { class: "muted", "{subtitle}" }
            }
            {children}
            div { class: "auth-footer muted", {footer} }
        }
    }
}

#[component]
fn AuthForms() -> Element {
    let mut mode = use_signal(|| Mode::Login);
    rsx! {
        match mode() {
            Mode::Login => rsx! { LoginForm { on_mode: move |m| mode.set(m) } },
            Mode::Register => rsx! { RegisterForm { on_mode: move |m| mode.set(m) } },
            Mode::Forgot => rsx! { ForgotForm { on_mode: move |m| mode.set(m) } },
        }
    }
}

#[component]
fn Alert(#[props(into)] text: String, #[props(default)] success: bool) -> Element {
    rsx! {
        div { class: if success { "auth-alert success" } else { "auth-alert" }, role: "alert",
            Icon { name: if success { IconName::Check } else { IconName::Warning }, class: "icon-s".to_string() }
            span { "{text}" }
        }
    }
}

#[component]
fn LoginForm(on_mode: EventHandler<Mode>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut login = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let notice = auth.notice.read().clone();

    let submit = use_callback(move |_: ()| {
        if busy() {
            return;
        }
        error.set(None);
        if login().trim().is_empty() {
            return error.set(Some("Kullanıcı adı gerekli".into()));
        }
        if password().is_empty() {
            return error.set(Some("Şifre gerekli".into()));
        }
        busy.set(true);
        let auth = auth.clone();
        spawn(async move {
            let result = auth.login(&login(), &password()).await;
            busy.set(false);
            match result {
                Ok(()) => {
                    password.set(String::new());
                    let name = auth.user().map(|u| u.display_name()).unwrap_or_default();
                    ui.success(format!("Hoş geldin, {name}"));
                    nav.go(Route::Home);
                }
                Err(e) => error.set(Some(e.user_message())),
            }
        });
    });

    rsx! {
        AuthShell {
            title: "Tekrar hoş geldin",
            subtitle: "Arşivine devam etmek için giriş yap.",
            footer: rsx! {
                "Hesabın yok mu? "
                span { class: "auth-link", role: "button", id: "to-register", onclick: move |_| on_mode.call(Mode::Register), "Kayıt ol" }
            },
            if let Some(n) = notice.filter(|_| error().is_none()) { Alert { text: n } }
            if let Some(e) = error() { Alert { text: e } }
            div { class: "col gap-4",
                TextField { id: "login-user", label: "Kullanıcı adı ya da e-posta", value: login(), on_input: move |v| login.set(v), on_enter: move |_| submit.call(()) }
                TextField {
                    id: "login-password",
                    label: "Şifre",
                    value: password(),
                    on_input: move |v| password.set(v),
                    password: true,
                    on_enter: move |_| submit.call(()),
                    label_action: rsx! { span { class: "auth-link small", role: "button", id: "to-forgot", onclick: move |e: MouseEvent| { e.prevent_default(); on_mode.call(Mode::Forgot) }, "Şifremi unuttum" } },
                }
                Button { id: "login-submit", label: "Giriş yap", variant: ButtonVariant::Primary, loading: busy(), onclick: move |_| submit.call(()) }
            }
        }
    }
}

#[component]
fn RegisterForm(on_mode: EventHandler<Mode>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut username = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let (strength, color) = strength_label(password_strength(&password()));

    let submit = use_callback(move |_: ()| {
        if busy() {
            return;
        }
        error.set(None);
        if let Err(msg) = validate_register(&username(), &email(), &password(), &confirm()) {
            return error.set(Some(msg.into()));
        }
        busy.set(true);
        let auth = auth.clone();
        spawn(async move {
            let result = auth.register(&username(), &email(), &password()).await;
            busy.set(false);
            match result {
                Ok(()) => {
                    ui.success("Hesabın oluşturuldu");
                    nav.go(Route::Home);
                }
                Err(e) => error.set(Some(e.user_message())),
            }
        });
    });

    rsx! {
        AuthShell {
            title: "Hesap oluştur",
            subtitle: "Birkaç saniyede kendi arşivini başlat.",
            footer: rsx! {
                "Zaten hesabın var mı? "
                span { class: "auth-link", role: "button", id: "to-login", onclick: move |_| on_mode.call(Mode::Login), "Giriş yap" }
            },
            if let Some(e) = error() { Alert { text: e } }
            div { class: "col gap-4",
                TextField { id: "reg-user", label: "Kullanıcı adı", value: username(), on_input: move |v| username.set(v), on_enter: move |_| submit.call(()) }
                TextField { id: "reg-email", label: "E-posta", value: email(), on_input: move |v| email.set(v), on_enter: move |_| submit.call(()) }
                TextField {
                    id: "reg-password",
                    label: "Şifre",
                    value: password(),
                    on_input: move |v| password.set(v),
                    password: true,
                    hint: if password().is_empty() { "En az 6 karakter".to_string() } else { String::new() },
                    label_action: if strength.is_empty() { None } else { Some(rsx! { span { class: "strength", style: "color: {color};", "{strength}" } }) },
                    on_enter: move |_| submit.call(()),
                }
                TextField { id: "reg-confirm", label: "Şifre tekrar", value: confirm(), on_input: move |v| confirm.set(v), password: true, on_enter: move |_| submit.call(()) }
                Button { id: "reg-submit", label: "Hesap oluştur", variant: ButtonVariant::Primary, loading: busy(), onclick: move |_| submit.call(()) }
            }
        }
    }
}

#[component]
fn ForgotForm(on_mode: EventHandler<Mode>) -> Element {
    let auth = use_auth();
    let mut email = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);

    let submit = use_callback(move |_: ()| {
        if busy() || success() {
            return;
        }
        error.set(None);
        if email().trim().is_empty() {
            return error.set(Some("E-posta adresi gerekli".into()));
        }
        if !is_email(&email()) {
            return error.set(Some("Geçerli bir e-posta adresi gir".into()));
        }
        busy.set(true);
        let api = auth.api.clone();
        spawn(async move {
            let result = api.forgot_password(&email()).await;
            busy.set(false);
            match result {
                Ok(_) => {
                    success.set(true);
                    email.set(String::new());
                }
                Err(e) => error.set(Some(e.user_message())),
            }
        });
    });

    rsx! {
        AuthShell {
            title: "Şifreni mi unuttun?",
            subtitle: "Kayıtlı e-posta adresini gir, sana bir sıfırlama bağlantısı gönderelim.",
            footer: rsx! {
                span { class: "auth-link", role: "button", id: "back-to-login", onclick: move |_| on_mode.call(Mode::Login), "Girişe dön" }
            },
            if let Some(e) = error() { Alert { text: e } }
            if success() { Alert { text: "Bağlantı gönderildi. E-postanı kontrol et.", success: true } }
            div { class: "col gap-4",
                TextField { id: "forgot-email", label: "E-posta", value: email(), on_input: move |v| email.set(v), disabled: success(), on_enter: move |_| submit.call(()) }
                Button { id: "forgot-submit", label: "Bağlantı gönder", variant: ButtonVariant::Primary, loading: busy(), disabled: success(), onclick: move |_| submit.call(()) }
                span { class: "t-meta faint", "Bağlantı tarayıcıda açılır; yeni şifreyle buradan giriş yapabilirsin." }
            }
        }
    }
}

#[component]
fn AccountSummary(user: crate::models::User, offline: bool) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut busy = use_signal(|| false);
    let mut retrying = use_signal(|| false);
    let name = user.display_name();
    let auth_logout = auth.clone();
    let auth_retry = auth.clone();
    rsx! {
        div { class: "auth-card",
            div { class: "row gap-4 account-head",
                UserAvatar { name: name.clone(), image: user.avatar_url.clone(), size: 56.0 }
                div { class: "col gap-1 grow",
                    span { class: "t-title", id: "account-name", "{name}" }
                    span { class: "muted", "@{user.username}" }
                    if !user.email.is_empty() { span { class: "t-meta faint", "{user.email}" } }
                }
                if user.is_admin { span { class: "pill admin-pill", "Yönetici" } }
            }
            if offline {
                div { class: "auth-alert warn", role: "status",
                    Icon { name: IconName::Cloud, class: "icon-s".to_string() }
                    span { class: "grow", "Sunucuya ulaşılamadı; hesap bilgileri bu bilgisayardaki kayıttan gösteriliyor." }
                    Button { label: "Tekrar dene", loading: retrying(), onclick: move |_| {
                        retrying.set(true);
                        let auth = auth_retry.clone();
                        spawn(async move { auth.restore().await; retrying.set(false); });
                    } }
                }
            }
            div { class: "col gap-2",
                span { class: "t-meta muted", "Bu bilgisayar \"{device_token_name()}\" adlı anahtarla bağlı. Şifren saklanmaz; anahtar Windows Kimlik Bilgileri Yöneticisi'nde durur ve web'de Profil → Eklenti anahtarları'ndan iptal edilebilir." }
            }
            div { class: "row gap-2",
                Button { id: "logout", label: "Çıkış yap", icon: IconName::Logout, variant: ButtonVariant::Secondary, loading: busy(), onclick: move |_| {
                    busy.set(true);
                    let auth = auth_logout.clone();
                    spawn(async move {
                        auth.logout().await;
                        ui.info("Çıkış yapıldı");
                    });
                } }
            }
        }
    }
}

pub const CSS: &str = r#"
.account-page { display: flex; justify-content: center; align-items: flex-start; padding-top: var(--space-6); }
.auth-card { width: 420px; max-width: 100%; display: flex; flex-direction: column; gap: var(--space-5); padding: var(--space-6); border: 1px solid var(--hairline); border-radius: var(--radius-l); background: var(--surface-1); box-shadow: var(--shadow-float); animation: k-rise-in var(--motion-base) ease-out; }
.auth-brand { display: flex; align-items: center; gap: var(--space-2); }
.auth-footer { font-size: 13px; text-align: center; }
.auth-link { color: var(--accent-soft); font-weight: 600; cursor: pointer; }
.auth-link:hover { color: var(--text); }
.auth-link.small { font-size: 12px; font-weight: 500; }
.auth-alert { display: flex; align-items: center; gap: var(--space-2); padding: 10px 12px; border-radius: var(--radius-m); font-size: 13px; color: var(--danger); background: rgba(239, 107, 115, 0.1); border: 1px solid rgba(239, 107, 115, 0.3); }
.auth-alert.success { color: var(--success); background: rgba(76, 195, 138, 0.1); border-color: rgba(76, 195, 138, 0.3); }
.auth-alert.warn { color: var(--warning); background: rgba(232, 176, 75, 0.1); border-color: rgba(232, 176, 75, 0.3); }
.strength { font-size: 12px; font-weight: 600; }
.account-head { align-items: center; }
.admin-pill { color: var(--accent-soft); background: var(--accent-wash); border-color: rgba(139, 124, 246, 0.35); }
.auth-sk-title { height: 28px; width: 60%; border-radius: 6px; }
.auth-sk-line { height: 38px; width: 100%; border-radius: 10px; }
"#;
