//! Ayar paneli bileşenleri: başlıklı bölüm, etiket + açıklama + denetim satırı, anahtar.

use dioxus::prelude::*;

use super::button::is_activation_key;

#[component]
pub fn SettingsPanel(#[props(into)] title: String, #[props(default, into)] description: String, children: Element) -> Element {
    rsx! {
        section { class: "settings-panel", aria_label: "{title}",
            div { class: "settings-panel-head",
                div { class: "t-heading", "{title}" }
                if !description.is_empty() {
                    div { class: "t-meta muted", "{description}" }
                }
            }
            div { class: "settings-rows", {children} }
        }
    }
}

#[component]
pub fn SettingsRow(#[props(into)] label: String, #[props(default, into)] description: String, children: Element) -> Element {
    rsx! {
        div { class: "settings-row",
            div { class: "grow col gap-1",
                div { class: "t-strong", "{label}" }
                if !description.is_empty() {
                    div { class: "t-meta faint", "{description}" }
                }
            }
            div { class: "settings-control", {children} }
        }
    }
}

#[component]
pub fn Toggle(
    checked: bool,
    on_change: EventHandler<bool>,
    #[props(into)] label: String,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
) -> Element {
    let class = format!("toggle{}{}", if checked { " on" } else { "" }, if disabled { " disabled" } else { "" });
    rsx! {
        div {
            id,
            class: "{class}",
            role: "switch",
            aria_checked: if checked { "true" } else { "false" },
            aria_label: "{label}",
            tabindex: if disabled { "-1" } else { "0" },
            onclick: move |e: MouseEvent| { e.stop_propagation(); if !disabled { on_change.call(!checked) } },
            onkeydown: move |e: KeyboardEvent| if !disabled && is_activation_key(&e) { e.prevent_default(); e.stop_propagation(); on_change.call(!checked) },
            div { class: "toggle-knob" }
        }
    }
}

pub const CSS: &str = r#"
.settings-panel { background: var(--surface-1); border: 1px solid var(--hairline); border-radius: var(--radius-l); }
.settings-panel-head { padding: var(--space-4) var(--space-5) var(--space-3); display: flex; flex-direction: column; gap: 4px; }
.settings-rows { display: flex; flex-direction: column; }
.settings-row { display: flex; align-items: center; gap: var(--space-5); padding: var(--space-3) var(--space-5); border-top: 1px solid var(--hairline); min-height: 60px; }
.settings-control { flex-shrink: 0; display: flex; align-items: center; gap: var(--space-2); }
.toggle {
  width: 40px; height: 22px; border-radius: 11px; background: var(--surface-3); border: 1px solid var(--hairline);
  position: relative; cursor: pointer; flex-shrink: 0;
  transition: background-color var(--motion-fast) ease-out;
}
.toggle:focus { outline: 2px solid var(--accent); outline-offset: 2px; }
.toggle.on { background: var(--accent); border-color: var(--accent); }
.toggle.disabled { opacity: 0.4; cursor: default; }
.toggle-knob {
  position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 8px; background: var(--text-muted);
  transition: left var(--motion-fast) ease-out;
}
.toggle.on .toggle-knob { left: 20px; background: var(--bg); }
"#;
