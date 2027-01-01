//! Readlist (web `app/readlist/page.tsx`): Plan to Read kuyruğu, sürükleyerek sıralanır.
//! Satır ve liste görünümü Watchlist'le ortaktır (`watchlist::CSS`).
//!
//! - Başlık "Sıradaki okumalar", "N manga sırada · sürükleyerek sıralayabilirsin".
//! - Satır: tutamaç, sıra (ilk üçü vurgulu), kapak ve ad (manga ayrıntısını açar), çipler
//!   ("N bölüm" ya da "? bölüm", yayın durumu, puan), okunmuşsa ilerleme; "Listeden çıkar".
//! - Sıralama değişince sıra 1..n yeniden verilir, yalnızca değişenler `PUT /readlist/order` ile
//!   yazılır; hata olursa bildirim ve sessiz yenileme. Çıkarma iyimserdir.
//! - Pencere odak kazanınca liste sessizce yenilenir (web `visibilitychange`).

use dioxus::prelude::*;

use crate::api::manga::{ReadlistItem, pub_status_label};
use crate::components::sortable::{SortableItem, SortableList};
use crate::components::*;
use crate::pages::watchlist::{RowAction, WATCHLIST_ROW_GAP, WATCHLIST_ROW_HEIGHT, move_item};
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};

/// Sıra 1..n yeniden verilir; dönen (kimlik, sıra) çiftleri yalnızca değişenlerdir
pub fn rerank_readlist(items: &mut [ReadlistItem]) -> Vec<(i64, i64)> {
    let mut changed = Vec::new();
    for (i, it) in items.iter_mut().enumerate() {
        let rank = i as i64 + 1;
        if it.order_rank != rank {
            it.order_rank = rank;
            changed.push((it.id, rank));
        }
    }
    changed
}

/// Satırdaki çipler (web: "N bölüm" / "? bölüm", yayın durumu, puan)
pub fn readlist_chips(item: &ReadlistItem) -> (String, String, Option<String>) {
    let m = &item.manga;
    let chapters = if m.total_chapters > 0 { format!("{} bölüm", m.total_chapters) } else { "? bölüm".to_string() };
    let status = if m.status.is_empty() { String::new() } else { pub_status_label(&m.status) };
    let score = (m.mal_score > 0.0).then(|| format!("{:.1}", m.mal_score));
    (chapters, status, score)
}

#[component]
pub fn ReadlistPage() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut list = use_signal(Vec::<ReadlistItem>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut generation = use_signal(|| 0u64);

    let fetch_auth = auth.clone();
    let fetch = use_callback(move |silent: bool| {
        let auth = fetch_auth.clone();
        let id = *generation.peek() + 1;
        generation.set(id);
        if !silent {
            loading.set(true);
        }
        spawn(async move {
            let res = auth.api.readlist().await;
            if *generation.peek() != id {
                return;
            }
            match res {
                Ok(items) => {
                    list.set(items);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("Okuma listesi alınamadı: {}", e.user_message())));
                }
            }
            loading.set(false);
        });
    });
    use_hook(move || fetch.call(false));

    let focus = *ui.window_focus.read();
    use_effect(use_reactive!(|focus| {
        if focus > 0 {
            fetch.call(true);
        }
    }));

    let remove_auth = auth.clone();
    let remove = use_callback(move |item: ReadlistItem| {
        let auth = remove_auth.clone();
        let previous = list.peek().clone();
        list.write().retain(|i| i.id != item.id);
        ui.focus_shell();
        spawn(async move {
            match auth.api.readlist_remove(item.id).await {
                Ok(()) => ui.success(format!("“{}” listeden çıkarıldı", item.manga.name)),
                Err(e) => {
                    auth.handle_error(&e);
                    list.set(previous);
                    ui.error(format!("Silinemedi: {}", e.user_message()));
                }
            }
        });
    });

    let order_auth = auth.clone();
    let reorder = move |(from, to): (usize, usize)| {
        let changed = {
            let mut l = list.write();
            move_item(&mut l, from, to);
            rerank_readlist(&mut l)
        };
        if changed.is_empty() {
            return;
        }
        let auth = order_auth.clone();
        spawn(async move {
            if let Err(e) = auth.api.readlist_reorder(&changed).await {
                auth.handle_error(&e);
                ui.error(format!("Sıralama kaydedilemedi: {}", e.user_message()));
                fetch.call(true);
            }
        });
    };

    let open_detail = move |id: i64| nav.go(Route::MangaDetail(id));

    let items = list();
    let count_label =
        if loading() { "Yükleniyor…".to_string() } else { format!("{} manga sırada · sürükleyerek sıralayabilirsin", items.len()) };
    let sortable: Vec<SortableItem> =
        items.iter().map(|i| SortableItem { id: i.id, title: i.manga.name.clone(), meta: String::new() }).collect();
    let rows: Vec<Element> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            rsx! {
                ReadlistRow { item: item.clone(), index, on_open: open_detail, on_remove: move |it: ReadlistItem| remove.call(it) }
            }
        })
        .collect();

    rsx! {
        div { class: "list-page", id: "readlist-page",
            div { class: "list-inner",
                div { class: "list-head",
                    div { class: "col",
                        span { class: "list-title", "Sıradaki okumalar" }
                        span { class: "t-meta muted", id: "readlist-count", "{count_label}" }
                    }
                    div { class: "grow" }
                    Button { id: "readlist-archive", label: "Manga arşivine git", onclick: move |_| nav.go(Route::Manga) }
                }
                if let Some(msg) = error() {
                    div { class: "anime-error list-error", role: "alert", id: "readlist-error",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| fetch.call(false) }
                    }
                }
                if loading() {
                    div { class: "col list-skeletons", aria_busy: "true",
                        for i in 0..4 {
                            div { key: "{i}", class: "skeleton list-skeleton" }
                        }
                    }
                } else if items.is_empty() && error.read().is_none() {
                    div { class: "list-empty", id: "readlist-empty",
                        div { class: "list-empty-icon", Icon { name: IconName::Readlist, class: "icon-l".to_string() } }
                        div { class: "t-strong", "Okuma listen boş" }
                        div { class: "muted list-empty-text", "Manga arşivinde “Plan to Read” işaretlediğin mangalar burada görünür." }
                        Button { id: "readlist-discover", label: "Manga keşfet", variant: ButtonVariant::Primary, onclick: move |_| nav.go(Route::Manga) }
                    }
                } else if !items.is_empty() {
                    SortableList {
                        id: "readlist-list",
                        items: sortable,
                        rows,
                        row_height: WATCHLIST_ROW_HEIGHT,
                        gap: WATCHLIST_ROW_GAP,
                        on_reorder: reorder,
                    }
                }
            }
        }
    }
}

