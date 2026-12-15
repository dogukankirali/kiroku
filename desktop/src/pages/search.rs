//! Üst çubuktaki anime araması (web `layout/Navbar.tsx` `SearchBox` + `CommandPalette`
//! `useAnimeSearch`).
//!
//! Web ile aynı davranış:
//! - En az 2 karakter yazılınca 200 ms bekleyip adla ilk 8 animeyi ister (`get-anime-table`,
//!   `Name` filtresi, ada göre artan). Yazmaya devam edildiyse eski yanıt yok sayılır.
//! - Açılan listede kapak, ad ve "Film" / "N bölüm" · yayın durumu görünür; ↑/↓ ile seçilir.
//! - Enter seçili animeyi açar; seçim yoksa Anime sayfasına arama ile gider (web `/anime?q=`).
//!   "Tüm sonuçları göster" de aynısını yapar. Esc listeyi kapatır.
//! - Arama metni yalnızca Anime sayfasındayken kutuda kalır.

use dioxus::prelude::*;

use crate::api::anime::{AnimeFilters, AnimeQuery};
use crate::components::*;
use crate::models::Anime;
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::time::sleep_ms;

pub const MIN_CHARS: usize = 2;
pub const HIT_COUNT: usize = 8;
pub const DEBOUNCE_MS: u64 = 200;

/// Listede animenin altındaki satır: "Film" ya da "N bölüm", ardından yayın durumu
pub fn hit_meta(a: &Anime) -> String {
    let kind = if a.is_movie {
        Some("Film".to_string())
    } else if a.total_episodes > 0 {
        Some(format!("{} bölüm", a.total_episodes))
    } else {
        None
    };
    kind.into_iter().chain((!a.anime_status.is_empty()).then(|| a.anime_status.clone())).collect::<Vec<_>>().join(" · ")
}

pub fn search_query(q: &str) -> AnimeQuery {
    AnimeQuery {
        page: 1,
        count: HIT_COUNT,
        order_by: "Name".into(),
        descending: false,
        filters: AnimeFilters { name: q.to_string(), ..Default::default() },
    }
}

#[component]
pub fn AnimeSearchBox() -> Element {
    let mut ui = use_ui();
    let mut nav = use_nav();
    let auth = use_auth();
    let mut focused = use_signal(|| false);
    let mut dismissed = use_signal(|| false);
    let mut hits = use_signal(Vec::<Anime>::new);
    let mut loading = use_signal(|| false);
    let mut active = use_signal(|| None::<usize>);
    let mut generation = use_signal(|| 0u64);
    let cover_origin = auth.api.origin().to_string();

    let query = ui.search_query.read().clone();
    let api_auth = auth.clone();
    use_effect(use_reactive!(|query| {
        let q = query.trim().to_string();
        let enabled = focused();
        let g = *generation.peek() + 1;
        generation.set(g);
        if !enabled || q.chars().count() < MIN_CHARS {
            hits.set(Vec::new());
            loading.set(false);
            return;
        }
        loading.set(true);
        let auth = api_auth.clone();
        spawn(async move {
            sleep_ms(DEBOUNCE_MS).await;
            if *generation.peek() != g {
                return;
            }
            let res = auth.api.anime_table(&search_query(&q)).await;
            if *generation.peek() != g {
                return;
            }
            match res {
                Ok(page) => hits.set(page.data),
                Err(e) => {
                    auth.handle_error(&e);
                    hits.set(Vec::new());
                }
            }
            loading.set(false);
        });
    }));

    let trimmed = query.trim().to_string();
    let list = hits();
    let open = focused() && !dismissed() && trimmed.chars().count() >= MIN_CHARS && (loading() || !list.is_empty());

    // Arama ile Anime sayfasına git (web `/anime?q=`)
    let mut show_all = move |q: String| {
        dismissed.set(true);
        ui.anime_query.set(q.clone());
        ui.search_query.set(q);
        ui.focus_shell();
        nav.go(Route::Anime);
    };
    // Bir animeyi aç (web `/anime/detail?id=`): Anime sayfası ayrıntısını açar
    let mut open_anime = move |id: i64| {
        dismissed.set(true);
        ui.open_anime.set(Some(id));
        ui.focus_shell();
        nav.go(Route::Anime);
    };

    let key_hits = list.clone();
    let on_key = move |e: KeyboardEvent| {
        let n = key_hits.len();
        match e.key() {
            Key::Named(NamedKey::ArrowDown) if n > 0 && open => {
                e.prevent_default();
                e.stop_propagation();
                active.set(Some(active().map_or(0, |i| (i + 1) % n)));
            }
            Key::Named(NamedKey::ArrowUp) if n > 0 && open => {
                e.prevent_default();
                e.stop_propagation();
                active.set(Some(match active() {
                    None | Some(0) => n - 1,
                    Some(i) => i - 1,
                }));
            }
            Key::Named(NamedKey::Enter) => {
                e.prevent_default();
                e.stop_propagation();
                match active().and_then(|i| key_hits.get(i)) {
                    Some(a) if open => open_anime(a.id),
                    _ => {
                        // `peek` koruması deyim sonuna kadar yaşar: önce kopyala, sonra yaz
                        let q = ui.search_query.peek().trim().to_string();
                        show_all(q);
                    }
                }
            }
            Key::Named(NamedKey::Escape) if open => {
                e.stop_propagation();
                dismissed.set(true);
            }
            _ => {}
        }
    };

    let on_input = move |v: String| {
        // Anime sayfasında kutu temizlenince arama filtresi de kalkar
        if v.is_empty() && !ui.anime_query.peek().is_empty() {
            ui.anime_query.set(String::new());
        }
        active.set(None);
        dismissed.set(false);
        ui.search_query.set(v);
    };

    let on_focus = move |f: bool| {
        if f {
            focused.set(true);
            dismissed.set(false);
        } else {
            // Web gibi kısa gecikme: listedeki tıklama odak kaybından önce işlensin
            spawn(async move {
                sleep_ms(150).await;
                if !*ui.text_input_focused.peek() {
                    focused.set(false);
                    active.set(None);
                }
            });
        }
    };

    let cur = active();
    rsx! {
        div { class: "anime-search", id: "anime-search",
            SearchInput {
                id: "search",
                value: query.clone(),
                placeholder: "Anime ara…",
                shortcut: "Ctrl K",
                on_shortcut: move |_| ui.palette_open.set(true),
                on_input,
                on_mounted: move |el| ui.register_search(el),
                on_focus_change: on_focus,
                on_key,
            }
            if open {
                div { class: "search-pop", id: "search-results", role: "listbox",
                    for (i, a) in list.iter().enumerate() {
                        SearchHit {
                            key: "{a.id}",
                            anime: a.clone(),
                            cover: a.cover_url(&cover_origin),
                            selected: cur == Some(i),
                            on_open: open_anime,
                        }
                    }
                    if list.is_empty() && loading() {
                        div { class: "search-wait t-meta faint", "Aranıyor…" }
                    }
                    div {
                        class: "search-all",
                        id: "search-all",
                        role: "option",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            let q = ui.search_query.peek().trim().to_string();
                            show_all(q);
                        },
                        "Tüm sonuçları göster"
                    }
                }
            }
        }
    }
}

