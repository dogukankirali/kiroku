//! Anime kart ızgarası (web `components/AnimeGrid.tsx`): kapak kartları, sağ üstte puanım ve MAL
//! rozeti, solda watchlist işareti; üstüne gelince alttan başlık + durum çipi ve işlem düğmeleri.
//! Sütun sayısı kullanıcı ayarı (5–10). Sanallaştırılmıştır: yalnızca görünen satırlar çizilir;
//! listenin sonuna yaklaşınca bir sonraki sayfa istenir (web: IntersectionObserver, 24'lük sayfa).

use std::rc::Rc;

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use super::table::{ActionAccess, AnimeAction};
use crate::models::Anime;
use crate::state::ui::use_ui;
use crate::utils::anime::{alpha, status_info};

pub const GRID_MIN_COLUMNS: usize = 5;
pub const GRID_MAX_COLUMNS: usize = 10;
/// Kart çevresindeki boşluk (web `p: 1`)
const CARD_PAD: f64 = 8.0;
const OVERSCAN_ROWS: usize = 2;

/// Görünen satır aralığı ve kart boyu
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct GridWindow {
    pub cell: f64,
    pub row_height: f64,
    pub first_row: usize,
    pub last_row: usize,
    pub total_rows: usize,
}

pub fn grid_window(count: usize, columns: usize, width: f64, scroll_top: f64, height: f64) -> GridWindow {
    let columns = columns.max(1);
    let cell = (width / columns as f64).max(40.0);
    // Kart 2:3; satır = kart + üst/alt boşluk
    let row_height = (cell - 2.0 * CARD_PAD) * 1.5 + 2.0 * CARD_PAD;
    let total_rows = count.div_ceil(columns);
    let first = (scroll_top / row_height).floor().max(0.0) as usize;
    let visible = (height / row_height).ceil() as usize + 1;
    GridWindow {
        cell,
        row_height,
        first_row: first.saturating_sub(OVERSCAN_ROWS).min(total_rows),
        last_row: (first + visible + OVERSCAN_ROWS).min(total_rows),
        total_rows,
    }
}

/// Sondan iki satır kala bir sonraki sayfa istenir
pub fn near_end(w: &GridWindow) -> bool {
    w.total_rows > 0 && w.last_row + 2 >= w.total_rows
}

#[component]
pub fn AnimeGrid(
    items: Vec<Anime>,
    columns: usize,
    #[props(default)] loading: bool,
    #[props(default)] loading_more: bool,
    #[props(default)] has_more: bool,
    #[props(default, into)] cover_origin: String,
    access: ActionAccess,
    on_action: EventHandler<(AnimeAction, i64)>,
    on_open: EventHandler<i64>,
    on_load_more: EventHandler<()>,
) -> Element {
    let mut ui = use_ui();
    let mut size = use_signal(|| (1000.0_f64, 700.0_f64));
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut container = use_signal(|| None::<Rc<MountedData>>);
    use_drop(move || {
        ui.register_content(None);
        ui.focus_shell();
    });
    let (width, height) = size();
    let win = grid_window(items.len(), columns, width, scroll_top(), height);
    let start = (win.first_row * columns).min(items.len());
    let end = (win.last_row * columns).min(items.len());
    let total_height = win.total_rows as f64 * win.row_height;
    let pad_top = win.first_row as f64 * win.row_height;
    let want_more = has_more && !loading && !loading_more && near_end(&win);
    use_effect(use_reactive!(|want_more| if want_more {
        on_load_more.call(())
    }));
    let small = columns > 6;
    let _ = container;

    rsx! {
        div {
            class: "content agrid-scroll",
            id: "content",
            role: "grid",
            aria_label: "Anime kartları",
            tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                container.set(Some(el.clone()));
                ui.register_content(Some(el));
            },
            onscroll: move |e: ScrollEvent| scroll_top.set(e.scroll_top()),
            onresize: move |e: ResizeEvent| if let Ok(s) = e.get_content_box_size() { size.set((s.width, s.height)) },
            if loading {
                div { class: "agrid", id: "agrid-skeleton",
                    for i in 0..(columns * 3) {
                        div { key: "{i}", class: "agrid-cell", width: "{win.cell}px", div { class: "skeleton agrid-skel" } }
                    }
                }
            } else if items.is_empty() {
                div { class: "agrid-empty", id: "agrid-empty",
                    span { class: "agrid-empty-title", "Sonuç yok" }
                    span { class: "muted", "Filtreleri değiştirip tekrar dene." }
                }
            } else {
                div { position: "relative", height: "{total_height}px", id: "agrid-spacer",
                    div { class: "agrid", id: "agrid", position: "absolute", left: "0px", right: "0px", top: "{pad_top}px",
                        for a in items[start..end].iter().cloned() {
                            AnimeCard { key: "{a.id}", width: win.cell, small, cover: a.cover_url(&cover_origin), anime: a, access, on_action, on_open }
                        }
                    }
                }
                if loading_more {
                    div { class: "agrid-more muted", id: "agrid-more", "Yükleniyor…" }
                }
            }
        }
    }
}

