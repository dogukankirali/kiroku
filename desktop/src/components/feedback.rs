//! Yükleniyor, boş ve hata durumları. Her sayfa bu üçünden birini ya da içeriği gösterir;
//! "sessiz boş ekran" yok.

use dioxus::prelude::*;

use super::button::{Button, ButtonVariant};
use super::icon::{Icon, IconName};

/// Kart ızgarası yüklenirken gösterilen iskelet (gerçek kart ölçüsünde, kayma olmaz)
#[component]
pub fn CardSkeleton(#[props(default = 12)] count: usize) -> Element {
    rsx! {
        div { class: "grid", aria_busy: "true",
            for i in 0..count {
                div { key: "{i}", class: "card",
                    div { class: "skeleton poster-skeleton" }
                    div { class: "skeleton line", width: "80%" }
                    div { class: "skeleton line short" }
                }
            }
        }
    }
}

/// Satır iskeleti (tablolar ve listeler)
#[component]
pub fn RowSkeleton(#[props(default = 6)] rows: usize) -> Element {
    rsx! {
        div { class: "col gap-2", aria_busy: "true",
            for i in 0..rows {
                div { key: "{i}", class: "skeleton row-skeleton" }
            }
        }
    }
}

#[component]
pub fn EmptyState(
    icon: IconName,
    #[props(into)] title: String,
    #[props(into)] message: String,
    #[props(default, into)] action_label: String,
    #[props(default)] on_action: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "state-box", role: "status",
            div { class: "state-icon", Icon { name: icon, class: "icon-l".to_string() } }
            div { class: "t-heading", "{title}" }
            div { class: "state-message muted", "{message}" }
            if !action_label.is_empty() {
                Button { label: action_label, variant: ButtonVariant::Secondary, onclick: move |_| on_action.call(()) }
            }
        }
    }
}

#[component]
pub fn ErrorState(
    #[props(into)] title: String,
    #[props(into)] message: String,
    #[props(default)] on_retry: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        div { class: "state-box error", role: "alert",
            div { class: "state-icon", Icon { name: IconName::Warning, class: "icon-l".to_string() } }
            div { class: "t-heading", "{title}" }
            div { class: "state-message muted", "{message}" }
            if let Some(retry) = on_retry {
                Button { label: "Tekrar dene", variant: ButtonVariant::Secondary, onclick: move |_| retry.call(()) }
            }
        }
    }
}

pub const CSS: &str = r#"
.skeleton { background: var(--surface-2); border-radius: var(--radius-s); animation: k-shimmer 0.9s ease-in-out infinite alternate; }
.poster-skeleton { width: 160px; height: 240px; border-radius: var(--radius-m); }
.skeleton.line { height: 12px; margin-top: 12px; }
.skeleton.line.short { width: 45%; margin-top: 8px; }
.row-skeleton { height: 44px; }

.state-box {
  display: flex; flex-direction: column; align-items: center; gap: var(--space-3); text-align: center;
  padding: 72px var(--space-5); max-width: 520px; margin-left: auto; margin-right: auto;
  animation: k-fade-in var(--motion-base) ease-out;
}
.state-icon {
  width: 52px; height: 52px; border-radius: 26px; background: var(--surface-2); color: var(--text-faint);
  display: flex; align-items: center; justify-content: center;
}
.state-box.error .state-icon { color: var(--danger); background: rgba(239, 107, 115, 0.12); }
.state-message { font-size: 13.5px; line-height: 1.5; }
"#;
