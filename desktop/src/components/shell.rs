//! Uygulama kabuğu parçaları: kenar çubuğu, gezinme öğesi, üst çubuk ve sayfa başlığı.

use dioxus::prelude::*;

use super::badge::UserAvatar;
use super::button::{IconButton, is_activation_key};
use super::icon::{Icon, IconName};
use super::tooltip::{Tooltip, TooltipPlacement};
use crate::router::{NAV, Route};

#[component]
pub fn NavigationItem(
    route: Route,
    active: bool,
    collapsed: bool,
    on_navigate: EventHandler<Route>,
    #[props(default)] shortcut: Option<usize>,
) -> Element {
    let item = rsx! {
        div {
            id: "nav-{route:?}",
            class: if active { "nav-item active" } else { "nav-item" },
            role: "link",
            aria_current: if active { "page" } else { "false" },
            aria_label: "{route.label()}",
            tabindex: "0",
            onclick: move |e: MouseEvent| { e.stop_propagation(); on_navigate.call(route) },
            onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { e.prevent_default(); e.stop_propagation(); on_navigate.call(route) },
            Icon { name: route.icon(), class: "nav-icon".to_string() }
            if !collapsed {
                span { class: "nav-label grow", "{route.label()}" }
                if let Some(n) = shortcut {
                    span { class: "nav-shortcut", "Alt {n}" }
                }
            }
        }
    };
    if collapsed {
        rsx! { Tooltip { text: route.label(), placement: TooltipPlacement::Right, {item} } }
    } else {
        item
    }
}

#[component]
pub fn Sidebar(
    collapsed: bool,
    active: Route,
    on_navigate: EventHandler<Route>,
    #[props(into)] user_name: String,
    #[props(into)] user_meta: String,
    #[props(default, into)] user_image: String,
    #[props(default)] on_profile: EventHandler<()>,
    /// Alttaki daraltma düğmesi (web `Sidebar.tsx`: kullanıcı kartının altında sürüm + « / »)
    #[props(default)]
    on_toggle_collapsed: EventHandler<()>,
) -> Element {
    let mut n = 0usize;
    rsx! {
        nav { class: if collapsed { "sidebar collapsed" } else { "sidebar" }, id: "sidebar", aria_label: "Ana gezinme",
            div { class: "brand",
                div { class: "brand-mark jp", "記" }
                if !collapsed {
                    div {
                        div { class: "brand-name", "Kiroku" }
                        div { class: "brand-sub", "記録 · ARŞİV" }
                    }
                }
            }
            for section in NAV {
                if !collapsed {
                    div { key: "{section.title}", class: "nav-section t-label", "{crate::utils::text::tr_upper(section.title)}" }
                } else {
                    div { key: "{section.title}", class: "nav-section-rule" }
                }
                for route in section.routes.iter().copied() {
                    {
                        n += 1;
                        let shortcut = (n <= 9).then_some(n);
                        rsx! { NavigationItem { key: "{route:?}", route, active: route == active.nav_root(), collapsed, on_navigate, shortcut } }
                    }
                }
            }
            div { class: "grow" }
            NavigationItem { route: Route::DesignSystem, active: active == Route::DesignSystem, collapsed, on_navigate }
            div { class: "sidebar-footer",
            div {
                class: if active == Route::Account { "profile-chip active" } else { "profile-chip" },
                id: "profile-chip",
                role: "button",
                tabindex: "0",
                aria_label: "Hesap: {user_name}",
                onclick: move |e: MouseEvent| { e.stop_propagation(); on_profile.call(()) },
                onkeydown: move |e: KeyboardEvent| if crate::components::button::is_activation_key(&e) { e.prevent_default(); on_profile.call(()) },
                UserAvatar { name: user_name.clone(), image: user_image.clone() }
                if !collapsed {
                    div { class: "col",
                        div { class: "profile-name ellipsis", "{user_name}" }
                        div { class: "profile-meta ellipsis", "{user_meta}" }
                    }
                }
            }
            div { class: if collapsed { "sidebar-meta collapsed" } else { "sidebar-meta" },
                if !collapsed {
                    span { class: "sidebar-version", id: "app-version", "v{crate::config::APP_VERSION}" }
                }
                IconButton {
                    icon: if collapsed { IconName::ChevronsRight } else { IconName::ChevronsLeft },
                    label: if collapsed { "Menüyü genişlet (Ctrl+B)" } else { "Menüyü daralt (Ctrl+B)" },
                    id: "collapse-button",
                    onclick: move |_| on_toggle_collapsed.call(()),
                }
            }
            }
        }
    }
}

