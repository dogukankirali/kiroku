//! Watchlist (web `app/watchlist/page.tsx`): sıradaki izlemeler, sürükleyerek sıralanır.
//!
//! - Başlık "Sıradaki izlemeler", "N anime sırada · sürükleyerek sıralayabilirsin".
//! - Satır: tutamaç, sıra (ilk üçü vurgulu), kapak ve ad (ayrıntıyı açar), çipler (Film ya da
//!   "N bölüm", yayın durumu, MAL puanı), izlenmişse ilerleme çubuğu; işlemler: izleme linkini
//!   aç, "İzledim, tamamla" (düzenleyici Watchlist modunda açılır), "Listeden çıkar".
//! - Sıralama değişince sıra 1..n yeniden verilir, yalnızca değişenler `PUT /watchlist/order`
//!   ile tek istekte yazılır; hata olursa bildirim ve sessiz yenileme.
//! - Çıkarma iyimserdir: hata olursa eski liste geri gelir.
//! - Pencere odak kazanınca liste sessizce yenilenir (eklentiden eklenenler görünsün).

use dioxus::prelude::*;

use crate::api::lists::{WatchlistItem, rerank};
use crate::components::anime_panel::open_external;
use crate::components::sortable::{SortableItem, SortableList};
use crate::components::*;
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::anime::is_web_link;

/// Satır yüksekliği (kapak 74 + iç boşluk) ve satırlar arası boşluk (web `gap: 1.25`)
pub const WATCHLIST_ROW_HEIGHT: f64 = 96.0;
pub const WATCHLIST_ROW_GAP: f64 = 10.0;

/// Taşınan öğeyi yeni yerine koyar (web `arrayMove`)
pub fn move_item<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from >= list.len() || to >= list.len() || from == to {
        return;
    }
    let it = list.remove(from);
    list.insert(to, it);
}

/// Satırdaki çipler (web: Film ya da "N bölüm", yayın durumu, "MAL x")
pub fn row_chips(item: &WatchlistItem) -> (String, String, Option<String>) {
    let a = &item.anime;
    let total = a.total_episodes.max(0);
    let format = if a.is_movie {
        "Film".to_string()
    } else if total > 0 {
        format!("{total} bölüm")
    } else {
        "? bölüm".to_string()
    };
    let mal = (a.mal_score > 0.0).then(|| format!("MAL {}", a.mal_score));
    (format, a.anime_status.clone(), mal)
}

