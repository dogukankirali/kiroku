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
                        rsx! { NavigationItem { key: "{route:?}", route, active: route == active, collapsed, on_navigate, shortcut } }
                    }
                }
            }
            div { class: "grow" }
            NavigationItem { route: Route::DesignSystem, active: active == Route::DesignSystem, collapsed, on_navigate }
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
    sidebar_collapsed: bool,
    on_toggle_sidebar: EventHandler<()>,
    /// Arama kutusu (sayfa aramıyorsa boş)
    #[props(default)]
    search: Option<Element>,
) -> Element {
    rsx! {
        header { class: "topbar", id: "topbar",
            div { class: "row gap-1",
                IconButton { icon: IconName::Back, label: "Geri (Alt+←)", disabled: !can_back, id: "nav-back", onclick: move |_| on_back.call(()) }
                IconButton { icon: IconName::Forward, label: "İleri (Alt+→)", disabled: !can_forward, id: "nav-forward", onclick: move |_| on_forward.call(()) }
            }
            div { class: "topbar-title",
                div { class: "t-label faint", "{crate::utils::text::tr_upper(route.section())}" }
                div { class: "t-title ellipsis", id: "page-title", "{route.label()}" }
            }
            div { class: "grow" }
            if let Some(search) = search {
                {search}
            }
            IconButton {
                icon: IconName::Collapse,
                label: if sidebar_collapsed { "Kenar çubuğunu aç (Ctrl+B)" } else { "Kenar çubuğunu daralt (Ctrl+B)" },
                active: sidebar_collapsed,
                id: "collapse-button",
                onclick: move |_| on_toggle_sidebar.call(()),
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
.profile-chip { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); margin-top: var(--space-2); border-radius: var(--radius-m); min-width: 0; }
.profile-name { font-size: 13px; font-weight: 600; }
.profile-meta { font-size: 11.5px; color: var(--text-faint); }

.topbar {
  height: 68px; flex-shrink: 0; display: flex; align-items: center; gap: var(--space-3);
  padding: 0 var(--space-5) 0 var(--space-4); border-bottom: 1px solid var(--hairline);
  position: relative; z-index: 2; background: var(--bg);
}
.topbar-title { display: flex; flex-direction: column; min-width: 0; margin-left: var(--space-2); }
.page-header { display: flex; align-items: center; gap: var(--space-4); padding: var(--space-4) var(--space-6) var(--space-2); flex-shrink: 0; position: relative; z-index: 2; background: var(--bg); }
"#;
