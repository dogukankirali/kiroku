//! Metin girdileri. Blitz 0.3 `placeholder` özniteliğini çizmediği için yer tutucu metni
//! girdinin arkasına konan ayrı bir öğedir (girdi boşken görünür).

use std::rc::Rc;

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::state::ui::use_ui;

#[component]
pub fn SearchInput(
    value: String,
    #[props(into)] placeholder: String,
    on_input: EventHandler<String>,
    /// Kısayol ipucu (ör. "Ctrl K"); boşsa gösterilmez
    #[props(default, into)]
    shortcut: String,
    #[props(default, into)] id: Option<String>,
    #[props(default)] on_mounted: EventHandler<Rc<MountedData>>,
    #[props(default)] width: Option<f64>,
) -> Element {
    let mut ui = use_ui();
    let style = width.map(|w| format!("width: {w}px;")).unwrap_or_default();
    let empty = value.is_empty();
    rsx! {
        label { class: "search", style: "{style}",
            Icon { name: IconName::Search, class: "icon-s".to_string() }
            div { class: "field-wrap",
                if empty {
                    span { class: "field-placeholder", aria_hidden: "true", "{placeholder}" }
                }
                input {
                    id,
                    class: "field-input",
                    r#type: "text",
                    aria_label: "{placeholder}",
                    value: "{value}",
                    onmounted: move |e: MountedEvent| on_mounted.call(e.data()),
                    oninput: move |e: FormEvent| on_input.call(e.value()),
                    onfocus: move |_| ui.text_input_focused.set(true),
                    onblur: move |_| ui.text_input_focused.set(false),
                    onkeydown: move |e: KeyboardEvent| {
                        // Esc önce metni temizler, ikinci Esc odağı kabuğa bırakır (kabuk yakalar)
                        if e.key() == Key::Named(NamedKey::Escape) && !empty {
                            e.stop_propagation();
                            on_input.call(String::new());
                        }
                    },
                }
            }
            if !empty {
                div {
                    class: "search-clear",
                    role: "button",
                    aria_label: "Aramayı temizle",
                    onclick: move |e: MouseEvent| { e.stop_propagation(); on_input.call(String::new()) },
                    Icon { name: IconName::Close, class: "icon-s".to_string() }
                }
            } else if !shortcut.is_empty() {
                span { class: "kbd", "{shortcut}" }
            }
        }
    }
}

#[component]
pub fn TextField(
    #[props(into)] label: String,
    value: String,
    on_input: EventHandler<String>,
    #[props(default, into)] placeholder: String,
    /// Doğrulama hatası; varsa alan kırmızı çerçeveyle ve altında mesajla gösterilir
    #[props(default)]
    error: Option<String>,
    #[props(default, into)] hint: String,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
) -> Element {
    let mut ui = use_ui();
    let class = format!("textfield{}{}", if error.is_some() { " invalid" } else { "" }, if disabled { " disabled" } else { "" });
    let empty = value.is_empty();
    rsx! {
        label { class: "{class}",
            span { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" }
            div { class: "textfield-box",
                div { class: "field-wrap",
                    if empty && !placeholder.is_empty() {
                        span { class: "field-placeholder", aria_hidden: "true", "{placeholder}" }
                    }
                    input {
                        id,
                        class: "field-input",
                        r#type: "text",
                        aria_label: "{label}",
                        disabled,
                        value: "{value}",
                        oninput: move |e: FormEvent| on_input.call(e.value()),
                        onfocus: move |_| ui.text_input_focused.set(true),
                        onblur: move |_| ui.text_input_focused.set(false),
                    }
                }
            }
            if let Some(err) = error {
                span { class: "field-error", role: "alert", "{err}" }
            } else if !hint.is_empty() {
                span { class: "field-hint", "{hint}" }
            }
        }
    }
}

pub const CSS: &str = r#"
.search {
  width: 320px; height: 38px; display: flex; align-items: center; gap: var(--space-2); flex-shrink: 1; min-width: 160px;
  padding: 0 var(--space-3); background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  color: var(--text-faint);
}
.search:hover { border-color: var(--text-faint); }
.search:focus-within { border-color: var(--accent); color: var(--text-muted); }
.field-wrap { position: relative; flex-grow: 1; min-width: 0; height: 30px; display: flex; align-items: center; }
.field-placeholder {
  position: absolute; left: 1px; top: 0; height: 30px; display: flex; align-items: center;
  color: var(--text-faint); font-size: 13.5px; white-space: nowrap; overflow: hidden; pointer-events: none;
}
.field-input {
  position: relative; width: 100%; height: 30px; border: none; outline: none; background: transparent;
  color: var(--text); font-family: var(--font-ui); font-size: 13.5px; padding: 0;
}
.search-clear { width: 22px; height: 22px; border-radius: 11px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-faint); }
.search-clear:hover { background: var(--surface-3); color: var(--text); }
.kbd { white-space: nowrap; font-size: 11px; color: var(--text-faint); border: 1px solid var(--hairline); border-radius: 5px; padding: 1px 6px; }

.textfield { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.textfield-box {
  height: 38px; display: flex; align-items: center; padding: 0 var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
}
.textfield-box:hover { border-color: var(--text-faint); }
.textfield:focus-within .textfield-box { border-color: var(--accent); }
.textfield.invalid .textfield-box { border-color: var(--danger); }
.textfield.disabled { opacity: 0.5; }
.field-error { font-size: 12px; color: var(--danger); }
.field-hint { font-size: 12px; color: var(--text-faint); }
"#;
