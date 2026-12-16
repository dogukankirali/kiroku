//! Ana Sayfa (web `app/page.tsx`): tarihli karşılama, iki sayaç (arşivdeki anime, Watchlist'te
//! bekleyen), sıradaki ilk 6 izleme ve Kütüphane kısayolları. Metinler web'dekiyle aynı.

use chrono::{Datelike, Local, NaiveDate, Weekday};
use dioxus::prelude::*;

use crate::api::anime::{AnimeFilters, AnimeQuery};
use crate::api::lists::WatchlistItem;
use crate::components::*;
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::use_nav;

const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/// Web `navSections` "Kütüphane" öğeleri ve açıklamaları
const LIBRARY: [(Route, &str); 6] = [
    (Route::Anime, "İzlediğin ve izleyeceğin animeler"),
    (Route::Manga, "Okuma listen"),
    (Route::Books, "Kitap arşivin"),
    (Route::Series, "Dizi takibi"),
    (Route::Movies, "Film arşivin"),
    (Route::Library, "Fiziksel ciltlerin"),
];

/// "Çarşamba 16 Aralık" (web `toLocaleDateString("tr-TR", { weekday: "long", day, month: "long" })`)
pub fn long_date_tr(d: NaiveDate) -> String {
    let weekday = match d.weekday() {
        Weekday::Mon => "Pazartesi",
        Weekday::Tue => "Salı",
        Weekday::Wed => "Çarşamba",
        Weekday::Thu => "Perşembe",
        Weekday::Fri => "Cuma",
        Weekday::Sat => "Cumartesi",
        Weekday::Sun => "Pazar",
    };
    format!("{} {} {weekday}", d.day(), MONTHS[d.month0() as usize])
}

