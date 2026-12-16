//! Medya bileşenleri: afiş, meta satırı, kart ve sanallaştırılmış kart ızgarası.
//!
//! Izgara yalnızca görünür satırları (+ üstte/altta `OVERSCAN_ROWS`) çizer; binlerce kayıtta da
//! DOM boyutu sabit kalır (Faz 1 ölçümü: 5000 kayıtta 764 düğüm). Kart ölçüleri
//! `theme::tokens::layout` sabitlerinden gelir ve CSS bu sabitlerle üretilir.

use std::rc::Rc;

use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;

use super::badge::StatusBadge;
use crate::models::MediaItem;
use crate::state::ui::use_ui;
use crate::theme::tokens::layout::{CARD_HEIGHT, CARD_WIDTH, GRID_COLUMN_GAP, GRID_ROW_GAP, POSTER_HEIGHT};

pub const ROW_HEIGHT: f64 = CARD_HEIGHT + GRID_ROW_GAP;
pub const OVERSCAN_ROWS: usize = 2;

/// Izgaradaki satırlardan hangilerinin çizileceği.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleWindow {
    pub columns: usize,
    pub first_row: usize,
    /// Dahil değil
    pub last_row: usize,
    pub total_rows: usize,
}

/// İçerik genişliği, kaydırma konumu ve görünür yükseklikten çizilecek satırları hesaplar.
pub fn visible_window(item_count: usize, content_width: f64, scroll_top: f64, viewport_height: f64) -> VisibleWindow {
    let columns = (((content_width + GRID_COLUMN_GAP) / (CARD_WIDTH + GRID_COLUMN_GAP)).floor() as usize).max(1);
    let total_rows = item_count.div_ceil(columns);
    let first = (scroll_top / ROW_HEIGHT).floor().max(0.0) as usize;
    let visible = (viewport_height / ROW_HEIGHT).ceil() as usize + 1;
    let first_row = first.saturating_sub(OVERSCAN_ROWS).min(total_rows);
    let last_row = (first + visible + OVERSCAN_ROWS).min(total_rows);
    VisibleWindow { columns, first_row, last_row, total_rows }
}

/// Seçili satır görünür alanın dışındaysa onu görünür kılacak yeni kaydırma konumu.
pub fn scroll_to_reveal(row: usize, row_height: f64, scroll_top: f64, viewport_height: f64) -> Option<f64> {
    let top = row as f64 * row_height;
    let bottom = top + row_height;
    if top < scroll_top {
        Some(top)
    } else if bottom > scroll_top + viewport_height {
        Some((bottom - viewport_height).max(0.0))
    } else {
        None
    }
}

#[component]
pub fn MediaPoster(
    #[props(into)] src: String,
    #[props(into)] alt: String,
    #[props(default = CARD_WIDTH)] width: f64,
    #[props(default = POSTER_HEIGHT)] height: f64,
    children: Element,
) -> Element {
    rsx! {
        div { class: "poster", width: "{width}px", height: "{height}px",
            if src.is_empty() {
                div { class: "poster-fallback", "{alt.chars().next().unwrap_or('?')}" }
            } else {
                img { src: "{src}", alt: "{alt}", width: "{width}px", height: "{height}px" }
            }
            {children}
        }
    }
}