#[component]
pub fn WatchlistPage() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut list = use_signal(Vec::<WatchlistItem>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut generation = use_signal(|| 0u64);
    let cover_origin = auth.api.origin().to_string();

    let fetch_auth = auth.clone();
    let fetch = use_callback(move |silent: bool| {
        let auth = fetch_auth.clone();
        let id = *generation.peek() + 1;
        generation.set(id);
        if !silent {
            loading.set(true);
        }
        spawn(async move {
            let res = auth.api.watchlist().await;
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
                    error.set(Some(format!("Watchlist alınamadı: {}", e.user_message())));
                }
            }
            loading.set(false);
        });
    });
    use_hook(move || fetch.call(false));

    // Pencereye dönünce sessiz yenileme (web `focus` / `visibilitychange`)
    let focus = *ui.window_focus.read();
    use_effect(use_reactive!(|focus| {
        if focus > 0 {
            fetch.call(true);
        }
    }));

    let remove_auth = auth.clone();
    let remove = use_callback(move |item: WatchlistItem| {
        let auth = remove_auth.clone();
        let previous = list.peek().clone();
        list.write().retain(|i| i.id != item.id);
        ui.focus_shell();
        spawn(async move {
            match auth.api.remove_watchlist(item.id).await {
                Ok(()) => ui.success(format!("“{}” listeden çıkarıldı", item.anime.name)),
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
            rerank(&mut l)
        };
        if changed.is_empty() {
            return;
        }
        let auth = order_auth.clone();
        spawn(async move {
            if let Err(e) = auth.api.reorder_watchlist(&changed).await {
                auth.handle_error(&e);
                ui.error(format!("Sıralama kaydedilemedi: {}", e.user_message()));
                fetch.call(true);
            }
        });
    };

    let open_detail = move |id: i64| {
        ui.open_anime.set(Some(id));
        nav.go(Route::Anime);
    };
    let complete = move |id: i64| {
        ui.complete_from_watchlist.set(Some(id));
        nav.go(Route::Anime);
    };

    let items = list();
    let count_label =
        if loading() { "Yükleniyor…".to_string() } else { format!("{} anime sırada · sürükleyerek sıralayabilirsin", items.len()) };
    let sortable: Vec<SortableItem> =
        items.iter().map(|i| SortableItem { id: i.id, title: i.anime.name.clone(), meta: String::new() }).collect();
    let rows: Vec<Element> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            rsx! {
                WatchlistRow {
                    item: item.clone(),
                    index,
                    cover_origin: cover_origin.clone(),
                    on_open: open_detail,
                    on_complete: complete,
                    on_remove: move |it: WatchlistItem| remove.call(it),
                }
            }
        })
        .collect();

    rsx! {
        div { class: "list-page", id: "watchlist-page",
            div { class: "list-inner",
                div { class: "list-head",
                    div { class: "col",
                        span { class: "list-title", "Sıradaki izlemeler" }
                        span { class: "t-meta muted", id: "watchlist-count", "{count_label}" }
                    }
                    div { class: "grow" }
                    Button { id: "watchlist-archive", label: "Anime arşivine git", onclick: move |_| nav.go(Route::Anime) }
                }
                if let Some(msg) = error() {
                    div { class: "anime-error list-error", role: "alert", id: "watchlist-error",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| fetch.call(false) }
                    }
                }
                if loading() {
                    div { class: "col list-skeletons", aria_busy: "true",
                        for i in 0..5 {
                            div { key: "{i}", class: "skeleton list-skeleton" }
                        }
                    }
                } else if items.is_empty() && error.read().is_none() {
                    div { class: "list-empty", id: "watchlist-empty",
                        div { class: "list-empty-icon", Icon { name: IconName::Watchlist, class: "icon-l".to_string() } }
                        div { class: "t-strong", "Watchlist'in boş" }
                        div { class: "muted list-empty-text",
                            "Anime arşivinde ya da tarayıcı eklentisinde “Watchlist'e ekle” dediğin animeler burada otomatik görünür."
                        }
                        Button { id: "watchlist-discover", label: "Anime keşfet", variant: ButtonVariant::Primary, onclick: move |_| nav.go(Route::Anime) }
                    }
                } else if !items.is_empty() {
                    SortableList {
                        id: "watchlist-list",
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

/// Satır içi işlem düğmesi: tıklama sürüklemeyi başlatmaz ve odağı kabuğa geri verir (L18)
#[component]
pub fn RowAction(
    icon: IconName,
    #[props(into)] label: String,
    #[props(into)] id: String,
    #[props(default, into)] tone: String,
    onclick: EventHandler<()>,
) -> Element {
    let ui = use_ui();
    rsx! {
        Tooltip { text: label.clone(), placement: TooltipPlacement::Top,
            div {
                class: "row-act {tone}",
                id,
                role: "button",
                aria_label: "{label}",
                onmousedown: move |e: MouseEvent| e.stop_propagation(),
                onclick: move |e: MouseEvent| {
                    e.stop_propagation();
                    ui.focus_shell();
                    onclick.call(());
                },
                Icon { name: icon }
            }
        }
    }
}

#[component]
fn WatchlistRow(
    item: WatchlistItem,
    index: usize,
    cover_origin: String,
    on_open: EventHandler<i64>,
    on_complete: EventHandler<i64>,
    on_remove: EventHandler<WatchlistItem>,
) -> Element {
    let a = item.anime.clone();
    let anime_id = a.id;
    let total = a.total_episodes.max(0);
    let watched = a.watch_status.max(0);
    let percent = if total > 0 { (watched as f64 / total as f64 * 100.0).min(100.0) } else { 0.0 };
    let watch_link = if is_web_link(&a.anime_link) { a.anime_link.clone() } else { String::new() };
    let cover = if a.cover.is_empty() { String::new() } else { a.cover_url(&cover_origin) };
    let (format, status, mal) = row_chips(&item);
    let name = if a.name.is_empty() { "İsimsiz anime".to_string() } else { a.name.clone() };
    let remove_item = item.clone();

    rsx! {
        div { class: "wl-row", id: "wl-row-{index}",
            div { class: "wl-grip", aria_label: "Sürükleyerek sırala", Icon { name: IconName::Grip, class: "icon-s".to_string() } }
            div { class: if index < 3 { "wl-rank top" } else { "wl-rank" }, "{index + 1}" }
            div { class: "wl-cover", id: "wl-cover-{index}",
                onmousedown: move |e: MouseEvent| e.stop_propagation(),
                onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(anime_id) },
                if !cover.is_empty() {
                    img { src: "{cover}", alt: "" }
                }
            }
            div { class: "wl-body",
                span { class: "wl-name", id: "wl-name-{index}",
                    onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(anime_id) },
                    "{name}"
                }
                div { class: "wl-chips",
                    span { class: "wl-chip", "{format}" }
                    if !status.is_empty() {
                        span { class: "wl-chip", "{status}" }
                    }
                    if let Some(m) = mal {
                        span { class: "wl-chip mal", Icon { name: IconName::StarFilled, class: "icon-xs".to_string() } "{m}" }
                    }
                }
                if watched > 0 && total > 0 {
                    div { class: "wl-progress",
                        div { class: "wl-bar", div { class: "wl-bar-fill", width: "{percent}%" } }
                        span { class: "wl-progress-text", "{watched}/{total}" }
                    }
                }
            }
            div { class: "wl-actions",
                if !watch_link.is_empty() {
                    RowAction { id: "wl-play-{index}", icon: IconName::PlayCircle, label: "İzleme linkini aç", tone: "accent",
                        onclick: move |_| open_external(&watch_link) }
                }
                RowAction { id: "wl-complete-{index}", icon: IconName::CheckCircle, label: "İzledim, tamamla", tone: "success",
                    onclick: move |_| on_complete.call(anime_id) }
                RowAction { id: "wl-remove-{index}", icon: IconName::Trash, label: "Listeden çıkar", tone: "danger-hover",
                    onclick: move |_| on_remove.call(remove_item.clone()) }
            }
        }
    }
}

pub const CSS: &str = r#"
.list-page { flex-grow: 1; min-height: 0; overflow-y: auto; }
.list-inner { max-width: 980px; margin: 0 auto; padding: var(--space-4) var(--space-6) 48px; display: flex; flex-direction: column; }
.list-head { display: flex; align-items: flex-end; gap: var(--space-3); margin-bottom: var(--space-5); }
.list-title { font-size: 21px; font-weight: 700; letter-spacing: -0.015em; color: var(--text); }
.list-error { margin: 0 0 var(--space-4); }
.list-skeletons { gap: 10px; }
.list-skeleton { height: 96px; border-radius: 14px; }
.list-empty {
  display: flex; flex-direction: column; align-items: center; gap: var(--space-2); text-align: center;
  padding: 64px var(--space-5); border-radius: 16px; border: 1px dashed rgba(255, 255, 255, 0.12); background: var(--surface-1);
}
.list-empty-icon { color: var(--accent); margin-bottom: var(--space-2); display: flex; }
.list-empty-icon .icon-l { width: 44px; height: 44px; }
.list-empty-text { font-size: 14px; line-height: 1.5; max-width: 520px; margin-bottom: var(--space-4); }

.wl-row {
  height: 96px; display: flex; align-items: center; gap: var(--space-4); padding: 10px var(--space-4) 10px 10px;
  border-radius: 14px; background: var(--surface-1); border: 1px solid var(--hairline); flex-grow: 1; min-width: 0;
}
.sortable-row:hover > .wl-row { background: var(--surface-2); }
.sortable-row.focused > .wl-row { border-color: var(--text-faint); }
.sortable-row.lifted > .wl-row { background: var(--surface-2); border-color: var(--accent); box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45); }
.wl-grip { color: var(--text-faint); display: flex; cursor: grab; }
.wl-rank { width: 28px; text-align: center; font-weight: 700; font-size: 17px; color: var(--text-muted); flex-shrink: 0; }
.wl-rank.top { color: var(--accent); }
.wl-cover { width: 52px; height: 74px; border-radius: 8px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); cursor: pointer; }
.wl-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.wl-body { flex: 1 1 0px; min-width: 0; display: flex; flex-direction: column; }
.wl-name { align-self: flex-start; max-width: 100%; font-weight: 600; font-size: 15px; margin-bottom: 4px; color: var(--text); cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.wl-name:hover { color: var(--accent); }
.wl-chips { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.wl-chip { height: 22px; display: flex; align-items: center; gap: 3px; padding: 0 8px; border-radius: 11px; font-size: 11px; background: var(--surface-3); color: var(--text-muted); }
.wl-chip .icon-xs { width: 12px; height: 12px; }
.wl-chip.mal { background: rgba(245, 158, 11, 0.12); color: #F59E0B; }
.wl-progress { display: flex; align-items: center; gap: 8px; margin-top: 6px; max-width: 280px; }
.wl-bar { flex: 1 1 0px; height: 4px; border-radius: 2px; background: var(--surface-3); overflow: hidden; }
.wl-bar-fill { height: 100%; background: var(--accent); border-radius: 2px; }
.wl-progress-text { font-size: 11px; color: var(--text-muted); }
.wl-actions { display: flex; gap: 4px; opacity: 0.6; }
.sortable-row:hover .wl-actions { opacity: 1; }
.row-act { width: 38px; height: 38px; border-radius: 19px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-muted); }
.row-act:hover { background: var(--surface-3); }
.row-act.accent { color: var(--accent); }
.row-act.success { color: #34D399; }
.row-act.danger-hover:hover { color: var(--danger); }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Anime;

    #[test]
    fn move_item_like_array_move() {
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 3, 0);
        assert_eq!(v, vec![4, 1, 2, 3]);
        move_item(&mut v, 0, 2);
        assert_eq!(v, vec![1, 2, 4, 3]);
        move_item(&mut v, 9, 0);
        assert_eq!(v, vec![1, 2, 4, 3]);
    }

    #[test]
    fn chips_match_web() {
        let mut it = WatchlistItem {
            anime: Anime { total_episodes: 24, anime_status: "Finished".into(), mal_score: 8.7, ..Default::default() },
            ..Default::default()
        };
        assert_eq!(row_chips(&it), ("24 bölüm".into(), "Finished".into(), Some("MAL 8.7".into())));
        it.anime.is_movie = true;
        it.anime.mal_score = 0.0;
        assert_eq!(row_chips(&it).0, "Film");
        assert_eq!(row_chips(&it).2, None);
        it.anime.is_movie = false;
        it.anime.total_episodes = 0;
        assert_eq!(row_chips(&it).0, "? bölüm");
    }
}
