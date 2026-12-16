//! Bildirimler (toast): pencerenin altında, en fazla üç tane, kendiliğinden kaybolur.
//! Hatalar daha uzun kalır ve ekran okuyucuya `alert` olarak bildirilir.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::state::ui::{ToastKind, use_ui};

#[component]
pub fn ToastHost() -> Element {
    let mut ui = use_ui();
    let toasts = ui.toasts.read().clone();
    rsx! {
        div { class: "toast-host", id: "toast-host",
            for t in toasts {
                div {
                    key: "{t.id}",
                    class: match t.kind { ToastKind::Info => "toast", ToastKind::Success => "toast success", ToastKind::Error => "toast error" },
                    role: if t.kind == ToastKind::Error { "alert" } else { "status" },
                    Icon {
                        name: match t.kind { ToastKind::Info => IconName::Info, ToastKind::Success => IconName::Check, ToastKind::Error => IconName::Warning },
                        class: "icon-s toast-icon".to_string(),
                    }
                    span { class: "grow", "{t.text}" }
                    div {
                        class: "toast-close",
                        role: "button",
                        aria_label: "Bildirimi kapat",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); ui.dismiss(t.id) },
                        Icon { name: IconName::Close, class: "icon-s".to_string() }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.toast-host {
  position: fixed; right: 24px; bottom: 24px; z-index: 70; width: 380px;
  display: flex; flex-direction: column; gap: var(--space-2);
  /* Boşken de isabet testinde alt kenarındaki tıklamaları yutuyordu (okuyucu kaydırıcısı) */
  pointer-events: none;
}
.toast-host .toast { pointer-events: auto; }
.toast {
  display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
  border-radius: var(--radius-m); background: var(--surface-3); border: 1px solid var(--hairline); color: var(--text);
  font-size: 13px; box-shadow: var(--shadow-float); animation: k-rise-in var(--motion-base) ease-out;
}
.toast-icon { color: var(--info); }
.toast.success .toast-icon { color: var(--success); }
.toast.error { border-color: rgba(239, 107, 115, 0.5); }
.toast.error .toast-icon { color: var(--danger); }
.toast-close { width: 24px; height: 24px; border-radius: 6px; display: flex; align-items: center; justify-content: center; color: var(--text-faint); cursor: pointer; }
.toast-close:hover { background: var(--hairline); color: var(--text); }
"#;