#[component]
pub fn HomePage() -> Element {
    let auth = use_auth();
    let mut nav = use_nav();
    let mut anime_count = use_signal(|| None::<usize>);
    let mut watchlist = use_signal(|| None::<Vec<WatchlistItem>>);
    let origin = auth.api.origin().to_string();
    let username = auth.user().map(|u| u.username).unwrap_or_default();

    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            let q = AnimeQuery { page: 1, count: 1, order_by: "Name".into(), descending: false, filters: AnimeFilters::default() };
            let n = match auth.api.anime_table(&q).await {
                Ok(p) => p.pagination.total_item_count,
                Err(e) => {
                    auth.handle_error(&e);
                    0
                }
            };
            anime_count.set(Some(n));
        });
        let auth = load_auth.clone();
        spawn(async move {
            let list = auth.api.watchlist().await.unwrap_or_default();
            watchlist.set(Some(list));
        });
    });

    let date = long_date_tr(Local::now().date_naive());
    let greeting = if username.is_empty() { "Hoş geldin".to_string() } else { format!("Tekrar hoş geldin, {username}") };
    let wl = watchlist();
    let wl_count = wl.as_ref().map(|l| l.len());

    rsx! {
        div { class: "home-page", id: "home-page",
            div { class: "home-inner",
                div { class: "home-hero",
                    span { class: "home-date", "{date}" }
                    span { class: "home-greeting", id: "home-greeting", "{greeting}" }
                    span { class: "home-lead", "Anime, manga, kitap ve dizilerini tek yerden takip et. Watchlist'in tarayıcı eklentisiyle otomatik güncellenir." }
                }
                div { class: "home-stats",
                    HomeStat { id: "home-stat-anime", label: "Arşivdeki anime", value: anime_count(), on_open: move |_| nav.go(Route::Anime) }
                    HomeStat { id: "home-stat-watchlist", label: "Watchlist'te bekleyen", value: wl_count, on_open: move |_| nav.go(Route::Watchlist) }
                }
                div { class: "home-section-head",
                    span { class: "home-section", "Sıradaki izlemeler" }
                    div { class: "home-more", id: "home-watchlist-all", role: "button", tabindex: "0", onclick: move |_| nav.go(Route::Watchlist),
                        "Tümünü gör"
                        Icon { name: IconName::Forward, class: "icon-s".to_string() }
                    }
                }
                div { class: "home-queue", id: "home-queue",
                    match wl {
                        None => rsx! { for i in 0..6 { div { key: "{i}", class: "skeleton home-cover-sk" } } },
                        Some(list) if list.is_empty() => rsx! {
                            span { class: "home-empty muted", "Watchlist'in boş. Anime arşivinden ya da eklentiden ekleyebilirsin." }
                        },
                        Some(list) => rsx! {
                            for (i, item) in list.into_iter().take(6).enumerate() {
                                {
                                    let cover = if item.anime.cover.is_empty() { String::new() } else { item.anime.cover_url(&origin) };
                                    rsx! {
                                        div { key: "{item.id}", class: "home-queue-item", role: "link", onclick: move |_| nav.go(Route::Watchlist),
                                            div { class: "home-cover",
                                                if !cover.is_empty() { img { src: "{cover}", alt: "" } }
                                                span { class: "home-rank", "{i + 1}" }
                                            }
                                            span { class: "home-queue-name ellipsis", "{item.anime.name}" }
                                        }
                                    }
                                }
                            }
                        },
                    }
                }
                span { class: "home-section home-section-solo", "Kütüphane" }
                div { class: "home-library",
                    for (route, desc) in LIBRARY {
                        div { key: "{route.label()}", class: "home-tile", role: "link", tabindex: "0",
                            onclick: move |_| nav.go(route),
                            onkeydown: move |e: KeyboardEvent| if crate::components::button::is_activation_key(&e) { nav.go(route) },
                            div { class: "home-tile-icon", Icon { name: route.icon() } }
                            div { class: "row home-tile-foot",
                                div { class: "col grow",
                                    span { class: "home-tile-label", "{route.label()}" }
                                    span { class: "home-tile-desc", "{desc}" }
                                }
                                span { class: "home-tile-go", Icon { name: IconName::Forward, class: "icon-s".to_string() } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn HomeStat(#[props(into)] id: String, #[props(into)] label: String, value: Option<usize>, on_open: EventHandler<()>) -> Element {
    rsx! {
        div { id, class: "home-stat", role: "link", tabindex: "0", onclick: move |_| on_open.call(()),
            span { class: "home-stat-label", "{label}" }
            if let Some(v) = value {
                span { class: "home-stat-value", "{v}" }
            } else {
                div { class: "skeleton home-stat-sk" }
            }
        }
    }
}

pub const CSS: &str = r#"
.home-page { flex-grow: 1; min-height: 0; overflow-y: auto; }
.home-inner { max-width: 1180px; margin: 0 auto; padding: var(--space-5) var(--space-6) 48px; display: flex; flex-direction: column; }
.home-hero {
  display: flex; flex-direction: column; padding: 32px; margin-bottom: 24px; border-radius: 20px; border: 1px solid var(--hairline);
  background: radial-gradient(120% 140% at 0% 0%, var(--accent-wash) 0%, transparent 55%), var(--surface-1);
}
.home-date { font-size: 12.5px; color: var(--text-muted); margin-bottom: 4px; }
.home-greeting { font-size: 30px; font-weight: 700; letter-spacing: -0.025em; color: var(--text); margin-bottom: 8px; }
.home-lead { color: var(--text-muted); max-width: 520px; line-height: 1.5; }
.home-stats { display: grid; grid-template-columns: 1fr 1fr; max-width: 640px; gap: 16px; margin-bottom: 32px; }
.home-stat { padding: 20px; border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); cursor: pointer; display: flex; flex-direction: column; }
.home-stat:hover { border-color: var(--accent); }
.home-stat-label { font-size: 12.5px; color: var(--text-muted); margin-bottom: 8px; }
.home-stat-value { font-size: 32px; font-weight: 700; letter-spacing: -0.03em; line-height: 1.1; color: var(--text); }
.home-stat-sk { width: 60px; height: 36px; border-radius: 8px; }
.home-section-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
.home-section { font-weight: 700; font-size: 17px; color: var(--text); }
.home-section-solo { margin-bottom: 12px; }
.home-more { display: flex; align-items: center; gap: 4px; font-size: 13px; color: var(--accent-soft); cursor: pointer; padding: 4px 8px; border-radius: 6px; }
.home-more:hover { background: var(--surface-2); }
.home-queue { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 16px; margin-bottom: 32px; }
.home-cover-sk { aspect-ratio: 2 / 3; border-radius: 14px; }
.home-queue-item { display: flex; flex-direction: column; cursor: pointer; min-width: 0; }
.home-cover { position: relative; aspect-ratio: 2 / 3; border-radius: 14px; overflow: hidden; background: var(--surface-1); margin-bottom: 8px; }
.home-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.home-queue-item:hover .home-cover { outline: 2px solid var(--accent); }
.home-rank {
  position: absolute; top: 8px; left: 8px; min-width: 24px; height: 24px; padding: 0 6px; border-radius: 8px;
  display: flex; align-items: center; justify-content: center; font-size: 12px; font-weight: 700; color: #fff; background: rgba(10, 10, 14, 0.75);
}
.home-queue-name { font-size: 13px; font-weight: 500; color: var(--text); }
.home-empty { grid-column: 1 / -1; font-size: 14px; }
.home-library { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; }
.home-tile { display: flex; flex-direction: column; gap: 16px; padding: 20px; border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); cursor: pointer; }
.home-tile:hover { border-color: var(--accent); }
.home-tile-icon { width: 42px; height: 42px; border-radius: 12px; display: flex; align-items: center; justify-content: center; color: var(--accent-soft); background: var(--accent-wash); }
.home-tile-foot { align-items: center; }
.home-tile-label { font-weight: 600; color: var(--text); }
.home-tile-desc { font-size: 12.5px; color: var(--text-muted); }
.home-tile-go { color: var(--text-muted); opacity: 0; display: flex; }
.home-tile:hover .home-tile-go { opacity: 1; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_date_matches_tr_locale() {
        assert_eq!(long_date_tr(NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()), "16 Aralık Çarşamba");
        assert_eq!(long_date_tr(NaiveDate::from_ymd_opt(2027, 1, 3).unwrap()), "3 Ocak Pazar");
    }
}
