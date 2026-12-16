//! Kök bileşen: bağlamları kurar, kabuğu (kenar çubuğu + üst çubuk + sayfa) çizer ve
//! uygulama geneli kısayolları yönetir.
//!
//! Kısayollar: Ctrl+K ya da / arama · Ctrl+B kenar çubuğu · Alt+←/→ geri/ileri ·
//! Alt+1…9 kenar çubuğundaki sayfalar · Esc girdiden çık (modal/menüler kendi Esc'lerini yakalar)

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::api::ApiClient;
use crate::components::notifications::NotificationBell;
use crate::components::{AccountMenu, SearchInput, Sidebar, ToastHost, TopBar};
use crate::config::AppConfig;
use crate::models::User;
use crate::native::credentials::CredentialStore;
use crate::native::paths::AppPaths;
use crate::pages::PageView;
use crate::pages::account::{AuthScreen, AuthSplash};
use crate::pages::design_system::DemoConfig;
use crate::router::{History, Route};
use crate::state::prefs::LocalPrefs;
use crate::state::session::{Auth, AuthState};
use crate::state::ui::{Nav, Ui};
use crate::utils::time::sleep_ms;

/// Tercih dosyasına yazmadan önce beklenen süre (pencere boyutlandırılırken her olayda yazılmasın)
const PREFS_SAVE_DEBOUNCE_MS: u64 = 400;

#[derive(Clone, PartialEq, Props, Default)]
pub struct AppProps {
    /// Gerçek pencerede mi çalışıyor (pencere olayları yalnızca o zaman dinlenir)
    #[props(default)]
    pub native: bool,
    /// `None`: tercihler diske yazılmaz (headless testler)
    #[props(default)]
    pub paths: Option<AppPaths>,
    #[props(default)]
    pub prefs: LocalPrefs,
    /// Başlangıç sayfası; verilmezse son açık sayfa
    #[props(default)]
    pub start: Option<Route>,
    #[props(default)]
    pub demo: DemoConfig,
    #[props(default)]
    pub config: AppConfig,
    /// Oturum anahtarının deposu; `None`: bellek içi (headless testler, diske/OS'a yazılmaz)
    #[props(default)]
    pub store: Option<CredentialStore>,
    /// Yalnızca testler: bu kullanıcıyla giriş yapılmış başlar, saklı oturum sunucuya sorulmaz.
    /// Uygulama (`main.rs`) bunu hiçbir zaman vermez.
    #[props(default)]
    pub signed_in: Option<User>,
}

