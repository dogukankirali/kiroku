//! Filtre çipleri ve filtre paneli.

use dioxus::prelude::*;

use super::button::is_activation_key;
use super::icon::{Icon, IconName};

#[component]
pub fn FilterChip(
    #[props(into)] label: String,
    selected: bool,
    on_toggle: EventHandler<()>,
    /// Kayıt sayısı (isteğe bağlı)
    #[props(default)]
    count: Option<usize>,
    #[props(default, into)] id: Option<String>,
    #[props(default)] disabled: bool,
) -> Element {
    let class = format!("chip{}{}", if selected { " on" } else { "" }, if disabled { " disabled" } else { "" });
    rsx! {
        div {
            id,
            class: "{class}",
            role: "checkbox",
            aria_checked: if selected { "true" } else { "false" },
            tabindex: if disabled { "-1" } else { "0" },
            onclick: move |e: MouseEvent| { e.stop_propagation(); if !disabled { on_toggle.call(()) } },
            onkeydown: move |e: KeyboardEvent| if !disabled && is_activation_key(&e) { e.prevent_default(); e.stop_propagation(); on_toggle.call(()) },
            if selected {
                Icon { name: IconName::Check, class: "icon-s".to_string() }
            }
            span { "{label}" }
            if let Some(n) = count {
                span { class: "chip-count", "{n}" }
            }
        }
    }
}

/// Başlıklı filtre grubu kutusu; içine çipler, açılır menüler ya da alanlar konur.
#[component]
pub fn FilterPanel(
    #[props(into)] title: String,
    /// Etkin filtre sayısı; sıfırdan büyükse "Temizle" görünür
    active_count: usize,
    on_clear: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        section { class: "filter-panel", aria_label: "{title}",
            div { class: "filter-panel-head",
                Icon { name: IconName::Filter, class: "icon-s faint".to_string() }
                span { class: "t-label faint", "{crate::utils::text::tr_upper(&title)}" }
                if active_count > 0 {
                    span { class: "chip-count", "{active_count}" }
                    div { class: "grow" }
                    div { class: "link-button", role: "button", tabindex: "0", id: "filter-clear",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); on_clear.call(()) },
                        onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { on_clear.call(()) },
                        "Temizle"
                    }
                }
            }
            div { class: "filter-panel-body", {children} }
        }
    }
}

pub const CSS: &str = r#"
.chip {
  white-space: nowrap; flex-shrink: 0; height: 28px; display: flex; align-items: center; gap: 6px;
  padding: 0 var(--space-3); border-radius: 14px; cursor: pointer;
  border: 1px solid var(--hairline); color: var(--text-muted); font-size: 12.5px;
}
.chip:hover { color: var(--text); border-color: var(--text-faint); }
.chip:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
.chip.on { background: var(--accent-wash); border-color: var(--accent); color: var(--text); }
.chip.disabled { opacity: 0.4; cursor: default; }
.chip-count { font-size: 11px; color: var(--text-faint); background: var(--surface-3); border-radius: 8px; padding: 0 6px; }
.filter-panel { border: 1px solid var(--hairline); border-radius: var(--radius-l); background: var(--surface-1); padding: var(--space-3) var(--space-4) var(--space-4); }
.filter-panel-head { display: flex; align-items: center; gap: var(--space-2); height: 28px; }
.filter-panel-body { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-2); }
.link-button { color: var(--accent-soft); font-size: 12.5px; cursor: pointer; padding: 2px 6px; border-radius: 6px; }
.link-button:hover { background: var(--accent-wash); }
.link-button:focus { outline: 2px solid var(--accent); }
"#;
