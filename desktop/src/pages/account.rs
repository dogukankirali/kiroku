//! Giriş, kayıt, şifre sıfırlama (web `app/login`, `app/register`, `app/forgot-password`) ve
//! giriş yapılmışsa hesap özeti + çıkış.
//!
//! Web ile aynı düzen: giriş yapılmamışken uygulama **kenar çubuğu ve üst çubuk olmadan** tam ekran
//! giriş düzenini gösterir (web `Layout.tsx` AUTH_ROUTES + `ProtectedRoute`). Solda kayan kapak
//! mozaiği ve başlık, sağda form (web `AuthShell.tsx`); dar pencerede yalnızca form. Alanlar,
//! doğrulamalar ve metinler web'dekiyle aynı. Masaüstüne özgü farklar:
//! - Giriş alanı kullanıcı adı **ya da e-posta** kabul eder (`/auth/extension-token` ikisini de
//!   arıyor; web'in `/auth/login`'i yalnızca kullanıcı adı).
//! - Google ile giriş yok: Worker'daki akış web çerezine bağlı (API_COMPATIBILITY §11.1, karar bekliyor).

use dioxus::prelude::*;

use crate::api::auth::{device_token_name, is_email, password_strength, strength_label, validate_register};
use crate::api::showcase;
use crate::components::*;
use crate::native::paths::AppPaths;
use crate::router::Route;
use crate::state::session::{AuthState, use_auth};
use crate::state::ui::{use_nav, use_ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Login,
    Register,
    Forgot,
}

/// Giriş yapılmamışken tüm pencereyi kaplayan düzen (kabuk yerine `App` çizer)
#[component]
pub fn AuthScreen() -> Element {
    rsx! {
        div { class: "auth-screen", id: "auth-screen",
            Showcase {}
            div { class: "auth-side",
                div { class: "auth-panel", AuthForms {} }
            }
        }
    }
}

/// Açılışta saklı oturum sunucuya sorulurken (web `ProtectedRoute` yükleniyor durumu)
#[component]
pub fn AuthSplash() -> Element {
    rsx! {
        div { class: "auth-splash", id: "auth-splash", aria_busy: "true",
            Brand {}
            span { class: "auth-spinner" }
        }
    }
}

#[component]
fn Brand() -> Element {
    rsx! {
        div { class: "auth-brand",
            div { class: "auth-brand-mark jp", "記" }
            div { class: "col",
                span { class: "auth-brand-name", "Kiroku" }
                span { class: "auth-brand-sub", "記録 · medya arşivi" }
            }
        }
    }
}