/// "2019 · TV · 12/24 bölüm" gibi boş parçaları atlayan meta satırı
pub fn metadata_line(parts: &[&str]) -> String {
    parts.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

#[component]
pub fn MediaMetadata(parts: Vec<String>) -> Element {
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    rsx! { div { class: "card-meta", "{metadata_line(&refs)}" } }
}

pub fn progress_percent(item: &MediaItem) -> f64 {
    if item.episodes > 0 { (item.watched as f64 / item.episodes as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 }
}

#[component]
pub fn MediaCard(
    item: MediaItem,
    selected: bool,
    on_open: EventHandler<i64>,
    on_select: EventHandler<i64>,
    on_context: EventHandler<(i64, f64, f64)>,
) -> Element {
    let id = item.id;
    let progress = progress_percent(&item);
    let episodes = format!("{}/{} bölüm", item.watched, item.episodes);
    let meta = vec![item.year.clone(), item.format.clone(), episodes];
    rsx! {
        div {
            id: "card-{id}",
            class: if selected { "card selected" } else { "card" },
            role: "gridcell",
            aria_selected: if selected { "true" } else { "false" },
            aria_label: "{item.title}",
            onclick: move |_| on_select.call(id),
            ondoubleclick: move |_| on_open.call(id),
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                on_select.call(id);
                let p = e.client_coordinates();
                on_context.call((id, p.x, p.y));
            },
            MediaPoster { src: item.poster.clone(), alt: item.title.clone(),
                StatusBadge { state: item.status, overlay: true }
                if item.score > 0.0 {
                    div { class: "poster-score", "{item.score:.0}" }
                }
                if progress > 0.0 {
                    div { class: "progress", div { class: "progress-fill", width: "{progress}%" } }
                }
            }
            div { class: "card-title", "{item.title}" }
            MediaMetadata { parts: meta }
        }
    }
}

/// Sanallaştırılmış kart ızgarası. Kendi kaydırma alanıdır; ←/→/↑/↓ seçimi taşır, Enter açar,
/// Menü tuşu ya da Shift+F10 sağ tık menüsünü açar.
#[component]
pub fn MediaGrid(
    items: Vec<MediaItem>,
    selected: Option<i64>,
    on_select: EventHandler<i64>,
    on_open: EventHandler<i64>,
    on_context: EventHandler<(i64, f64, f64)>,
    #[props(default = true)] virtualize: bool,
    /// Ölçümler için: kaç kart çizildiği
    #[props(default)]
    on_rendered: EventHandler<(usize, usize)>,
) -> Element {
    let mut ui = use_ui();
    let mut size = use_signal(|| (1000.0_f64, 700.0_f64));
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut container = use_signal(|| None::<Rc<MountedData>>);
    // Odaklı öğe DOM'dan kalkınca Blitz klavye olaylarını kaybediyor: odağı kabuğa geri ver
    use_drop(move || {
        ui.register_content(None);
        ui.focus_shell();
    });

    let (width, height) = size();
    let window = visible_window(items.len(), width, scroll_top(), height);
    let (start, end) = if virtualize {
        ((window.first_row * window.columns).min(items.len()), (window.last_row * window.columns).min(items.len()))
    } else {
        (0, items.len())
    };
    let rendered = items[start..end].to_vec();
    let pad_top = if virtualize { window.first_row as f64 * ROW_HEIGHT } else { 0.0 };
    let total_height = (window.total_rows as f64 * ROW_HEIGHT - GRID_ROW_GAP).max(0.0);
    let rendered_count = rendered.len();
    let columns = window.columns;
    use_effect(use_reactive!(|rendered_count, columns| on_rendered.call((rendered_count, columns))));

    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let onkeydown = move |e: KeyboardEvent| {
        if ids.is_empty() {
            return;
        }
        let pos = selected.and_then(|id| ids.iter().position(|&x| x == id));
        let delta: Option<isize> = match e.key() {
            Key::Named(NamedKey::ArrowRight) => Some(1),
            Key::Named(NamedKey::ArrowLeft) => Some(-1),
            Key::Named(NamedKey::ArrowDown) => Some(columns as isize),
            Key::Named(NamedKey::ArrowUp) => Some(-(columns as isize)),
            Key::Named(NamedKey::PageDown) => Some((columns * 3) as isize),
            Key::Named(NamedKey::PageUp) => Some(-((columns * 3) as isize)),
            Key::Named(NamedKey::Home) if e.modifiers().ctrl() => Some(isize::MIN / 2),
            Key::Named(NamedKey::End) if e.modifiers().ctrl() => Some(isize::MAX / 2),
            _ => None,
        };
        if let Some(d) = delta {
            e.prevent_default();
            e.stop_propagation();
            let next = match pos {
                Some(p) => (p as isize).saturating_add(d).clamp(0, ids.len() as isize - 1) as usize,
                None => 0,
            };
            on_select.call(ids[next]);
            if let Some(y) = scroll_to_reveal(next / columns, ROW_HEIGHT, scroll_top(), size().1)
                && let Some(el) = container()
            {
                spawn(async move {
                    let _ = el.scroll(PixelsVector2D::new(0.0, y), ScrollBehavior::Instant).await;
                });
                scroll_top.set(y);
            }
            return;
        }
        let wants_menu = e.key() == Key::Named(NamedKey::ContextMenu) || (e.key() == Key::Named(NamedKey::F10) && e.modifiers().shift());
        if e.key() == Key::Named(NamedKey::Enter) {
            if let Some(id) = selected {
                e.stop_propagation();
                on_open.call(id);
            }
        } else if wants_menu && let Some(p) = pos {
            e.prevent_default();
            e.stop_propagation();
            // Klavyeyle açılan menü seçili kartın yanında belirir (yaklaşık konum; menü pencereye sığdırılır)
            let row = p / columns;
            let col = p % columns;
            let x = 260.0 + col as f64 * (CARD_WIDTH + GRID_COLUMN_GAP) + CARD_WIDTH * 0.6;
            let y = 150.0 + row as f64 * ROW_HEIGHT - scroll_top() + 60.0;
            on_context.call((ids[p], x, y.clamp(80.0, 700.0)));
        }
    };

    rsx! {
        div {
            class: "content media-scroll",
            id: "content",
            role: "grid",
            aria_label: "Kayıtlar",
            tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                container.set(Some(el.clone()));
                ui.register_content(Some(el));
            },
            onscroll: move |e: ScrollEvent| scroll_top.set(e.scroll_top()),
            onresize: move |e: ResizeEvent| {
                if let Ok(s) = e.get_content_box_size() {
                    size.set((s.width, s.height));
                }
            },
            onkeydown,
            div { id: "grid-spacer", position: "relative", height: if virtualize { format!("{total_height}px") } else { "auto".to_string() },
                div {
                    class: "grid",
                    id: "grid",
                    position: if virtualize { "absolute" } else { "static" },
                    top: "{pad_top}px",
                    left: "0px",
                    right: "0px",
                    for item in rendered {
                        MediaCard {
                            key: "{item.id}",
                            selected: selected == Some(item.id),
                            item,
                            on_open: move |id| on_open.call(id),
                            on_select: move |id| on_select.call(id),
                            on_context: move |c| on_context.call(c),
                        }
                    }
                }
            }
        }
    }
}