#[component]
fn SearchHit(anime: Anime, cover: String, selected: bool, on_open: EventHandler<i64>) -> Element {
    let id = anime.id;
    let meta = hit_meta(&anime);
    rsx! {
        div {
            class: if selected { "search-hit selected" } else { "search-hit" },
            id: "search-hit-{id}",
            role: "option",
            aria_selected: if selected { "true" } else { "false" },
            onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(id) },
            div { class: "search-hit-cover",
                if !cover.is_empty() {
                    img { src: "{cover}", alt: "" }
                }
            }
            div { class: "search-hit-text",
                span { class: "search-hit-name", "{anime.name}" }
                if !meta.is_empty() {
                    span { class: "search-hit-meta", "{meta}" }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.anime-search { position: relative; z-index: 40; }
.search-pop {
  position: absolute; top: 46px; left: 0; right: 0; z-index: 41;
  background: var(--surface-1); border: 1px solid var(--hairline); border-radius: var(--radius-l);
  box-shadow: var(--shadow-float); display: flex; flex-direction: column; overflow: hidden;
  animation: k-fade-in var(--motion-fast) ease-out;
}
.search-hit { display: flex; align-items: center; gap: 10px; padding: 6px 12px; cursor: pointer; }
.search-hit:hover { background: var(--surface-2); }
.search-hit.selected { background: var(--accent-wash); }
.search-hit-cover { width: 28px; height: 40px; border-radius: 4px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); }
.search-hit-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.search-hit-text { display: flex; flex-direction: column; min-width: 0; flex: 1 1 0px; }
.search-hit-name { font-size: 13px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.search-hit-meta { font-size: 11.5px; color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.search-wait { padding: 12px; }
.search-all { padding: 8px 12px; border-top: 1px solid var(--hairline); color: var(--accent); font-size: 12.5px; cursor: pointer; }
.search-all:hover { background: var(--surface-2); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn anime(movie: bool, eps: i64, status: &str) -> Anime {
        Anime { is_movie: movie, total_episodes: eps, anime_status: status.into(), ..Default::default() }
    }

    #[test]
    fn meta_matches_web() {
        assert_eq!(hit_meta(&anime(true, 1, "Finished")), "Film · Finished");
        assert_eq!(hit_meta(&anime(false, 12, "Currently Airing")), "12 bölüm · Currently Airing");
        assert_eq!(hit_meta(&anime(false, 0, "")), "");
    }

    #[test]
    fn query_is_first_eight_by_name() {
        let q = search_query("naru");
        assert_eq!((q.page, q.count, q.order_by.as_str(), q.descending), (1, 8, "Name", false));
        assert_eq!(q.filters.to_filter_array().len(), 1);
    }
}