#[component]
fn Showcase() -> Element {
    let auth = use_auth();
    let paths: Option<AppPaths> = use_context();
    let covers = use_resource(move || {
        let api = auth.api.clone();
        let data_dir = paths.as_ref().map(|p| p.data_dir.clone());
        async move { showcase::load(&api, data_dir.as_deref(), showcase::SHOWCASE_COUNT).await }
    });
    let list = covers.read().clone().unwrap_or_default();
    let cols = showcase::columns(&list, showcase::SHOWCASE_COLUMNS);
    rsx! {
        div { class: "auth-showcase", id: "auth-showcase",
            if list.len() >= showcase::SHOWCASE_MIN {
                div { class: "mosaic", id: "auth-mosaic", aria_hidden: "true",
                    for (i , col) in cols.into_iter().enumerate() {
                        div { key: "{i}", class: "mosaic-col",
                            // Liste iki kez alt alta: -%50 kaydırınca kesintisiz döngü olur
                            div {
                                class: if i % 2 == 1 { "mosaic-track reverse" } else { "mosaic-track" },
                                style: "animation-duration: {60 + i * 12}s;",
                                for (j , src) in col.iter().chain(col.iter()).enumerate() {
                                    div { key: "{j}", class: "mosaic-cover", img { src: "{src}", alt: "" } }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "showcase-fade" }
            div { class: "showcase-copy",
                span { class: "showcase-title", "İzlediğin her şey," br {} "tek bir arşivde." }
                span { class: "showcase-text", "Anime, manga, kitap ve dizilerini puanla, ilerlemeni takip et, izleme listeni düzenle." }
            }
        }
    }
}

/// Giriş yapılmışken Hesap sayfası (profil düzenleme Faz 6, web `app/profile`)
#[component]
pub fn AccountPage() -> Element {
    let auth = use_auth();
    let state = auth.state.read().clone();
    rsx! {
        div { class: "content account-page", id: "content",
            match state {
                AuthState::SignedIn { user, offline } => rsx! { AccountSummary { user: *user, offline } },
                // Giriş yapılmamışken bu sayfa çizilmez (App tam ekran giriş düzenini gösterir)
                _ => rsx! {
                    div { class: "auth-card", aria_busy: "true",
                        div { class: "skeleton auth-sk-title" }
                        div { class: "skeleton auth-sk-line" }
                    }
                },
            }
        }
    }
}

#[component]
fn AuthShell(#[props(into)] title: String, #[props(into)] subtitle: String, footer: Element, children: Element) -> Element {
    rsx! {
        div { class: "auth-form",
            Brand {}
            h1 { class: "auth-title", "{title}" }
            span { class: "auth-subtitle", "{subtitle}" }
            {children}
            div { class: "auth-footer", {footer} }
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
                    // Odaklı giriş alanı kalktı: klavye kısayolları çalışsın diye odak kabuğa (L4)
                    ui.focus_shell();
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
                TextField { id: "login-user", label: "Kullanıcı adı ya da e-posta", value: login(), on_input: move |v| login.set(v), on_enter: move |_| submit.call(()), autofocus: true }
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
    let level = password_strength(&password());
    let (strength, color) = strength_label(level);
    let password_hint = Some(if password().is_empty() {
        rsx! { span { class: "field-label-hint", "En az 6 karakter" } }
    } else {
        rsx! { span { class: "strength", id: "reg-strength", style: "color: {color};", "{strength}" } }
    });
    let mismatch = (!confirm().is_empty() && confirm() != password())
        .then(|| rsx! { span { class: "field-label-hint danger", id: "reg-mismatch", "Eşleşmiyor" } });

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
                    ui.focus_shell();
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
                TextField { id: "reg-user", label: "Kullanıcı adı", value: username(), on_input: move |v| username.set(v), on_enter: move |_| submit.call(()), autofocus: true }
                TextField { id: "reg-email", label: "E-posta", value: email(), on_input: move |v| email.set(v), on_enter: move |_| submit.call(()) }
                TextField {
                    id: "reg-password",
                    label: "Şifre",
                    value: password(),
                    on_input: move |v| password.set(v),
                    password: true,
                    // Web: boşken "En az 6 karakter", yazınca güç etiketi; altında 4 parçalı çubuk
                    label_action: password_hint,
                    on_enter: move |_| submit.call(()),
                }
                div { class: "strength-bar", id: "reg-strength-bar",
                    for i in 1..=4usize {
                        div {
                            key: "{i}",
                            class: if i <= level { "strength-seg on" } else { "strength-seg" },
                            style: if i <= level { format!("background: {color};") } else { String::new() },
                        }
                    }
                }
                TextField {
                    id: "reg-confirm",
                    label: "Şifre tekrar",
                    value: confirm(),
                    on_input: move |v| confirm.set(v),
                    password: true,
                    on_enter: move |_| submit.call(()),
                    label_action: mismatch,
                }
                Button { id: "reg-submit", label: "Kayıt ol", variant: ButtonVariant::Primary, loading: busy(), onclick: move |_| submit.call(()) }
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
                span { class: "auth-link", role: "button", id: "back-to-login", onclick: move |_| on_mode.call(Mode::Login), "Giriş sayfasına dön" }
            },
            if let Some(e) = error() { Alert { text: e } }
            if success() { Alert { text: "Bağlantı gönderildi. E-postanı kontrol et.", success: true } }
            div { class: "col gap-4",
                TextField { id: "forgot-email", label: "E-posta", value: email(), on_input: move |v| email.set(v), disabled: success(), on_enter: move |_| submit.call(()), autofocus: true }
                Button { id: "forgot-submit", label: "Sıfırlama bağlantısı gönder", variant: ButtonVariant::Primary, loading: busy(), disabled: success(), onclick: move |_| submit.call(()) }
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
.auth-screen { position: absolute; left: 0; top: 0; right: 0; bottom: 0; display: flex; background: var(--bg); }
.auth-showcase {
  position: relative; flex: 1 1 55%; min-width: 0; overflow: hidden; border-right: 1px solid var(--hairline);
  background: radial-gradient(90% 70% at 20% 10%, rgba(139, 124, 246, 0.35) 0%, rgba(139, 124, 246, 0) 60%),
    radial-gradient(70% 60% at 90% 90%, rgba(236, 112, 166, 0.25) 0%, rgba(236, 112, 166, 0) 60%), var(--bg);
}
.mosaic { position: absolute; left: -15%; right: -15%; top: -10%; bottom: -10%; display: flex; gap: 12px; transform: rotate(-8deg); opacity: 0.55; pointer-events: none; }
.mosaic-col { flex: 1 1 0; min-width: 0; overflow: hidden; }
.mosaic-track { display: flex; flex-direction: column; gap: 12px; animation: k-mosaic-up 60s linear infinite; }
.mosaic-track.reverse { animation-name: k-mosaic-down; }
.mosaic-cover { aspect-ratio: 2 / 3; border-radius: 8px; overflow: hidden; background: var(--surface-2); flex-shrink: 0; }
.mosaic-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
@keyframes k-mosaic-up { from { transform: translateY(0%); } to { transform: translateY(-50%); } }
@keyframes k-mosaic-down { from { transform: translateY(-50%); } to { transform: translateY(0%); } }
.showcase-fade { position: absolute; left: 0; top: 0; right: 0; bottom: 0; pointer-events: none; background: linear-gradient(to top, var(--bg) 0%, rgba(14, 15, 19, 0.75) 35%, rgba(14, 15, 19, 0.2) 100%); }
.showcase-copy { position: absolute; left: 48px; right: 48px; bottom: 48px; display: flex; flex-direction: column; gap: 12px; animation: k-rise-in 400ms ease-out; }
.showcase-title { font-size: 38px; font-weight: 800; line-height: 1.1; letter-spacing: -0.03em; color: var(--text); }
.showcase-text { max-width: 440px; line-height: 1.6; color: var(--text-muted); font-size: 15px; }
.auth-side { flex: 1 1 45%; min-width: 0; display: flex; align-items: center; justify-content: center; padding: 40px 48px; overflow-y: auto; }
.auth-panel { width: 100%; max-width: 380px; }
.auth-form { display: flex; flex-direction: column; animation: k-rise-in var(--motion-base) ease-out; }
.auth-form > .col.gap-4, .auth-form > .auth-alert { margin-top: 0; }
.auth-form > .auth-alert { margin-bottom: 20px; }
.auth-brand { display: flex; align-items: center; gap: 10px; }
.auth-brand-mark { width: 38px; height: 38px; border-radius: 11px; display: flex; align-items: center; justify-content: center; color: #fff; font-size: 18px; background: linear-gradient(135deg, var(--accent) 0%, #EC70A6 100%); box-shadow: 0 6px 18px rgba(139, 124, 246, 0.35); }
.auth-brand-name { font-weight: 700; font-size: 17px; line-height: 1.1; letter-spacing: -0.01em; color: var(--text); }
.auth-brand-sub { font-size: 11.5px; color: var(--text-muted); }
.auth-title { margin: 40px 0 0 0; font-size: 26px; font-weight: 800; letter-spacing: -0.02em; color: var(--text); }
.auth-subtitle { margin: 6px 0 28px 0; font-size: 14.5px; color: var(--text-muted); }
.auth-footer { margin-top: 28px; font-size: 14px; color: var(--text-muted); text-align: center; }
.auth-link { color: var(--accent-soft); font-weight: 600; cursor: pointer; }
.auth-link:hover { text-decoration: underline; }
.auth-link.small { font-size: 12px; font-weight: 500; }
.field-label-hint { font-size: 12px; color: var(--text-faint); }
.field-label-hint.danger { color: var(--danger); }
.strength { font-size: 12px; font-weight: 600; }
.strength-bar { display: flex; gap: 4px; margin-top: -10px; }
.strength-seg { flex: 1 1 0; height: 3px; border-radius: 2px; background: var(--surface-3); }
.auth-alert { display: flex; align-items: center; gap: var(--space-2); padding: 10px 12px; border-radius: var(--radius-m); font-size: 13px; color: var(--danger); background: rgba(239, 107, 115, 0.1); border: 1px solid rgba(239, 107, 115, 0.3); }
.auth-alert.success { color: var(--success); background: rgba(76, 195, 138, 0.1); border-color: rgba(76, 195, 138, 0.3); }
.auth-alert.warn { color: var(--warning); background: rgba(232, 176, 75, 0.1); border-color: rgba(232, 176, 75, 0.3); }
.auth-splash { position: absolute; left: 0; top: 0; right: 0; bottom: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 28px; background: var(--bg); }
.auth-spinner { width: 28px; height: 28px; border-radius: 14px; border: 3px solid var(--surface-3); border-top-color: var(--accent); animation: k-spin 0.8s linear infinite; }
@media (max-width: 899px) { .auth-showcase { display: none; } .auth-side { padding: 40px 24px; } }

.account-page { display: flex; justify-content: center; align-items: flex-start; padding-top: var(--space-6); }
.auth-card { width: 420px; max-width: 100%; display: flex; flex-direction: column; gap: var(--space-5); padding: var(--space-6); border: 1px solid var(--hairline); border-radius: var(--radius-l); background: var(--surface-1); box-shadow: var(--shadow-float); animation: k-rise-in var(--motion-base) ease-out; }
.account-head { align-items: center; }
.admin-pill { color: var(--accent-soft); background: var(--accent-wash); border-color: rgba(139, 124, 246, 0.35); }
.auth-sk-title { height: 28px; width: 60%; border-radius: 6px; }
.auth-sk-line { height: 38px; width: 100%; border-radius: 10px; }
"#;