/// Sağ üstteki hesap düğmesi ve menüsü (web `Navbar.tsx`: avatar → kullanıcı adı, e-posta,
/// Profil, Çıkış yap). Yönetici öğeleri (notlardan / açık sekmelerden içe aktarma) ilgili
/// özellikler gelince eklenir (FEATURE_PARITY).
#[component]
pub fn AccountMenu(
    #[props(into)] name: String,
    #[props(into)] email: String,
    #[props(default, into)] image: String,
    #[props(default, into)] status: String,
    on_profile: EventHandler<()>,
    on_logout: EventHandler<()>,
) -> Element {
    let ui = crate::state::ui::use_ui();
    let mut open = use_signal(|| false);
    let mut highlight = use_signal(|| None::<usize>);
    let mut close = move || {
        open.set(false);
        highlight.set(None);
        ui.focus_shell();
    };
    let mut activate = move |n: usize| {
        close();
        if n == 0 { on_profile.call(()) } else { on_logout.call(()) }
    };
    rsx! {
        div { class: "account-menu",
            div {
                class: if open() { "account-button open" } else { "account-button" },
                id: "account-button",
                role: "button",
                tabindex: "0",
                aria_label: "Hesap menüsü",
                aria_expanded: if open() { "true" } else { "false" },
                title: "Hesap menüsü",
                onclick: move |e: MouseEvent| { e.stop_propagation(); if open() { close() } else { open.set(true) } },
                onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { e.prevent_default(); e.stop_propagation(); open.set(true) },
                UserAvatar { name: name.clone(), image: image.clone(), size: 34.0 }
            }
            if open() {
                div { class: "click-catcher", id: "account-catcher", onclick: move |e: MouseEvent| { e.stop_propagation(); close() } }
                div {
                    class: "account-popover",
                    id: "account-menu",
                    role: "menu",
                    tabindex: "-1",
                    onmounted: move |e: MountedEvent| {
                        let el = e.data();
                        spawn(async move { let _ = el.set_focus(true).await; });
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        e.stop_propagation();
                        match e.key() {
                            Key::Named(NamedKey::ArrowDown) => highlight.set(Some(highlight().map_or(0, |h| (h + 1) % 2))),
                            Key::Named(NamedKey::ArrowUp) => highlight.set(Some(highlight().map_or(1, |h| (h + 1) % 2))),
                            Key::Named(NamedKey::Enter) => if let Some(h) = highlight() { activate(h) },
                            Key::Named(NamedKey::Escape) => close(),
                            _ => {}
                        }
                    },
                    div { class: "menu-head",
                        div { class: "account-name ellipsis", id: "account-menu-name", "{name}" }
                        if !email.is_empty() { div { class: "account-email ellipsis", "{email}" } }
                        if !status.is_empty() { div { class: "account-status", "{status}" } }
                    }
                    div { class: "menu-sep" }
                    div {
                        id: "menu-profile",
                        role: "menuitem",
                        class: if highlight() == Some(0) { "menu-item highlighted" } else { "menu-item" },
                        onmouseenter: move |_| highlight.set(Some(0)),
                        onclick: move |e: MouseEvent| { e.stop_propagation(); activate(0) },
                        Icon { name: IconName::User, class: "icon-s".to_string() }
                        span { class: "grow", "Profil" }
                    }
                    div {
                        id: "menu-logout",
                        role: "menuitem",
                        class: if highlight() == Some(1) { "menu-item danger highlighted" } else { "menu-item danger" },
                        onmouseenter: move |_| highlight.set(Some(1)),
                        onclick: move |e: MouseEvent| { e.stop_propagation(); activate(1) },
                        Icon { name: IconName::Logout, class: "icon-s".to_string() }
                        span { class: "grow", "Çıkış yap" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn TopBar(
    route: Route,
    can_back: bool,
    can_forward: bool,
    on_back: EventHandler<()>,
    on_forward: EventHandler<()>,
    /// Arama kutusu (sayfa aramıyorsa boş)
    #[props(default)]
    search: Option<Element>,
    /// Sağ üstteki hesap menüsü
    #[props(default)]
    account: Option<Element>,
) -> Element {
    rsx! {
        header { class: "topbar", id: "topbar",
            div { class: "row gap-1",
                IconButton { icon: IconName::Back, label: "Geri (Alt+←)", disabled: !can_back, id: "nav-back", onclick: move |_| on_back.call(()) }
                IconButton { icon: IconName::Forward, label: "İleri (Alt+→)", disabled: !can_forward, id: "nav-forward", onclick: move |_| on_forward.call(()) }
            }
            // Web gibi yalnızca sayfa başlığı. Geri/ileri düğmeleri tarayıcının düğmelerinin karşılığı.
            div { class: "topbar-title t-title ellipsis", id: "page-title", "{route.label()}" }
            div { class: "grow" }
            if let Some(search) = search {
                {search}
            }
            if let Some(account) = account {
                {account}
            }
        }
    }
}

/// Sayfa içi başlık: kısa açıklama ve sağda eylemler
#[component]
pub fn PageHeader(
    #[props(into)] title: String,
    #[props(default, into)] description: String,
    #[props(default)] actions: Option<Element>,
) -> Element {
    rsx! {
        div { class: "page-header",
            div { class: "grow col gap-1",
                div { class: "t-heading", "{title}" }
                if !description.is_empty() {
                    div { class: "t-meta muted", "{description}" }
                }
            }
            if let Some(actions) = actions {
                div { class: "row gap-2", {actions} }
            }
        }
    }
}

pub const CSS: &str = r#"
.shell { display: flex; flex-direction: row; width: 100vw; height: 100vh; background: var(--bg); }
.shell:focus { outline: none; }
/* Blitz 0.3'te isabet testi kaydırma kabının kırpmasını hesaba katmıyor: yukarı kaymış içerik,
   üstündeki başlıkların tıklamalarını çalabiliyor. Bu yüzden kaydırma kabının çevresindeki her
   sabit parça (kenar çubuğu, üst çubuk, sayfa başlıkları, araç çubukları) z-index ile öne alınır;
   pozitif z-index'li öğeler isabet testinde önce denenir. Ayrıntı: docs/desktop/RENDERER_EVALUATION.md */
.main { flex-grow: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; }

.sidebar {
  width: 232px; flex-shrink: 0; display: flex; flex-direction: column;
  background: var(--surface-1); border-right: 1px solid var(--hairline);
  padding: var(--space-4) var(--space-3); overflow-y: auto; position: relative; z-index: 3;
}
.sidebar.collapsed { width: 72px; overflow: visible; } /* ipuçları sağa taşabilsin */
.brand { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-2) var(--space-4); }
.brand-mark {
  width: 34px; height: 34px; border-radius: var(--radius-m); flex-shrink: 0;
  background: var(--accent-wash); color: var(--accent-soft);
  display: flex; align-items: center; justify-content: center; font-size: 17px; font-weight: 700;
}
.brand-name { font-family: var(--font-display); font-size: 17px; font-weight: 650; letter-spacing: 0.2px; }
.brand-sub { font-size: 11px; color: var(--text-faint); letter-spacing: 1.5px; white-space: nowrap; }
.nav-section { color: var(--text-faint); padding: var(--space-4) var(--space-3) var(--space-2); white-space: nowrap; }
.nav-section-rule { height: 1px; background: var(--hairline); margin: var(--space-3) var(--space-2); }
.nav-item {
  display: flex; align-items: center; gap: var(--space-3); height: 38px;
  padding: 0 var(--space-3); border-radius: var(--radius-m); color: var(--text-muted); cursor: pointer; white-space: nowrap;
}
.nav-item:hover { background: var(--surface-2); color: var(--text); }
.nav-item:focus { outline: 2px solid var(--accent); outline-offset: -2px; }
.nav-item.active { background: var(--accent-wash); color: var(--text); }
.nav-item.active .nav-icon { color: var(--accent-soft); }
.nav-icon { width: 18px; height: 18px; flex-shrink: 0; color: var(--text-faint); }
.nav-label { font-size: 13.5px; font-weight: 500; }
.nav-shortcut { font-size: 10.5px; color: var(--text-faint); display: none; }
.nav-item:hover .nav-shortcut { display: block; }
.sidebar-footer { border-top: 1px solid var(--hairline); padding-top: var(--space-3); margin-top: var(--space-2); display: flex; flex-direction: column; }
.sidebar-meta { display: flex; align-items: center; justify-content: space-between; padding: var(--space-1) var(--space-1) 0 var(--space-2); }
.sidebar-meta.collapsed { justify-content: center; padding: var(--space-1) 0 0 0; }
.sidebar-version { font-size: 11px; color: var(--text-faint); }
.profile-chip { cursor: pointer; }
.profile-chip:hover, .profile-chip.active { background: var(--surface-2); }
.account-menu { position: relative; flex-shrink: 0; }
.account-button { width: 42px; height: 42px; border-radius: 21px; display: flex; align-items: center; justify-content: center; cursor: pointer; }
.account-button:hover, .account-button.open { background: var(--surface-2); }
.account-button:focus { outline: 2px solid var(--accent); outline-offset: -2px; }
/* position: fixed (bağlam menüsü gibi): Blitz'te mutlak konumlu menü, kardeşi olan sabit
   tıklama yakalayıcının altında kalıp tıklama almıyordu */
.account-popover {
  position: fixed; top: 62px; right: 24px; width: 240px; z-index: 60; padding: var(--space-1);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out;
}
.account-popover:focus { outline: none; }
.menu-head { padding: var(--space-2) var(--space-3); display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; }
.account-name { font-size: 14px; font-weight: 600; color: var(--text); }
.account-email { font-size: 12.5px; color: var(--text-muted); }
.account-status { font-size: 11.5px; color: var(--warning); }
.profile-chip { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-m); min-width: 0; }
.profile-name { font-size: 13px; font-weight: 600; }
.profile-meta { font-size: 11.5px; color: var(--text-faint); }

.topbar {
  height: 68px; flex-shrink: 0; display: flex; align-items: center; gap: var(--space-3);
  padding: 0 var(--space-5) 0 var(--space-4); border-bottom: 1px solid var(--hairline);
  position: relative; z-index: 2; background: var(--bg);
}
.topbar-title { min-width: 0; margin-left: var(--space-2); }
.page-header { display: flex; align-items: center; gap: var(--space-4); padding: var(--space-4) var(--space-6) var(--space-2); flex-shrink: 0; position: relative; z-index: 2; background: var(--bg); }
"#;
