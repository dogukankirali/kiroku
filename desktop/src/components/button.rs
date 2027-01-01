//! Düğmeler. Yerel `<button>` yerine `role="button"` + `tabindex` taşıyan div kullanılır:
//! görünüm tamamen bizim CSS'imizde kalır, Enter/Space ile tetiklenir, AccessKit'e düğme
//! olarak bildirilir.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ButtonVariant {
    #[default]
    Secondary,
    Primary,
    Ghost,
    Danger,
}

impl ButtonVariant {
    fn class(self) -> &'static str {
        match self {
            Self::Secondary => "",
            Self::Primary => " primary",
            Self::Ghost => " ghost",
            Self::Danger => " danger",
        }
    }
}

/// Enter ya da Space'e basıldıysa `true` (klavyeyle tetikleme için)
pub fn is_activation_key(e: &KeyboardEvent) -> bool {
    matches!(e.key(), Key::Named(NamedKey::Enter)) || matches!(e.key(), Key::Character(ref c) if c == " ")
}

#[component]
pub fn Button(
    #[props(into)] label: String,
    #[props(default)] variant: ButtonVariant,
    #[props(default)] icon: Option<IconName>,
    #[props(default)] disabled: bool,
    #[props(default)] loading: bool,
    #[props(default, into)] id: Option<String>,
    #[props(default)] onclick: EventHandler<()>,
) -> Element {
    let inert = disabled || loading;
    let class = format!("button{}{}{}", variant.class(), if disabled { " disabled" } else { "" }, if loading { " loading" } else { "" });
    rsx! {
        div {
            id,
            class: "{class}",
            role: "button",
            tabindex: if inert { "-1" } else { "0" },
            aria_disabled: if inert { "true" } else { "false" },
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                if !inert {
                    onclick.call(());
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                if !inert && is_activation_key(&e) {
                    e.prevent_default();
                    e.stop_propagation();
                    onclick.call(());
                }
            },
            if loading {
                span { class: "spinner" }
            } else if let Some(icon) = icon {
                Icon { name: icon, class: "icon-s".to_string() }
            }
            span { class: "nowrap", "{label}" }
        }
    }
}

#[component]
pub fn IconButton(
    icon: IconName,
    /// Ekran okuyucu ve ipucu için zorunlu ad
    #[props(into)]
    label: String,
    #[props(default)] active: bool,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
    #[props(default)] onclick: EventHandler<()>,
) -> Element {
    let class = format!("icon-button{}{}", if active { " active" } else { "" }, if disabled { " disabled" } else { "" });
    rsx! {
        div {
            id,
            class: "{class}",
            role: "button",
            title: "{label}",
            aria_label: "{label}",
            tabindex: if disabled { "-1" } else { "0" },
            aria_disabled: if disabled { "true" } else { "false" },
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                if !disabled {
                    onclick.call(());
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                if !disabled && is_activation_key(&e) {
                    e.prevent_default();
                    e.stop_propagation();
                    onclick.call(());
                }
            },
            Icon { name: icon }
        }
    }
}

pub const CSS: &str = r#"
.button {
  height: 36px; padding: 0 var(--space-4); border-radius: var(--radius-m); display: flex; align-items: center; gap: var(--space-2);
  font-size: 13px; font-weight: 600; cursor: pointer; border: 1px solid var(--hairline); background: var(--surface-2); color: var(--text);
  flex-shrink: 0;
}
.button:hover { background: var(--surface-3); }
.button:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
.button:active { background: var(--hairline); }
.button.primary { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
.button.primary:hover { background: var(--accent-soft); border-color: var(--accent-soft); }
.button.ghost { background: transparent; border-color: transparent; color: var(--text-muted); }
.button.ghost:hover { background: var(--surface-2); color: var(--text); }
.button.danger { background: transparent; border-color: var(--danger); color: var(--danger); }
.button.danger:hover { background: rgba(239, 107, 115, 0.12); }
.button.disabled, .button.loading { opacity: 0.5; cursor: default; }
.button.disabled:hover { background: var(--surface-2); }
.spinner {
  width: 14px; height: 14px; border-radius: 7px; border: 2px solid var(--text-faint); border-top-color: var(--text);
  animation: k-spin 0.8s linear infinite;
}
@keyframes k-spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

.icon-button {
  width: 36px; height: 36px; border-radius: var(--radius-m); display: flex; align-items: center; justify-content: center;
  color: var(--text-muted); cursor: pointer; border: 1px solid transparent; background: transparent; flex-shrink: 0;
}
.icon-button:hover { background: var(--surface-2); color: var(--text); }
.icon-button:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
.icon-button.active { background: var(--accent-wash); color: var(--accent-soft); }
.icon-button.disabled { opacity: 0.4; cursor: default; }
.icon-button.disabled:hover { background: transparent; color: var(--text-muted); }
"#;
