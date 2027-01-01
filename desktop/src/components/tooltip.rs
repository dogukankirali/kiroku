//! İpucu: üzerine gelince (ya da klavyeyle odaklanınca) kısa açıklama. Saf CSS ile
//! (`:hover` / `:focus-within`); zamanlayıcı ya da durum gerektirmez.

use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TooltipPlacement {
    #[default]
    Bottom,
    Top,
    Right,
}

#[component]
pub fn Tooltip(#[props(into)] text: String, #[props(default)] placement: TooltipPlacement, children: Element) -> Element {
    let class = match placement {
        TooltipPlacement::Bottom => "tooltip bottom",
        TooltipPlacement::Top => "tooltip top",
        TooltipPlacement::Right => "tooltip right",
    };
    rsx! {
        div { class: "tooltip-host",
            {children}
            div { class: "{class}", role: "tooltip", "{text}" }
        }
    }
}

pub const CSS: &str = r#"
.tooltip-host { position: relative; display: flex; flex-shrink: 0; }
.tooltip {
  display: none; position: absolute; z-index: 80; white-space: nowrap;
  padding: 5px 9px; border-radius: var(--radius-s); background: var(--surface-3); border: 1px solid var(--hairline);
  color: var(--text); font-size: 12px; box-shadow: var(--shadow-float);
}
.tooltip.bottom { top: 100%; left: 0; margin-top: 6px; }
.tooltip.top { bottom: 100%; left: 0; margin-bottom: 6px; }
.tooltip.right { left: 100%; top: 4px; margin-left: 8px; }
.tooltip-host:hover .tooltip, .tooltip-host:focus-within .tooltip { display: block; animation: k-fade-in var(--motion-fast) ease-out; }
"#;
