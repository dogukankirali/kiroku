//! Sürükle-bırak ile sıralanabilir liste (ör. Watchlist sırası).
//!
//! Blitz'te HTML5 sürükle-bırak (`draggable`) uygulama içinde yok; bu yüzden fare olaylarıyla
//! yapılır: satır tutulur, imleç dikey kaydıkça hedef sıra hesaplanır, bırakınca `on_reorder`
//! çağrılır. Klavye karşılığı: satır seçiliyken Alt+↑ / Alt+↓.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::state::ui::use_ui;

pub const SORTABLE_ROW_HEIGHT: f64 = 52.0;
/// Bu kadar piksel kaymadan sürükleme başlamaz (tıklamayla karışmasın)
const DRAG_THRESHOLD: f64 = 4.0;

#[derive(Clone, PartialEq, Debug)]
pub struct SortableItem {
    pub id: i64,
    pub title: String,
    pub meta: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Drag {
    from: usize,
    start_y: f64,
    current_y: f64,
    /// Satır yüksekliği + satırlar arası boşluk
    pitch: f64,
}

impl Drag {
    fn active(&self) -> bool {
        (self.current_y - self.start_y).abs() >= DRAG_THRESHOLD
    }
    fn target(&self, len: usize) -> usize {
        let shift = ((self.current_y - self.start_y) / self.pitch).round() as isize;
        (self.from as isize + shift).clamp(0, len.saturating_sub(1) as isize) as usize
    }
}

#[component]
pub fn SortableList(
    items: Vec<SortableItem>,
    on_reorder: EventHandler<(usize, usize)>,
    #[props(default, into)] id: Option<String>,
    /// Hazır satır içerikleri (`items` ile aynı sırada). Verilirse varsayılan başlık/alt satır
    /// yerine bunlar çizilir; satırın içindeki düğmeler `mousedown`'ı durdurmalıdır.
    #[props(default)]
    rows: Option<Vec<Element>>,
    #[props(default = SORTABLE_ROW_HEIGHT)] row_height: f64,
    #[props(default)] gap: f64,
) -> Element {
    let pitch = row_height + gap;
    let custom = rows.is_some();
    let mut rows = rows.unwrap_or_default().into_iter();
    let ui = use_ui();
    // Odaklı öğe DOM'dan kalkınca Blitz klavye olaylarını kaybediyor: odağı kabuğa geri ver
    use_drop(move || ui.focus_shell());
    let mut drag = use_signal(|| None::<Drag>);
    let mut focus_index = use_signal(|| None::<usize>);
    // Satıra basmak (mousedown varsayılanı engellendiği için) listeyi odaklamaz: bırakınca
    // liste elle odaklanır ki ↑/↓ ve Alt+↑/↓ hemen çalışsın
    let mut list_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let len = items.len();
    let current = drag();
    let target = current.filter(|d| d.active()).map(|d| d.target(len));

    let mut finish = move || {
        if let Some(d) = drag() {
            if d.active() {
                let to = d.target(len);
                if to != d.from {
                    on_reorder.call((d.from, to));
                }
                focus_index.set(Some(to));
            } else {
                focus_index.set(Some(d.from));
            }
            if let Some(el) = list_el.peek().clone() {
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            }
        }
        drag.set(None);
    };

    rsx! {
        div {
            id,
            class: format!("sortable{}{}", if custom { " custom" } else { "" }, if current.is_some_and(|d| d.active()) { " dragging" } else { "" }),
            gap: if custom { format!("{gap}px") } else { String::new() },
            role: "list",
            tabindex: "0",
            onmounted: move |e: MountedEvent| list_el.set(Some(e.data())),
            onmousemove: move |e: MouseEvent| {
                if let Some(mut d) = drag() {
                    d.current_y = e.client_coordinates().y;
                    drag.set(Some(d));
                }
            },
            onmouseup: move |_| finish(),
            onmouseleave: move |_| finish(),
            onkeydown: move |e: KeyboardEvent| {
                let Some(i) = focus_index() else {
                    if matches!(e.key(), Key::Named(NamedKey::ArrowDown)) && len > 0 { focus_index.set(Some(0)) }
                    return;
                };
                let alt = e.modifiers().alt();
                match e.key() {
                    Key::Named(NamedKey::ArrowDown) if alt && i + 1 < len => { e.stop_propagation(); on_reorder.call((i, i + 1)); focus_index.set(Some(i + 1)) }
                    Key::Named(NamedKey::ArrowUp) if alt && i > 0 => { e.stop_propagation(); on_reorder.call((i, i - 1)); focus_index.set(Some(i - 1)) }
                    Key::Named(NamedKey::ArrowDown) if !alt => { e.stop_propagation(); focus_index.set(Some((i + 1).min(len.saturating_sub(1)))) }
                    Key::Named(NamedKey::ArrowUp) if !alt => { e.stop_propagation(); focus_index.set(Some(i.saturating_sub(1))) }
                    _ => {}
                }
            },
            for (i, item) in items.into_iter().enumerate() {
                {
                    let is_dragged = current.is_some_and(|d| d.from == i && d.active());
                    let shift = match (current, target) {
                        (Some(d), Some(t)) if d.from != i => {
                            if d.from < i && i <= t { -pitch } else if t <= i && i < d.from { pitch } else { 0.0 }
                        }
                        _ => 0.0,
                    };
                    let lift = current.filter(|_| is_dragged).map(|d| d.current_y - d.start_y).unwrap_or(0.0);
                    let body = rows.next();
                    rsx! {
                        div {
                            key: "{item.id}",
                            id: "sort-row-{i}",
                            role: "listitem",
                            class: format!(
                                "sortable-row{}{}",
                                if is_dragged { " lifted" } else { "" },
                                if focus_index() == Some(i) { " focused" } else { "" }
                            ),
                            top: if is_dragged { format!("{lift}px") } else { format!("{shift}px") },
                            onmousedown: move |e: MouseEvent| {
                                e.prevent_default();
                                let y = e.client_coordinates().y;
                                drag.set(Some(Drag { from: i, start_y: y, current_y: y, pitch }));
                            },
                            if let Some(body) = body {
                                {body}
                            } else {
                                div { class: "sortable-grip", Icon { name: IconName::Grip, class: "icon-s".to_string() } }
                                div { class: "sortable-index t-number", "{i + 1}" }
                                div { class: "grow col",
                                    span { class: "t-strong ellipsis", "{item.title}" }
                                    span { class: "t-meta faint ellipsis", "{item.meta}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.sortable { display: flex; flex-direction: column; border: 1px solid var(--hairline); border-radius: var(--radius-l); background: var(--surface-1); overflow: hidden; }
.sortable:focus { outline: none; border-color: var(--text-faint); }
.sortable.dragging { cursor: grabbing; }
.sortable-row {
  position: relative; height: 52px; display: flex; align-items: center; gap: var(--space-3); padding: 0 var(--space-4);
  border-bottom: 1px solid var(--hairline); background: var(--surface-1); cursor: grab;
  transition: top var(--motion-fast) ease-out;
}
.sortable-row:hover { background: var(--surface-2); }
.sortable-row.focused { box-shadow: inset 3px 0 0 var(--accent); }
.sortable-row.lifted {
  z-index: 5; background: var(--surface-3); box-shadow: var(--shadow-float); transition: none;
  border-radius: var(--radius-m);
}
/* Hazır satırlı liste (ör. Watchlist): satırlar ayrı kartlar, yükseklik içerikten gelir */
.sortable.custom { border: none; background: transparent; overflow: visible; border-radius: 0; }
.sortable.custom > .sortable-row { height: auto; padding: 0; border-bottom: none; background: transparent; }
.sortable.custom > .sortable-row:hover { background: transparent; }
.sortable.custom > .sortable-row.focused { box-shadow: none; }
.sortable.custom > .sortable-row.lifted { background: transparent; box-shadow: none; }
.sortable-grip { color: var(--text-faint); display: flex; }
.sortable-index { width: 32px; font-size: 16px; color: var(--text-faint); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_target_follows_pointer() {
        let d = Drag { from: 2, start_y: 100.0, current_y: 100.0 + SORTABLE_ROW_HEIGHT * 1.6, pitch: SORTABLE_ROW_HEIGHT };
        assert!(d.active());
        assert_eq!(d.target(10), 4);
        let d = Drag { from: 2, start_y: 100.0, current_y: -900.0, pitch: SORTABLE_ROW_HEIGHT };
        assert_eq!(d.target(10), 0);
        let d = Drag { from: 2, start_y: 100.0, current_y: 102.0, pitch: SORTABLE_ROW_HEIGHT };
        assert!(!d.active());
        let d = Drag { from: 0, start_y: 0.0, current_y: 106.0 * 2.4, pitch: 106.0 };
        assert_eq!(d.target(5), 2);
    }
}
