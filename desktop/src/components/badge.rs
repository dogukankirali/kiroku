//! Durum rozeti, kullanıcı avatarı ve istatistik kartı.

use dioxus::prelude::*;

use crate::models::WatchState;

#[component]
pub fn StatusBadge(state: WatchState, #[props(default)] overlay: bool) -> Element {
    let class = format!("badge {}{}", state.class(), if overlay { " on-poster" } else { "" });
    rsx! { div { class: "{class}", "{state.label()}" } }
}

/// Avatar: görsel varsa onu, yoksa adın baş harfini gösterir.
#[component]
pub fn UserAvatar(#[props(into)] name: String, #[props(default, into)] image: String, #[props(default = 32.0)] size: f64) -> Element {
    let initial = name.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_else(|| "?".into());
    let radius = size / 2.0;
    let font = (size * 0.42).round();
    rsx! {
        div {
            class: "avatar",
            role: "img",
            aria_label: "{name}",
            width: "{size}px",
            height: "{size}px",
            border_radius: "{radius}px",
            font_size: "{font}px",
            if image.is_empty() {
                "{initial}"
            } else {
                img { src: "{image}", width: "{size}px", height: "{size}px", alt: "" }
            }
        }
    }
}

#[component]
pub fn StatCard(
    #[props(into)] label: String,
    #[props(into)] value: String,
    #[props(default, into)] detail: String,
    /// 0–1 arası doluluk çubuğu (isteğe bağlı)
    #[props(default)]
    progress: Option<f64>,
) -> Element {
    rsx! {
        div { class: "stat-card",
            div { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" }
            div { class: "t-number", "{value}" }
            if !detail.is_empty() {
                div { class: "t-meta muted", "{detail}" }
            }
            if let Some(p) = progress {
                div { class: "stat-bar", div { class: "stat-bar-fill", width: format!("{:.1}%", p.clamp(0.0, 1.0) * 100.0) } }
            }
        }
    }
}

pub const CSS: &str = r#"
.badge {
  display: flex; align-items: center; height: 22px; padding: 0 8px; border-radius: 11px; white-space: nowrap;
  font-size: 11.5px; font-weight: 600; background: var(--surface-3); flex-shrink: 0;
}
.badge.on-poster { position: absolute; left: 8px; top: 8px; background: rgba(14, 15, 19, 0.8); height: 20px; padding: 0 7px; font-size: 11px; }
.status-watching { color: var(--info); }
.status-completed { color: var(--success); }
.status-planning { color: var(--accent-soft); }
.status-paused { color: var(--warning); }
.status-dropped { color: var(--danger); }

.avatar {
  flex-shrink: 0; overflow: hidden; background: var(--surface-3); color: var(--accent-soft);
  display: flex; align-items: center; justify-content: center; font-weight: 650;
}
.avatar img { object-fit: cover; display: block; }

.stat-card {
  display: flex; flex-direction: column; gap: 6px; padding: var(--space-4); min-width: 0;
  background: var(--surface-1); border: 1px solid var(--hairline); border-radius: var(--radius-l);
}
.stat-bar { height: 4px; border-radius: 2px; background: var(--surface-3); margin-top: 6px; overflow: hidden; }
.stat-bar-fill { height: 4px; background: var(--accent); }
"#;