#[component]
fn ReadlistRow(item: ReadlistItem, index: usize, on_open: EventHandler<i64>, on_remove: EventHandler<ReadlistItem>) -> Element {
    let m = item.manga.clone();
    let manga_id = m.id;
    let total = m.total_chapters.max(0);
    let read = m.chapters_read.max(0);
    let percent = if total > 0 { (read as f64 / total as f64 * 100.0).min(100.0) } else { 0.0 };
    let (chapters, status, score) = readlist_chips(&item);
    let name = if m.name.is_empty() { "İsimsiz manga".to_string() } else { m.name.clone() };
    let remove_item = item.clone();

    rsx! {
        div { class: "wl-row", id: "rl-row-{index}",
            div { class: "wl-grip", aria_label: "Sürükleyerek sırala", Icon { name: IconName::Grip, class: "icon-s".to_string() } }
            div { class: if index < 3 { "wl-rank top" } else { "wl-rank" }, "{index + 1}" }
            div { class: "wl-cover", id: "rl-cover-{index}",
                onmousedown: move |e: MouseEvent| e.stop_propagation(),
                onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(manga_id) },
                if !m.cover.is_empty() {
                    img { src: "{m.cover}", alt: "" }
                }
            }
            div { class: "wl-body",
                span { class: "wl-name", id: "rl-name-{index}",
                    onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(manga_id) },
                    "{name}"
                }
                div { class: "wl-chips",
                    span { class: "wl-chip", "{chapters}" }
                    if !status.is_empty() {
                        span { class: "wl-chip", "{status}" }
                    }
                    if let Some(s) = score {
                        span { class: "wl-chip mal", Icon { name: IconName::StarFilled, class: "icon-xs".to_string() } "{s}" }
                    }
                }
                if read > 0 && total > 0 {
                    div { class: "wl-progress",
                        div { class: "wl-bar", div { class: "wl-bar-fill", width: "{percent}%" } }
                        span { class: "wl-progress-text", "{read}/{total}" }
                    }
                }
            }
            div { class: "wl-actions",
                RowAction { id: "rl-remove-{index}", icon: IconName::Trash, label: "Listeden çıkar", tone: "danger-hover",
                    onclick: move |_| on_remove.call(remove_item.clone()) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::manga::Manga;

    #[test]
    fn rerank_returns_only_changed() {
        let item = |id, rank| ReadlistItem { id, order_rank: rank, manga: Manga::empty() };
        let mut v = vec![item(1, 1), item(3, 3), item(2, 2)];
        assert_eq!(rerank_readlist(&mut v), vec![(3, 2), (2, 3)]);
        assert_eq!(rerank_readlist(&mut v), vec![]);
    }

    #[test]
    fn chips_match_web() {
        let mut it = ReadlistItem { id: 1, order_rank: 1, manga: Manga::empty() };
        assert_eq!(readlist_chips(&it), ("? bölüm".into(), String::new(), None));
        it.manga.total_chapters = 120;
        it.manga.mal_score = 8.66;
        it.manga.status = "RELEASING".into();
        let (c, s, m) = readlist_chips(&it);
        assert_eq!(c, "120 bölüm");
        assert_eq!(s, pub_status_label("RELEASING"));
        assert_eq!(m.as_deref(), Some("8.7"));
    }
}
