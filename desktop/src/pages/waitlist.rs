//! Waitlist (web `app/waitlist/page.tsx`): henüz yayınlanmamış, beklenen animeler.
//!
//! Plan to Watch'tan ayrıdır (watchlist'te görünmez); anime arşivinde ve tabloda yer alır.
//! Yayın başlayınca ve yeni bölüm çıkınca bildirimler bu listedekilere de gider. Ekleme
//! AniList'te yayınlanmamış animeler arasında aramayla yapılır (arama boşsa en çok beklenenler).

use dioxus::prelude::*;

use crate::anilist::{UpcomingMedia, upcoming_anime};
use crate::components::*;
use crate::models::Anime;
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::anime::{anime_status_tr, format_fuzzy_date, wait_when_text};
use crate::utils::time::sleep_ms;

use super::watchlist::RowAction;

/// Arama sonucunun alt satırı (web: İngilizce ad · format · başlangıç tarihi)
pub fn upcoming_meta(m: &UpcomingMedia) -> String {
    let start = m.start_iso();
    let date = if start.is_empty() { "Tarih belli değil".to_string() } else { format_fuzzy_date(&start) };
    [m.title.english.clone().unwrap_or_default(), m.format.clone().unwrap_or_default(), date]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

#[component]
pub fn WaitlistPage() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut items = use_signal(Vec::<Anime>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut adding = use_signal(|| false);
    let cover_origin = auth.api.origin().to_string();

    let load_auth = auth.clone();
    let load = use_callback(move |_: ()| {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.waitlist().await {
                Ok(list) => {
                    items.set(list);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
            loading.set(false);
        });
    });
    use_hook(move || load.call(()));

    let remove_auth = auth.clone();
    let remove = use_callback(move |a: Anime| {
        let auth = remove_auth.clone();
        spawn(async move {
            match auth.api.remove_waitlist(a.id).await {
                Ok(()) => items.write().retain(|x| x.id != a.id),
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error("Çıkarılamadı");
                }
            }
        });
    });

    // Watchlist'e taşı: Plan to Watch açılır, waitlist'ten çıkar
    let move_auth = auth.clone();
    let move_to_watchlist = use_callback(move |a: Anime| {
        let auth = move_auth.clone();
        spawn(async move {
            let res = async {
                auth.api.add_watchlist(a.id).await?;
                auth.api.remove_waitlist(a.id).await
            }
            .await;
            match res {
                Ok(()) => {
                    items.write().retain(|x| x.id != a.id);
                    ui.success(format!("{} watchlist'e taşındı", a.name));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error("Taşınamadı");
                }
            }
        });
    });

    let open_detail = move |id: i64| {
        ui.open_anime.set(Some(id));
        nav.go(Route::Anime);
    };

    let list = items();
    let count_label = if loading() {
        "Yükleniyor…".to_string()
    } else {
        format!("{} anime bekleniyor · yayın başlayınca bildirim gelir", list.len())
    };

    rsx! {
        div { class: "list-page", id: "waitlist-page",
            div { class: "list-inner narrow",
                div { class: "list-head",
                    div { class: "col",
                        span { class: "list-title", "Waitlist" }
                        span { class: "t-meta muted", id: "waitlist-count", "{count_label}" }
                    }
                    div { class: "grow" }
                    Button { id: "waitlist-add", label: "Yayınlanmamış anime ekle", icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| adding.set(true) }
                }
                if let Some(msg) = error() {
                    div { class: "anime-error list-error", role: "alert", id: "waitlist-error",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { class: "grow", "{msg}" }
                    }
                }
                if loading() {
                    div { class: "col list-skeletons", aria_busy: "true",
                        for i in 0..4 {
                            div { key: "{i}", class: "skeleton list-skeleton" }
                        }
                    }
                } else if list.is_empty() && error.read().is_none() {
                    div { class: "list-empty", id: "waitlist-empty",
                        div { class: "list-empty-icon", Icon { name: IconName::Hourglass, class: "icon-l".to_string() } }
                        div { class: "t-strong", "Waitlist boş" }
                        div { class: "muted list-empty-text", "Henüz yayınlanmamış animeleri ekle; yayın başlayınca haber veririm." }
                        Button { label: "Yayınlanmamış anime ekle", variant: ButtonVariant::Primary, onclick: move |_| adding.set(true) }
                    }
                } else {
                    div { class: "col list-rows", id: "waitlist-list",
                        for (i, a) in list.iter().enumerate() {
                            WaitRow {
                                key: "{a.id}",
                                anime: a.clone(),
                                index: i,
                                cover_origin: cover_origin.clone(),
                                on_open: open_detail,
                                on_move: move |a: Anime| move_to_watchlist.call(a),
                                on_remove: move |a: Anime| remove.call(a),
                            }
                        }
                    }
                }
            }
        }
        if adding() {
            WaitlistAddDialog { on_close: move |_| adding.set(false), on_added: move |_| load.call(()) }
        }
    }
}