#[component]
pub fn App(props: AppProps) -> Element {
    let mut ui = use_context_provider(Ui::new);
    use_context_provider(crate::state::sync::SyncRun::new);
    use_context_provider(|| Signal::new(crate::updater::UpdateStatus::default()));
    let initial_prefs = props.prefs.clone();
    let mut prefs = use_context_provider(move || Signal::new(initial_prefs));
    let start = props.start.unwrap_or(props.prefs.last_route);
    let mut nav = use_context_provider(move || Nav { history: Signal::new(History::new(start)) });
    let demo = props.demo.clone();
    use_context_provider(move || demo);
    let config = props.config.clone();
    use_context_provider(move || config);
    let paths = props.paths.clone();
    use_context_provider(move || paths);
    let auth_config = props.config.clone();
    let store = props.store.clone().unwrap_or_else(CredentialStore::memory);
    let auth = use_context_provider(move || Auth::new(ApiClient::new(&auth_config).expect("HTTP istemcisi"), store));
    // Açılışta saklı oturumu geri yükle (yoksa hemen "giriş yapılmadı" olur, ağa gidilmez)
    let restore_auth = auth.clone();
    let test_user = props.signed_in.clone();
    use_hook(move || {
        let auth = restore_auth.clone();
        match test_user {
            Some(user) => auth.state.clone().set(AuthState::SignedIn { user: Box::new(user), offline: false }),
            None => {
                spawn(async move { auth.restore().await });
            }
        }
    });

    // Tercihler değişince (gecikmeli) diske yaz
    let prefs_file: Option<PathBuf> = props.paths.as_ref().map(AppPaths::prefs_file);
    let save_target = prefs_file.clone();
    let mut save_generation = use_signal(|| 0u64);
    use_effect(move || {
        let snapshot = prefs.read().clone();
        let Some(path) = save_target.clone() else { return };
        let generation = *save_generation.peek() + 1;
        save_generation.set(generation);
        spawn(async move {
            sleep_ms(PREFS_SAVE_DEBOUNCE_MS).await;
            if *save_generation.peek() == generation
                && let Err(err) = snapshot.save(&path)
            {
                tracing::warn!(%err, "tercihler kaydedilemedi");
            }
        });
    });

    // Son açık sayfayı hatırla; sayfa değişince aramayı temizle
    use_effect(move || {
        let route = nav.current();
        if route != Route::DesignSystem && prefs.peek().last_route != route {
            prefs.write().last_route = route;
        }
        // Web gibi: arama metni yalnızca Anime sayfasında kutuda kalır (`/anime?q=`)
        if route == Route::Anime {
            let q = ui.anime_query.peek().clone();
            if *ui.search_query.peek() != q {
                ui.search_query.set(q);
            }
        } else {
            if !ui.anime_query.peek().is_empty() {
                ui.anime_query.set(String::new());
            }
            if !ui.search_query.peek().is_empty() {
                ui.search_query.set(String::new());
            }
        }
        // Önceki sayfadaki odaklı öğe kalktı; kısayollar çalışsın diye odağı kabuğa ver
        ui.focus_shell();
    });

    let route = nav.current();
    let p = prefs();
    // Web gibi: giriş yapılmadan kabuk (kenar çubuğu, üst çubuk, sayfalar) gösterilmez
    let gate = match &*auth.state.read() {
        AuthState::Checking => Some(false),
        AuthState::SignedOut => Some(true),
        AuthState::SignedIn { .. } => None,
    };
    // Web `Sidebar.tsx` UserCard: kullanıcı adı ve "Yönetici" / "Kullanıcı"
    let signed_user = auth.user();
    let offline = matches!(&*auth.state.read(), AuthState::SignedIn { offline: true, .. });
    let sidebar_user = match &signed_user {
        Some(user) => (
            user.username.clone(),
            if offline {
                "Çevrimdışı".to_string()
            } else if user.is_admin {
                "Yönetici".to_string()
            } else {
                "Kullanıcı".to_string()
            },
            user.avatar_url.clone(),
        ),
        None => (String::new(), String::new(), String::new()),
    };
    let logout_auth = auth.clone();
    let account = signed_user.as_ref().map(|user| {
        let auth = logout_auth.clone();
        let bell_user = user.username.clone();
        rsx! {
            // Kullanıcı değişince zil sıfırdan kurulsun (eski kullanıcının bildirimleri kalmasın)
            for u in [bell_user] {
                NotificationBell { key: "{u}", on_new: move |fresh: Vec<crate::api::notifications::AppNotification>| crate::native::notify::show_new(&fresh) }
            }
            AccountMenu {
                name: user.username.clone(),
                email: user.email.clone(),
                image: user.avatar_url.clone(),
                status: if offline { "Çevrimdışı: sunucuya ulaşılamadı" } else { "" },
                on_profile: move |_| nav.go(Route::Account),
                on_logout: move |_| {
                    let auth = auth.clone();
                    spawn(async move {
                        auth.logout().await;
                        ui.info("Çıkış yapıldı");
                    });
                },
            }
        }
    });
    let theme_key = use_memo(move || {
        let p = prefs.read();
        (p.reduce_motion, p.theme_mode, p.accent.clone())
    });
    let stylesheet = use_memo(move || {
        let (motion, mode, accent) = theme_key();
        crate::theme::stylesheet(motion, mode, &accent)
    });
    let (can_back, can_forward) = {
        let h = nav.history.read();
        (h.can_go_back(), h.can_go_forward())
    };

    let auth_state = auth.state;
    let onkeydown = move |e: KeyboardEvent| {
        // Giriş ekranında uygulama kısayolları (gezinme, kenar çubuğu, arama) çalışmaz
        if !matches!(*auth_state.peek(), AuthState::SignedIn { .. }) {
            return;
        }
        let m = e.modifiers();
        let ctrl = m.ctrl() || m.meta();
        let alt = m.alt();
        let typing = *ui.text_input_focused.peek();
        match e.key() {
            // Ctrl+K komut paletini açar / kapatır (web `CommandPalette`)
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("k") => {
                e.prevent_default();
                let open = *ui.palette_open.peek();
                ui.palette_open.set(!open);
            }
            Key::Character(c) if c == "/" && !typing && !ctrl => {
                e.prevent_default();
                ui.focus_search();
            }
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("b") => {
                e.prevent_default();
                let collapsed = prefs.peek().sidebar_collapsed;
                prefs.write().sidebar_collapsed = !collapsed;
            }
            Key::Named(NamedKey::ArrowLeft) if alt => {
                e.prevent_default();
                nav.back();
            }
            Key::Named(NamedKey::ArrowRight) if alt => {
                e.prevent_default();
                nav.forward();
            }
            Key::Named(NamedKey::BrowserBack) => {
                nav.back();
            }
            Key::Named(NamedKey::BrowserForward) => {
                nav.forward();
            }
            Key::Character(c) if alt && !ctrl => {
                if let Some(r) = c.parse::<usize>().ok().and_then(Route::by_shortcut) {
                    e.prevent_default();
                    nav.go(r);
                }
            }
            Key::Named(NamedKey::Escape) if typing => ui.focus_shell(),
            _ => {}
        }
    };

    // Üst çubukta her sayfada anime araması (web Navbar `SearchBox`). Tasarım sistemi sayfası
    // örnek kayıtlarını canlı süzer.
    let search = Some(if route == Route::DesignSystem {
        rsx! {
            SearchInput {
                id: "search",
                value: ui.search_query.read().clone(),
                placeholder: "Örnek kayıtlarda ara",
                shortcut: "Ctrl K",
                on_input: move |v| ui.search_query.set(v),
                on_mounted: move |el| ui.register_search(el),
            }
        }
    } else {
        rsx! { crate::pages::search::AnimeSearchBox {} }
    });
    rsx! {
        style { {stylesheet.read().clone()} }
        div {
            class: "shell",
            id: "shell",
            tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                ui.register_shell(el.clone());
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            },
            onkeydown,
            // Odak hiçbir öğede değilken klavye olayları kök <html>'e gider ve kısayollar çalışmaz;
            // bu yüzden metin girdisi dışındaki her tıklamada odak kabuğa (ya da sayfanın ana öğesine) döner.
            onclick: move |_| {
                if !*ui.text_input_focused.peek() {
                    ui.focus_shell();
                }
            },
            if let Some(signed_out) = gate {
                if signed_out { AuthScreen {} } else { AuthSplash {} }
            } else if matches!(route, Route::MangaRead(..)) {
                // Okuyucu kabuksuz, tüm pencereyi kaplar (web'de tam ekran katman)
                div { class: "page-body reader-host", key: "{route:?}", id: "page-reader",
                    PageView { route }
                }
            } else {
            Sidebar {
                collapsed: p.sidebar_collapsed,
                active: route,
                on_navigate: move |r| nav.go(r),
                user_name: sidebar_user.0,
                user_meta: sidebar_user.1,
                user_image: sidebar_user.2,
                on_profile: move |_| nav.go(Route::Account),
                on_toggle_collapsed: move |_| {
                    let collapsed = prefs.peek().sidebar_collapsed;
                    prefs.write().sidebar_collapsed = !collapsed;
                },
            }
            div { class: "main",
                TopBar {
                    route,
                    can_back,
                    can_forward,
                    on_back: move |_| { nav.back(); },
                    on_forward: move |_| { nav.forward(); },
                    search,
                    account,
                }
                div { class: "page-body", key: "{route:?}", id: "page-{route:?}",
                    PageView { route }
                }
            }
            }
            if gate.is_none() {
                crate::state::sync::SyncProgressCard {}
            }
            if gate.is_none() && *ui.palette_open.read() {
                crate::pages::palette::CommandPalette {}
            }
            ToastHost {}
            if props.native {
                crate::native::window::WindowBridge { prefs, nav, prefs_file }
            }
        }
    }
}

pub const CSS: &str = r#"
.reader-host { height: 100%; }
.page-body { flex-grow: 1; display: flex; flex-direction: column; min-height: 0; min-width: 0; animation: k-fade-in var(--motion-base) ease-out; }
"#;
