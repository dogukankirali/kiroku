//! Puan denetimi: web'deki gibi 0–`max` aralığında kaydırıcı (anime için 0–100, adım 1).
//! Fareyle tıklama/sürükleme, klavyeyle ←/→ (±1), Shift+←/→ (±10), Home/End.

use dioxus::prelude::*;

/// Kaydırıcı izindeki x konumundan değer (yuvarlanmış, sınırlar içinde)
pub fn value_from_x(x: f64, width: f64, max: u32) -> u32 {
    if width <= 0.0 {
        return 0;
    }
    ((x / width).clamp(0.0, 1.0) * max as f64).round() as u32
}

pub fn step_value(value: u32, delta: i64, max: u32) -> u32 {
    (value as i64 + delta).clamp(0, max as i64) as u32
}

#[component]
pub fn RatingControl(
    value: u32,
    on_change: EventHandler<u32>,
    #[props(default = 100)] max: u32,
    #[props(default = 240.0)] width: f64,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
    /// Sağdaki "N / 100" yazısı (formda değer ayrı bir sayı alanında durduğunda gizlenir)
    #[props(default = true)]
    show_value: bool,
) -> Element {
    let mut dragging = use_signal(|| false);
    let percent = if max > 0 { value as f64 / max as f64 * 100.0 } else { 0.0 };
    let label = if value > 0 { format!("{value} / {max}") } else { "Puanlanmadı".to_string() };
    rsx! {
        div { class: if disabled { "rating disabled" } else { "rating" },
            div {
                id,
                class: "rating-track",
                role: "slider",
                aria_label: "Puan",
                aria_valuemin: "0",
                aria_valuemax: "{max}",
                aria_valuenow: "{value}",
                tabindex: if disabled { "-1" } else { "0" },
                width: "{width}px",
                onmousedown: move |e: MouseEvent| {
                    if disabled { return; }
                    e.stop_propagation();
                    dragging.set(true);
                    on_change.call(value_from_x(e.element_coordinates().x, width, max));
                },
                onmousemove: move |e: MouseEvent| {
                    if dragging() && !disabled {
                        on_change.call(value_from_x(e.element_coordinates().x, width, max));
                    }
                },
                onmouseup: move |_| dragging.set(false),
                onmouseleave: move |_| dragging.set(false),
                onkeydown: move |e: KeyboardEvent| {
                    if disabled { return; }
                    let big = if e.modifiers().shift() { 10 } else { 1 };
                    let next = match e.key() {
                        Key::Named(NamedKey::ArrowRight) | Key::Named(NamedKey::ArrowUp) => Some(step_value(value, big, max)),
                        Key::Named(NamedKey::ArrowLeft) | Key::Named(NamedKey::ArrowDown) => Some(step_value(value, -big, max)),
                        Key::Named(NamedKey::Home) => Some(0),
                        Key::Named(NamedKey::End) => Some(max),
                        _ => None,
                    };
                    if let Some(v) = next {
                        e.prevent_default();
                        e.stop_propagation();
                        on_change.call(v);
                    }
                },
                div { class: "rating-rail" }
                div { class: "rating-fill", width: "{percent}%" }
                div { class: "rating-thumb", left: "{percent}%" }
            }
            if show_value {
                span { class: if value > 0 { "rating-value" } else { "rating-value faint" }, "{label}" }
            }
        }
    }
}

pub const CSS: &str = r#"
.rating { display: flex; align-items: center; gap: var(--space-4); }
.rating.disabled { opacity: 0.5; }
.rating-track { position: relative; height: 24px; cursor: pointer; flex-shrink: 0; }
.rating-track:focus { outline: none; }
/* Olaylar her zaman izin kendisine gelsin: koordinatlar ize göre hesaplanır */
.rating-rail, .rating-fill, .rating-thumb { pointer-events: none; }
.rating-rail { position: absolute; left: 0; right: 0; top: 10px; height: 4px; border-radius: 2px; background: var(--surface-3); }
.rating-fill { position: absolute; left: 0; top: 10px; height: 4px; border-radius: 2px; background: var(--accent); }
.rating-thumb {
  position: absolute; top: 4px; width: 16px; height: 16px; margin-left: -8px; border-radius: 8px;
  background: var(--text); border: 3px solid var(--accent);
}
.rating-track:focus .rating-thumb { border-color: var(--accent-soft); width: 18px; height: 18px; top: 3px; margin-left: -9px; }
.rating-value { min-width: 72px; font-size: 13px; font-weight: 600; white-space: nowrap; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_mapping() {
        assert_eq!(value_from_x(0.0, 200.0, 100), 0);
        assert_eq!(value_from_x(100.0, 200.0, 100), 50);
        assert_eq!(value_from_x(500.0, 200.0, 100), 100);
        assert_eq!(value_from_x(-3.0, 200.0, 100), 0);
        assert_eq!(value_from_x(10.0, 0.0, 100), 0);
        assert_eq!(step_value(95, 10, 100), 100);
        assert_eq!(step_value(3, -10, 100), 0);
    }
}
