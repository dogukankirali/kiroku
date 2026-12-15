//! Prototipin kök bileşeni: kabuk, arama, filtre, sıralama, sanallaştırılmış ızgara, modal,
//! sağ tık menüsü ve klavye kısayolları.
//!
//! Klavye: Ctrl+K arama · ←/→/↑/↓ seçim · Enter ayrıntı · Esc kapat · Ctrl+B kenar çubuğu

use std::rc::Rc;

use dioxus::prelude::*;

use crate::components::{ContextAction, ContextMenu, DetailModal, Icon, IconName, MediaCard, Page, Sidebar, SortDropdown, SortKey};
use crate::models::{MediaItem, WatchState};
use crate::{anilist, fixtures};

/// Kart yüksekliği (300) + satır aralığı (24). theme.rs'teki `.card` ve `.grid` ile aynı olmalı.
pub const ROW_HEIGHT: f64 = 324.0;
const CARD_WIDTH: f64 = 160.0;
const COLUMN_GAP: f64 = 18.0;
/// Görünür alanın üstünde ve altında önceden çizilen satır sayısı
const OVERSCAN_ROWS: usize = 2;

/// Prototipin başlangıç ayarları (headless testler farklı değerlerle başlatır).
#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    pub item_count: usize,
    pub virtualize: bool,
}

impl Default for AppProps {
    fn default() -> Self {
        let item_count = std::env::var("KIROKU_PROTO_ITEMS").ok().and_then(|v| v.parse().ok()).unwrap_or(240);
        Self { item_count, virtualize: true }
    }
}

pub fn renderer_name() -> &'static str {
    if cfg!(feature = "cpu") { "CPU (Vello CPU + softbuffer)" } else { "GPU (wgpu + Vello)" }
}

/// Izgaradaki satırlardan hangilerinin çizileceği.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleWindow {
    pub columns: usize,
    pub first_row: usize,
    pub last_row: usize, // dahil değil
    pub total_rows: usize,
}

/// İçerik genişliği, kaydırma konumu ve görünür yükseklikten çizilecek satırları hesaplar.
pub fn visible_window(item_count: usize, content_width: f64, scroll_top: f64, viewport_height: f64) -> VisibleWindow {
    let columns = (((content_width + COLUMN_GAP) / (CARD_WIDTH + COLUMN_GAP)).floor() as usize).max(1);
    let total_rows = item_count.div_ceil(columns);
    let first = (scroll_top / ROW_HEIGHT).floor().max(0.0) as usize;
    let visible = (viewport_height / ROW_HEIGHT).ceil() as usize + 1;
    let first_row = first.saturating_sub(OVERSCAN_ROWS).min(total_rows);
    let last_row = (first + visible + OVERSCAN_ROWS).min(total_rows);
    VisibleWindow { columns, first_row, last_row, total_rows }
}

fn sort_items(items: &mut [MediaItem], key: SortKey) {
    match key {
        SortKey::Title => items.sort_by_key(|a| a.title.to_lowercase()),
        SortKey::Score => items.sort_by(|a, b| b.score.total_cmp(&a.score)),
        SortKey::Year => items.sort_by(|a, b| b.year.cmp(&a.year)),
        SortKey::Progress => items.sort_by(|a, b| {
            let pa = if a.episodes > 0 { a.watched as f64 / a.episodes as f64 } else { 0.0 };
            let pb = if b.episodes > 0 { b.watched as f64 / b.episodes as f64 } else { 0.0 };
            pb.total_cmp(&pa)
        }),
    }
}

