//! Sanallaştırılmış medya tablosu: sabit satır yüksekliği, yalnızca görünür satırlar çizilir.
//! Başlığa tıklamak sıralar (yeniden tıklamak yönü çevirir); ↑/↓ seçim, Enter açar.

use std::rc::Rc;

use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;

use super::badge::StatusBadge;
use super::icon::{Icon, IconName};
use super::media::{progress_percent, scroll_to_reveal};
use crate::models::MediaItem;
use crate::state::ui::use_ui;
use crate::theme::tokens::layout::TABLE_ROW_HEIGHT;

const OVERSCAN: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum TableColumn {
    Title,
    Status,
    Progress,
    Score,
    Year,
}

impl TableColumn {
    pub const ALL: [TableColumn; 5] = [Self::Title, Self::Status, Self::Progress, Self::Score, Self::Year];
    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Ad",
            Self::Status => "Durum",
            Self::Progress => "İlerleme",
            Self::Score => "Puan",
            Self::Year => "Yıl",
        }
    }
    fn class(self) -> &'static str {
        match self {
            Self::Title => "col-title",
            Self::Status => "col-status",
            Self::Progress => "col-progress",
            Self::Score => "col-score",
            Self::Year => "col-year",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TableSort {
    pub column: TableColumn,
    pub descending: bool,
}

impl TableSort {
    /// Aynı sütuna tıklamak yönü çevirir; yeni sütun artan başlar (puan ve ilerleme azalan)
    pub fn toggled(self, column: TableColumn) -> Self {
        if self.column == column {
            Self { column, descending: !self.descending }
        } else {
            Self { column, descending: matches!(column, TableColumn::Score | TableColumn::Progress) }
        }
    }
}

pub fn sort_rows(items: &mut [MediaItem], sort: TableSort) {
    match sort.column {
        TableColumn::Title => items.sort_by_key(|a| a.title.to_lowercase()),
        TableColumn::Status => items.sort_by_key(|a| a.status.label()),
        TableColumn::Progress => items.sort_by(|a, b| progress_percent(a).total_cmp(&progress_percent(b))),
        TableColumn::Score => items.sort_by(|a, b| a.score.total_cmp(&b.score)),
        TableColumn::Year => items.sort_by(|a, b| a.year.cmp(&b.year)),
    }
    if sort.descending {
        items.reverse();
    }
}

/// (ilk satır, son satır hariç)
pub fn visible_rows(count: usize, scroll_top: f64, viewport_height: f64) -> (usize, usize) {
    let first = (scroll_top / TABLE_ROW_HEIGHT).floor().max(0.0) as usize;
    let visible = (viewport_height / TABLE_ROW_HEIGHT).ceil() as usize + 1;
    (first.saturating_sub(OVERSCAN).min(count), (first + visible + OVERSCAN).min(count))
}

#[component]
pub fn MediaTable(
    items: Vec<MediaItem>,
    sort: TableSort,
    on_sort: EventHandler<TableSort>,
    selected: Option<i64>,
    on_select: EventHandler<i64>,
    on_open: EventHandler<i64>,
    #[props(default)] on_context: EventHandler<(i64, f64, f64)>,
    #[props(default)] on_rendered: EventHandler<usize>,
) -> Element {
    let mut ui = use_ui();
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut height = use_signal(|| 600.0_f64);
    let mut body = use_signal(|| None::<Rc<MountedData>>);
    // Odaklı öğe DOM'dan kalkınca Blitz klavye olaylarını kaybediyor: odağı kabuğa geri ver
    use_drop(move || {
        ui.register_content(None);
        ui.focus_shell();
    });

    let (first, last) = visible_rows(items.len(), scroll_top(), height());
    let rows = items[first..last].to_vec();
    let rendered = rows.len();
    use_effect(use_reactive!(|rendered| on_rendered.call(rendered)));
    let total = items.len() as f64 * TABLE_ROW_HEIGHT;
    let offset = first as f64 * TABLE_ROW_HEIGHT;
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();

    rsx! {
        div { class: "table", role: "table", aria_rowcount: "{items.len()}",
            div { class: "table-head", role: "row",
                for col in TableColumn::ALL {
                    div {
                        key: "{col:?}",
                        id: "th-{col:?}",
                        role: "columnheader",
                        aria_sort: if sort.column == col { if sort.descending { "descending" } else { "ascending" } } else { "none" },
                        class: format!("th {}{}", col.class(), if sort.column == col { " sorted" } else { "" }),
                        onclick: move |e: MouseEvent| { e.stop_propagation(); on_sort.call(sort.toggled(col)) },
                        span { "{col.label()}" }
                        if sort.column == col {
                            Icon { name: IconName::ChevronDown, class: if sort.descending { "icon-s".to_string() } else { "icon-s flip".to_string() } }
                        }
                    }
                }
            }
            div {
                class: "table-body",
                id: "table-body",
                tabindex: "0",
                onmounted: move |e: MountedEvent| {
                    let el = e.data();
                    body.set(Some(el.clone()));
                    ui.register_content(Some(el));
                },
                onscroll: move |e: ScrollEvent| scroll_top.set(e.scroll_top()),
                onresize: move |e: ResizeEvent| if let Ok(s) = e.get_content_box_size() { height.set(s.height) },
                onkeydown: move |e: KeyboardEvent| {
                    if ids.is_empty() { return; }
                    let pos = selected.and_then(|id| ids.iter().position(|&x| x == id));
                    let delta: isize = match e.key() {
                        Key::Named(NamedKey::ArrowDown) => 1,
                        Key::Named(NamedKey::ArrowUp) => -1,
                        Key::Named(NamedKey::PageDown) => 10,
                        Key::Named(NamedKey::PageUp) => -10,
                        Key::Named(NamedKey::Enter) => {
                            if let Some(id) = selected { e.stop_propagation(); on_open.call(id) }
                            return;
                        }
                        _ => return,
                    };
                    e.prevent_default();
                    e.stop_propagation();
                    let next = pos.map(|p| (p as isize + delta).clamp(0, ids.len() as isize - 1) as usize).unwrap_or(0);
                    on_select.call(ids[next]);
                    if let Some(y) = scroll_to_reveal(next, TABLE_ROW_HEIGHT, scroll_top(), height())
                        && let Some(el) = body()
                    {
                        spawn(async move { let _ = el.scroll(PixelsVector2D::new(0.0, y), ScrollBehavior::Instant).await; });
                        scroll_top.set(y);
                    }
                },
                div { position: "relative", height: "{total}px",
                    div { position: "absolute", left: "0px", right: "0px", top: "{offset}px",
                        for item in rows {
                            TableRow {
                                key: "{item.id}",
                                selected: selected == Some(item.id),
                                item,
                                on_select,
                                on_open,
                                on_context,
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn TableRow(
    item: MediaItem,
    selected: bool,
    on_select: EventHandler<i64>,
    on_open: EventHandler<i64>,
    on_context: EventHandler<(i64, f64, f64)>,
) -> Element {
    let id = item.id;
    let progress = progress_percent(&item);
    rsx! {
        div {
            id: "row-{id}",
            role: "row",
            aria_selected: if selected { "true" } else { "false" },
            class: if selected { "tr selected" } else { "tr" },
            onclick: move |_| on_select.call(id),
            ondoubleclick: move |_| on_open.call(id),
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                on_select.call(id);
                let p = e.client_coordinates();
                on_context.call((id, p.x, p.y));
            },
            div { class: "td col-title",
                span { class: "ellipsis t-strong", "{item.title}" }
                if !item.subtitle.is_empty() {
                    span { class: "ellipsis faint jp td-sub", "{item.subtitle}" }
                }
            }
            div { class: "td col-status", StatusBadge { state: item.status } }
            div { class: "td col-progress",
                div { class: "mini-bar", div { class: "mini-bar-fill", width: "{progress}%" } }
                span { class: "t-meta muted nowrap", "{item.watched}/{item.episodes}" }
            }
            div { class: "td col-score", if item.score > 0.0 { "{item.score:.0}" } else { "—" } }
            div { class: "td col-year muted", "{item.year}" }
        }
    }
}

pub fn css() -> String {
    format!(
        r#"
.table {{ display: flex; flex-direction: column; flex-grow: 1; min-height: 0; margin: 0 var(--space-6) var(--space-4); border: 1px solid var(--hairline); border-radius: var(--radius-l); overflow: hidden; background: var(--surface-1); }}
.table-head {{ position: relative; z-index: 2; display: flex; height: 40px; flex-shrink: 0; border-bottom: 1px solid var(--hairline); background: var(--surface-1); }}
.th {{ display: flex; align-items: center; gap: 4px; padding: 0 var(--space-3); font-size: 11.5px; font-weight: 600; letter-spacing: 0.6px; color: var(--text-faint); cursor: pointer; white-space: nowrap; }}
.th:hover {{ color: var(--text); }}
.th.sorted {{ color: var(--accent-soft); }}
.flip {{ transform: rotate(180deg); }}
.table-body {{ flex-grow: 1; min-height: 0; overflow-y: auto; }}
.table-body:focus {{ outline: none; }}
.tr {{ display: flex; height: {rh}px; align-items: center; border-bottom: 1px solid var(--hairline); cursor: pointer; }}
.tr:hover {{ background: var(--surface-2); }}
.tr.selected {{ background: var(--accent-wash); }}
.table-body:focus .tr.selected {{ box-shadow: inset 3px 0 0 var(--accent); }}
.td {{ padding: 0 var(--space-3); min-width: 0; display: flex; align-items: center; gap: var(--space-2); font-size: 13px; }}
.td-sub {{ font-size: 12px; }}
.col-title {{ flex-grow: 1; flex-basis: 0; min-width: 180px; }}
.col-status {{ width: 130px; flex-shrink: 0; }}
.col-progress {{ width: 170px; flex-shrink: 0; }}
.col-score {{ width: 70px; flex-shrink: 0; justify-content: flex-end; }}
.col-year {{ width: 80px; flex-shrink: 0; justify-content: flex-end; }}
.mini-bar {{ width: 80px; height: 4px; border-radius: 2px; background: var(--surface-3); overflow: hidden; flex-shrink: 0; }}
.mini-bar-fill {{ height: 4px; background: var(--accent); }}
"#,
        rh = TABLE_ROW_HEIGHT
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_toggle() {
        let s = TableSort { column: TableColumn::Title, descending: false };
        assert!(s.toggled(TableColumn::Title).descending);
        assert_eq!(s.toggled(TableColumn::Score), TableSort { column: TableColumn::Score, descending: true });
        assert!(!s.toggled(TableColumn::Year).descending);
    }

    #[test]
    fn rows_window() {
        assert_eq!(visible_rows(10_000, 0.0, 440.0), (0, 11 + 6));
        let (a, b) = visible_rows(10_000, 44.0 * 1000.0, 440.0);
        assert_eq!(a, 1000 - 6);
        assert!(b <= 1000 + 11 + 6);
        assert_eq!(visible_rows(3, 0.0, 440.0), (0, 3));
    }

    #[test]
    fn sorting_rows() {
        let mut items = crate::fixtures::sample_items(40);
        sort_rows(&mut items, TableSort { column: TableColumn::Score, descending: true });
        assert!(items.windows(2).all(|p| p[0].score >= p[1].score));
        sort_rows(&mut items, TableSort { column: TableColumn::Title, descending: false });
        assert!(items.windows(2).all(|p| p[0].title.to_lowercase() <= p[1].title.to_lowercase()));
    }
}