#[component]
fn WaitRow(
    anime: Anime,
    index: usize,
    cover_origin: String,
    on_open: EventHandler<i64>,
    on_move: EventHandler<Anime>,
    on_remove: EventHandler<Anime>,
) -> Element {
    let id = anime.id;
    let cover = if anime.cover.is_empty() { String::new() } else { anime.cover_url(&cover_origin) };
    let airing = anime.anime_status == "Currently Airing";
    let when = wait_when_text(&anime);
    let move_item = anime.clone();
    let remove_item = anime.clone();
    rsx! {
        div { class: "wl-row wait-row", id: "wait-row-{index}",
            div { class: "wl-cover", id: "wait-cover-{index}", onclick: move |_| on_open.call(id),
                if !cover.is_empty() {
                    img { src: "{cover}", alt: "" }
                }
            }
            div { class: "wl-body",
                span { class: "wl-name", onclick: move |_| on_open.call(id), "{anime.name}" }
                div { class: "wl-chips",
                    if !anime.anime_status.is_empty() {
                        span { class: if airing { "wl-chip airing" } else { "wl-chip" }, "{anime_status_tr(&anime.anime_status)}" }
                    }
                    span { class: "wait-when", id: "wait-when-{index}", "{when}" }
                }
            }
            div { class: "wl-actions wait-actions",
                if !anime.plan_to_watch {
                    RowAction { id: "wait-move-{index}", icon: IconName::BookmarkAdd, label: "Watchlist'e taşı", tone: "accent",
                        onclick: move |_| on_move.call(move_item.clone()) }
                }
                RowAction { id: "wait-remove-{index}", icon: IconName::Trash, label: "Waitlist'ten çıkar", tone: "danger-hover",
                    onclick: move |_| on_remove.call(remove_item.clone()) }
            }
        }
    }
}

/// Web `AddDialog`: AniList'te yayınlanmamış animeler (400 ms bekleme), "Ekle" ile kayıt açılır
#[component]
fn WaitlistAddDialog(on_close: EventHandler<()>, on_added: EventHandler<()>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut query = use_signal(String::new);
    let mut results = use_signal(Vec::<UpcomingMedia>::new);
    let mut searching = use_signal(|| false);
    let mut adding = use_signal(|| None::<i64>);
    let mut seq = use_signal(|| 0u64);

    let q = query();
    use_effect(use_reactive!(|q| {
        let text = q.trim().to_string();
        let id = *seq.peek() + 1;
        seq.set(id);
        spawn(async move {
            sleep_ms(400).await;
            if *seq.peek() != id {
                return;
            }
            searching.set(true);
            let res = upcoming_anime(&text).await;
            if *seq.peek() != id {
                return;
            }
            match res {
                Ok(list) => results.set(list),
                Err(e) => {
                    tracing::warn!(error = %e, "AniList yayınlanmamış arama başarısız");
                    ui.error("AniList araması başarısız");
                }
            }
            searching.set(false);
        });
    }));

    let add = move |m: UpcomingMedia| {
        let auth = auth.clone();
        adding.set(Some(m.id));
        spawn(async move {
            match auth.api.create_anime(&m.to_anime()).await {
                Ok(()) => {
                    ui.success(format!("{} waitlist'e eklendi", m.name()));
                    on_added.call(());
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message());
                }
            }
            adding.set(None);
        });
    };

    let list = results();
    rsx! {
        Modal { title: "Waitlist'e ekle", id: "waitlist-dialog", on_close: move |_| on_close.call(()),
            footer: rsx! {
                div { class: "grow" }
                Button { id: "waitlist-dialog-close", label: "Kapat", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
            },
            TextField {
                id: "waitlist-search",
                label: "Yayınlanmamış animelerde ara",
                placeholder: "Boş bırakırsan en çok beklenenler listelenir",
                value: query(),
                on_input: move |v: String| query.set(v),
                trailing: if searching() { Some(rsx! { div { class: "anilist-spin static", Icon { name: IconName::Sync, class: "icon-s spin".to_string() } } }) } else { None },
            }
            div { class: "col wait-results", id: "waitlist-results",
                for (i, m) in list.iter().enumerate() {
                    {
                        let busy = adding() == Some(m.id);
                        let thumb = m.thumb();
                        let meta = upcoming_meta(m);
                        let item = m.clone();
                        let mut add = add.clone();
                        rsx! {
                            div { key: "{m.id}", class: "wait-result", id: "wait-result-{i}",
                                if !thumb.is_empty() {
                                    div { class: "wait-result-cover", img { src: "{thumb}", alt: "" } }
                                }
                                div { class: "wl-body",
                                    span { class: "t-strong ellipsis", "{m.name()}" }
                                    span { class: "t-meta muted ellipsis", "{meta}" }
                                }
                                Button {
                                    id: "wait-result-add-{i}",
                                    label: if busy { "Ekleniyor…" } else { "Ekle" },
                                    disabled: busy,
                                    onclick: move |_| add(item.clone()),
                                }
                            }
                        }
                    }
                }
                if !searching() && list.is_empty() {
                    div { class: "muted t-meta", id: "waitlist-noresult", "Sonuç yok." }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.list-inner.narrow { max-width: 960px; }
.list-rows { gap: 10px; }
.wait-row { padding-left: var(--space-3); }
.wait-row:hover { background: var(--surface-2); }
.wait-row:hover .wl-actions { opacity: 1; }
.wl-chip.airing { background: rgba(52, 211, 153, 0.16); color: #34D399; }
.wait-when { font-size: 12.5px; color: var(--text-muted); }
.wait-actions { opacity: 1; }
.wait-results { gap: var(--space-2); margin-top: var(--space-3); }
.wait-result { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: 10px; border: 1px solid var(--hairline); }
.wait-result-cover { width: 44px; height: 62px; border-radius: 6px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); }
.wait-result-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.anilist-spin.static { position: static; }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anilist::{FuzzyDate, UpcomingTitle};

    #[test]
    fn upcoming_meta_like_web() {
        let mut m = UpcomingMedia {
            title: UpcomingTitle { romaji: Some("A".into()), english: Some("A EN".into()) },
            format: Some("TV".into()),
            start_date: Some(FuzzyDate { year: Some(2027), month: Some(1), day: None }),
            ..Default::default()
        };
        assert_eq!(upcoming_meta(&m), "A EN · TV · Ocak 2027");
        m.title.english = None;
        m.start_date = None;
        assert_eq!(upcoming_meta(&m), "TV · Tarih belli değil");
    }
}