#[component]
pub fn App(props: AppProps) -> Element {
    let initial_count = props.item_count;
    let mut items = use_signal(move || fixtures::sample_items(initial_count));
    let mut page = use_signal(|| Page::Anime);
    let mut sidebar_collapsed = use_signal(|| false);
    let mut query = use_signal(String::new);
    let mut status_filter = use_signal(|| None::<WatchState>);
    let mut sort = use_signal(|| SortKey::Title);
    let mut sort_open = use_signal(|| false);
    let mut selected = use_signal(|| None::<i64>);
    let mut detail = use_signal(|| None::<i64>);
    let mut context = use_signal(|| None::<(i64, f64, f64)>);
    let mut toast = use_signal(|| None::<String>);
    let mut virtualize = use_signal(move || props.virtualize);
    let mut loading_remote = use_signal(|| false);
    // Ölçümler (durum çubuğunda gösterilir)
    let mut content_size = use_signal(|| (1000.0_f64, 700.0_f64));
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut last_event = use_signal(|| "—".to_string());
    let mut search_focused = use_signal(|| false);
    let mut shell_ref = use_signal(|| None::<Rc<MountedData>>);
    let mut search_ref = use_signal(|| None::<Rc<MountedData>>);

    let visible_items = use_memo(move || {
        let q = query.read().trim().to_lowercase();
        let filter = *status_filter.read();
        let mut list: Vec<MediaItem> = items
            .read()
            .iter()
            .filter(|i| filter.is_none_or(|s| i.status == s))
            .filter(|i| q.is_empty() || i.title.to_lowercase().contains(&q) || i.subtitle.to_lowercase().contains(&q))
            .cloned()
            .collect();
        sort_items(&mut list, *sort.read());
        list
    });

    let (width, height) = *content_size.read();
    let window = visible_window(visible_items.read().len(), width, *scroll_top.read(), height);

    let mut show_toast = move |text: String| {
        toast.set(Some(text));
        spawn(async move {
            sleep_ms(2600).await;
            toast.set(None);
        });
    };

    let focus_shell = move || {
        if let Some(el) = shell_ref.read().clone() {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    };

    let mut move_selection = move |delta: isize| {
        let list = visible_items.read();
        if list.is_empty() {
            return;
        }
        let current = selected.read().and_then(|id| list.iter().position(|i| i.id == id));
        let next = match current {
            Some(pos) => (pos as isize + delta).clamp(0, list.len() as isize - 1) as usize,
            None => 0,
        };
        selected.set(Some(list[next].id));
    };

    let onkeydown = move |e: KeyboardEvent| {
        let key = e.key();
        let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
        last_event.set(format!("keydown {key}"));
        match key {
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("k") => {
                e.prevent_default();
                if let Some(el) = search_ref.read().clone() {
                    spawn(async move {
                        let _ = el.set_focus(true).await;
                    });
                }
            }
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("b") => {
                e.prevent_default();
                sidebar_collapsed.toggle();
            }
            Key::Named(NamedKey::Escape) => {
                if context.read().is_some() {
                    context.set(None);
                } else if detail.read().is_some() {
                    detail.set(None);
                } else if *sort_open.read() {
                    sort_open.set(false);
                } else if *search_focused.read() {
                    focus_shell();
                }
            }
            // Arama kutusundayken yön tuşları imleci taşır, seçimi değil
            _ if *search_focused.read() || detail.read().is_some() => {}
            Key::Named(NamedKey::ArrowRight) => move_selection(1),
            Key::Named(NamedKey::ArrowLeft) => move_selection(-1),
            Key::Named(NamedKey::ArrowDown) => move_selection(window.columns as isize),
            Key::Named(NamedKey::ArrowUp) => move_selection(-(window.columns as isize)),
            Key::Named(NamedKey::Enter) => {
                if let Some(id) = *selected.read() {
                    detail.set(Some(id));
                }
            }
            _ => {}
        }
    };

    let load_from_anilist = move |_| {
        if *loading_remote.read() {
            return;
        }
        loading_remote.set(true);
        spawn(async move {
            match anilist::fetch_trending(50).await {
                Ok(list) => {
                    let n = list.len();
                    items.set(list);
                    selected.set(None);
                    show_toast(format!("AniList'ten {n} anime yüklendi (gerçek kapak görselleri)"));
                }
                Err(err) => show_toast(err.to_string()),
            }
            loading_remote.set(false);
        });
    };

    let on_context_action = move |action: ContextAction| {
        let Some((id, _, _)) = *context.read() else { return };
        context.set(None);
        match action {
            ContextAction::Open => detail.set(Some(id)),
            ContextAction::MarkWatching | ContextAction::MarkCompleted => {
                let state = if action == ContextAction::MarkWatching { WatchState::Watching } else { WatchState::Completed };
                if let Some(item) = items.write().iter_mut().find(|i| i.id == id) {
                    item.status = state;
                    if state == WatchState::Completed {
                        item.watched = item.episodes;
                    }
                }
                show_toast(format!("Durum yerelde güncellendi: {} (prototip, sunucuya yazılmadı)", state.label()));
            }
            ContextAction::Remove => {
                items.write().retain(|i| i.id != id);
                show_toast("Listeden çıkarıldı (prototip, yalnızca yerel)".to_string());
            }
        }
    };

    let list = visible_items.read();
    let total = items.read().len();
    let rendered: Vec<MediaItem> = if *virtualize.read() {
        let start = (window.first_row * window.columns).min(list.len());
        let end = (window.last_row * window.columns).min(list.len());
        list[start..end].to_vec()
    } else {
        list.clone()
    };
    let rendered_count = rendered.len();
    let (pad_top, spacer_height) = if *virtualize.read() {
        let rows = window.total_rows as f64;
        (window.first_row as f64 * ROW_HEIGHT, (rows * ROW_HEIGHT - 24.0).max(0.0))
    } else {
        (0.0, 0.0)
    };
    let detail_item = detail.read().and_then(|id| list.iter().find(|i| i.id == id).cloned());
    let shown = list.len();
    drop(list);

    rsx! {
        style { {crate::theme::GLOBAL_CSS} }
        div {
            class: "shell",
            id: "shell",
            tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                shell_ref.set(Some(el.clone()));
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            },
            onkeydown,
            // Odak hiçbir öğede değilken klavye olayları kök <html>'e gider ve kabuğun kısayolları çalışmaz;
            // bu yüzden arama kutusu dışındaki her tıklamada odak kabuğa geri verilir.
            onclick: move |_| {
                if !*search_focused.read() {
                    focus_shell();
                }
            },
            Sidebar {
                collapsed: sidebar_collapsed(),
                active: page(),
                on_navigate: move |p: Page| {
                    page.set(p);
                    last_event.set(format!("click nav {}", p.label()));
                },
            }
            div { class: "main",
                header { class: "topbar",
                    div {
                        div { class: "page-kicker", "KÜTÜPHANE" }
                        div { class: "page-title", "{page().label()}" }
                    }
                    div { class: "topbar-spacer" }
                    label { class: "search",
                        Icon { name: IconName::Search }
                        input {
                            id: "search",
                            r#type: "text",
                            placeholder: "Arşivde ara",
                            value: "{query}",
                            onmounted: move |e: MountedEvent| search_ref.set(Some(e.data())),
                            oninput: move |e: FormEvent| {
                                query.set(e.value());
                                scroll_top.set(0.0);
                                last_event.set("input".to_string());
                            },
                            onfocus: move |_| search_focused.set(true),
                            onblur: move |_| search_focused.set(false),
                        }
                        span { class: "kbd", "Ctrl K" }
                    }
                    SortDropdown {
                        value: sort(),
                        open: sort_open(),
                        on_toggle: move |_| sort_open.toggle(),
                        on_select: move |k: SortKey| {
                            sort.set(k);
                            sort_open.set(false);
                            last_event.set(format!("sort {k:?}"));
                        },
                    }
                    div { class: "icon-button", id: "anilist-button", title: "AniList'ten gerçek kapaklarla yükle", onclick: load_from_anilist,
                        Icon { name: IconName::Cloud }
                    }
                    div { class: "icon-button", title: "Bildirimler", Icon { name: IconName::Bell } }
                    div { class: "icon-button", id: "collapse-button", title: "Kenar çubuğu (Ctrl+B)", onclick: move |_| sidebar_collapsed.toggle(),
                        Icon { name: IconName::Collapse }
                    }
                }
                div { class: "toolbar",
                    div {
                        id: "chip-all",
                        class: if status_filter().is_none() { "chip on" } else { "chip" },
                        onclick: move |_| { status_filter.set(None); scroll_top.set(0.0); },
                        "Tümü"
                    }
                    for state in WatchState::ALL {
                        div {
                            key: "{state:?}",
                            id: "chip-{state:?}",
                            class: if status_filter() == Some(state) { "chip on" } else { "chip" },
                            onclick: move |_| { status_filter.set(Some(state)); scroll_top.set(0.0); },
                            "{state.label()}"
                        }
                    }
                    span { class: "toolbar-count", "{shown} / {total} kayıt" }
                    div { class: "topbar-spacer" }
                    div {
                        id: "chip-virtual",
                        class: if virtualize() { "chip on" } else { "chip" },
                        onclick: move |_| virtualize.toggle(),
                        "Sanallaştırma"
                    }
                }
                div {
                    class: "content",
                    id: "content",
                    onscroll: move |e: ScrollEvent| {
                        scroll_top.set(e.scroll_top());
                    },
                    onresize: move |e: ResizeEvent| {
                        if let Ok(size) = e.get_content_box_size() {
                            content_size.set((size.width, size.height));
                        }
                    },
                    if shown == 0 {
                        div { class: "empty",
                            div { class: "empty-title", "Sonuç yok" }
                            "Aramayı ya da filtreyi değiştir."
                        }
                    } else if virtualize() {
                        div { id: "grid-spacer", height: "{spacer_height}px", position: "relative",
                            div { class: "grid", id: "grid", position: "absolute", top: "{pad_top}px", left: "0px", right: "0px",
                                for item in rendered {
                                    MediaCard {
                                        key: "{item.id}",
                                        selected: selected() == Some(item.id),
                                        item,
                                        on_open: move |id| detail.set(Some(id)),
                                        on_select: move |id| { selected.set(Some(id)); last_event.set(format!("click card {id}")); },
                                        on_context: move |c| { context.set(Some(c)); last_event.set("contextmenu".to_string()); },
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "grid", id: "grid",
                            for item in rendered {
                                MediaCard {
                                    key: "{item.id}",
                                    selected: selected() == Some(item.id),
                                    item,
                                    on_open: move |id| detail.set(Some(id)),
                                    on_select: move |id| { selected.set(Some(id)); last_event.set(format!("click card {id}")); },
                                    on_context: move |c| { context.set(Some(c)); last_event.set("contextmenu".to_string()); },
                                }
                            }
                        }
                    }
                }
                footer { class: "statusbar", id: "statusbar",
                    span { "Renderer: {renderer_name()}" }
                    span { id: "status-size", "İçerik: {width:.0}×{height:.0}" }
                    span { id: "status-scroll", "Kaydırma: {scroll_top():.0}px" }
                    span { id: "status-rendered", "Çizilen kart: {rendered_count}" }
                    span { "Sütun: {window.columns}" }
                    span { id: "status-event", "Son olay: {last_event}" }
                    if loading_remote() {
                        span { "AniList yükleniyor…" }
                    }
                }
            }
            if sort_open() {
                // Menü dışına tıklayınca kapanır
                div { class: "click-catcher", z_index: "20", onclick: move |_| sort_open.set(false) }
            }
            if let Some((_, x, y)) = context() {
                ContextMenu { x, y, on_action: on_context_action, on_dismiss: move |_| context.set(None) }
            }
            if let Some(item) = detail_item {
                DetailModal { item, on_close: move |_| detail.set(None) }
            }
            if let Some(text) = toast() {
                div { class: "toast", id: "toast", "{text}" }
            }
        }
    }
}

/// Tokio'ya ya da başka bir zamanlayıcıya bağlanmadan kısa bir bekleme (bildirim süresi için).
async fn sleep_ms(ms: u64) {
    let (tx, rx) = futures_channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = tx.send(());
    });
    let _ = rx.await;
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
    fn sorting_by_score_is_descending() {
        let mut items = fixtures::sample_items(50);
        sort_items(&mut items, SortKey::Score);
        assert!(items.windows(2).all(|p| p[0].score >= p[1].score));
    }
}