pub fn css() -> String {
    format!(
        r#"
.content {{ flex-grow: 1; min-height: 0; overflow-y: auto; padding: var(--space-3) var(--space-6) var(--space-6); }}
.content:focus {{ outline: none; }}
.grid {{ display: grid; grid-template-columns: repeat(auto-fill, {cw}px); justify-content: start; row-gap: {rg}px; column-gap: {cg}px; }}
.card {{ width: {cw}px; height: {ch}px; display: flex; flex-direction: column; cursor: pointer; border-radius: var(--radius-m); }}
.poster {{
  border-radius: var(--radius-m); overflow: hidden; position: relative; flex-shrink: 0;
  background: var(--surface-2); border: 1px solid var(--hairline);
}}
.poster img {{ object-fit: cover; display: block; }}
.poster-fallback {{ width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 40px; color: var(--text-faint); font-family: var(--font-jp); }}
.card:hover .poster {{ border-color: var(--text-faint); }}
.card.selected .poster {{ border: 2px solid var(--accent); }}
.media-scroll:focus .card.selected .poster {{ border-color: var(--accent-soft); }}
.poster-score {{
  position: absolute; right: 8px; bottom: 8px; height: 22px; padding: 0 7px; border-radius: 6px;
  background: rgba(14, 15, 19, 0.82); color: var(--warning); font-size: 12px; font-weight: 700; display: flex; align-items: center;
}}
.progress {{ position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: rgba(255, 255, 255, 0.12); }}
.progress-fill {{ height: 3px; background: var(--accent); }}
.card-title {{ margin-top: 9px; font-size: 13.5px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
.card-meta {{ font-size: 12px; color: var(--text-faint); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
"#,
        cw = CARD_WIDTH,
        ch = CARD_HEIGHT,
        rg = GRID_ROW_GAP,
        cg = GRID_COLUMN_GAP,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_covers_viewport_with_overscan() {
        // 1000 kayıt, 5 sütun (5*160 + 4*18 = 872 ≤ 900), görünür 700px
        let w = visible_window(1000, 900.0, 0.0, 700.0);
        assert_eq!(w.columns, 5);
        assert_eq!(w.total_rows, 200);
        assert_eq!(w.first_row, 0);
        assert_eq!(w.last_row, 3 + 1 + OVERSCAN_ROWS);

        let w = visible_window(1000, 900.0, ROW_HEIGHT * 50.0 + 10.0, 700.0);
        assert_eq!(w.first_row, 50 - OVERSCAN_ROWS);
        assert!(w.last_row > 52 && w.last_row <= 50 + 4 + OVERSCAN_ROWS);
    }

    #[test]
    fn window_clamps_at_the_end_and_for_narrow_windows() {
        let w = visible_window(7, 100.0, 99_999.0, 700.0);
        assert_eq!(w.columns, 1);
        assert_eq!(w.total_rows, 7);
        assert!(w.first_row <= w.last_row && w.last_row == 7);
    }

    #[test]
    fn reveal_scrolls_only_when_needed() {
        assert_eq!(scroll_to_reveal(0, 324.0, 0.0, 700.0), None);
        assert_eq!(scroll_to_reveal(5, 324.0, 0.0, 700.0), Some(6.0 * 324.0 - 700.0));
        assert_eq!(scroll_to_reveal(1, 324.0, 1000.0, 700.0), Some(324.0));
    }

    #[test]
    fn metadata_skips_empty_parts() {
        assert_eq!(metadata_line(&["2019", "", " TV ", "12 bölüm"]), "2019 · TV · 12 bölüm");
        assert_eq!(metadata_line(&[]), "");
    }

    #[test]
    fn grid_css_uses_layout_tokens() {
        let css = css();
        assert!(css.contains(&format!("repeat(auto-fill, {}px)", CARD_WIDTH)));
        assert!(css.contains(&format!("height: {}px", CARD_HEIGHT)));
    }
}