#[component]
fn AnimeCard(
    anime: Anime,
    width: f64,
    small: bool,
    #[props(into)] cover: String,
    access: ActionAccess,
    on_action: EventHandler<(AnimeAction, i64)>,
    on_open: EventHandler<i64>,
) -> Element {
    let id = anime.id;
    let (status, color) = status_info(&anime);
    let score = anime.score.max(0.0);
    let mal = anime.mal_score;
    let in_watchlist = anime.plan_to_watch;
    let syncing = access.syncing == Some(id);
    let act = move |a: AnimeAction| {
        move |e: MouseEvent| {
            e.stop_propagation();
            on_action.call((a, id))
        }
    };
    rsx! {
        div { class: "agrid-cell", width: "{width}px",
            div { class: "acard", id: "acard-{id}", role: "gridcell", aria_label: "{anime.name}",
                onclick: move |_| on_open.call(id),
                div { class: "acard-cover",
                    if cover.is_empty() {
                        div { class: "acard-nocover", "Kapak yok" }
                    } else {
                        img { src: "{cover}", alt: "" }
                    }
                }
                if score > 0.0 || mal > 0.0 {
                    div { class: "acard-badges",
                        if score > 0.0 {
                            div { class: "acard-badge mine", title: "Senin puanın", Icon { name: IconName::Star, class: "acard-star".to_string() } span { "{score}" } }
                        }
                        if mal > 0.0 {
                            div { class: "acard-badge mal", title: "MyAnimeList puanı", span { class: "acard-mal", "MAL" } span { "{mal:.2}" } }
                        }
                    }
                }
                if in_watchlist {
                    div { class: "acard-bookmark", title: "Watchlist'te", Icon { name: IconName::Watchlist, class: "icon-s".to_string() } }
                }
                div { class: "acard-overlay",
                    span { class: if small { "acard-title small" } else { "acard-title" }, "{anime.name}" }
                    span { class: "acard-status", style: "color: {color}; background: {alpha(color, 0.18)};", "{status}" }
                }
                div { class: "acard-actions", onclick: move |e: MouseEvent| e.stop_propagation(),
                    div {
                        class: if !access.logged_in || in_watchlist { "act act-wl disabled" } else { "act act-wl" },
                        role: "button", id: "card-wl-{id}",
                        title: if in_watchlist { "Already in Watchlist" } else { "Add to Watchlist" },
                        onclick: move |e: MouseEvent| { e.stop_propagation(); if access.logged_in && !in_watchlist { on_action.call((AnimeAction::AddToWatchlist, id)) } },
                        Icon { name: IconName::ListAdd, class: "icon-s".to_string() }
                    }
                    div { class: "act act-edit", role: "button", id: "card-edit-{id}", title: "Update Anime", onclick: act(AnimeAction::Edit),
                        Icon { name: IconName::Edit, class: "icon-s".to_string() }
                    }
                    if access.admin && access.sync {
                        div { class: "act act-sync", role: "button", id: "card-sync-{id}", title: "AniList ile senkronize et",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); if !syncing { on_action.call((AnimeAction::Sync, id)) } },
                            Icon { name: IconName::Sync, class: if syncing { "icon-s spin".to_string() } else { "icon-s".to_string() } }
                        }
                    }
                    div { class: if access.admin { "act act-delete" } else { "act act-delete disabled" }, role: "button", id: "card-delete-{id}", title: "Delete Anime",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); if access.admin { on_action.call((AnimeAction::Delete, id)) } },
                        Icon { name: IconName::Trash, class: "icon-s".to_string() }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.agrid-scroll { flex-grow: 1; min-height: 0; overflow-y: auto; padding: 0 var(--space-4) var(--space-4); }
.agrid-scroll:focus { outline: none; }
.agrid { display: flex; flex-wrap: wrap; }
.agrid-cell { padding: 8px; flex-shrink: 0; }
.agrid-skel { width: 100%; aspect-ratio: 2 / 3; border-radius: 10px; }
.acard { position: relative; aspect-ratio: 2 / 3; border-radius: 10px; cursor: pointer; overflow: hidden; background: var(--surface-2); box-shadow: 0 4px 14px rgba(0, 0, 0, 0.35); transition: box-shadow 250ms ease, transform 200ms ease; }
.acard:hover { box-shadow: 0 18px 40px rgba(0, 0, 0, 0.6); transform: translateY(-2px); }
.acard-cover { position: absolute; left: 0; top: 0; right: 0; bottom: 0; }
.acard-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.acard-nocover { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; color: var(--text-faint); font-size: 12px; }
.acard-badges { position: absolute; top: 8px; right: 8px; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
.acard-badge { display: flex; align-items: center; gap: 3px; padding: 2px 6px; border-radius: 6px; background: rgba(0, 0, 0, 0.78); font-size: 11px; font-weight: 700; }
.acard-badge.mine { color: #FBBF24; }
.acard-badge.mal { color: #9DB8FF; border: 1px solid rgba(46, 81, 162, 0.9); }
.acard-star { width: 12px; height: 12px; }
.acard-mal { font-size: 9px; font-weight: 800; padding: 1px 3px; border-radius: 3px; color: #fff; background: #2E51A2; }
.acard-bookmark { position: absolute; top: 8px; left: 8px; color: #F59E0B; }
.acard-overlay {
  position: absolute; left: 0; top: 0; right: 0; bottom: 0; display: flex; flex-direction: column; justify-content: flex-end;
  padding: 12px 12px 48px 12px; opacity: 0; transition: opacity 250ms ease; pointer-events: none;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.92) 0%, rgba(0, 0, 0, 0.4) 50%, rgba(0, 0, 0, 0) 100%);
}
.acard:hover .acard-overlay, .acard:hover .acard-actions { opacity: 1; }
.acard-title { color: #fff; font-weight: 700; font-size: 13px; line-height: 1.2; margin-bottom: 6px; max-height: 32px; overflow: hidden; }
.acard-title.small { font-size: 11px; max-height: 27px; }
.acard-status { align-self: flex-start; font-size: 10.5px; font-weight: 700; padding: 2px 6px; border-radius: 6px; }
.acard-actions { position: absolute; left: 0; right: 0; bottom: 0; display: flex; justify-content: center; gap: 4px; padding: 4px 0; opacity: 0; transition: opacity 250ms ease; background: rgba(10, 10, 14, 0.82); }
.agrid-empty { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 80px 0; }
.agrid-empty-title { font-weight: 600; color: var(--text); }
.agrid-more { text-align: center; padding: 12px; font-size: 13px; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_follows_columns_and_scroll() {
        let w = grid_window(48, 6, 1200.0, 0.0, 700.0);
        assert_eq!(w.cell, 200.0);
        assert_eq!(w.row_height, (200.0 - 16.0) * 1.5 + 16.0);
        assert_eq!((w.first_row, w.total_rows), (0, 8));
        assert!(w.last_row <= 8 && w.last_row >= 3);
        let far = grid_window(48, 6, 1200.0, 3.0 * w.row_height, 700.0);
        assert_eq!(far.first_row, 1, "iki satır önden çizilir");
    }

    #[test]
    fn load_more_near_end_only() {
        assert!(near_end(&grid_window(24, 6, 1200.0, 0.0, 860.0)), "24 kayıt (4 satır) ekranı doldurmuyor");
        assert!(!near_end(&grid_window(240, 6, 1200.0, 0.0, 860.0)));
        assert!(!near_end(&grid_window(0, 6, 1200.0, 0.0, 860.0)));
    }
}
