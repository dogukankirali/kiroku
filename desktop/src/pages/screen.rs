//! Diziler ve filmler (web `components/screen/ScreenLibrary.tsx`, `ScreenEditorDialog.tsx`,
//! `ScreenDetail.tsx`): aynı filtrelenmiş, sayfalı liste üzerinde kart ve tablo görünümü; IMDb
//! aramasıyla ekleme, elle giriş, düzenleme; ayrıntı sayfası.
//!
//! Filtreler, sıralamalar, sütunlar ve metinler web'dekiyle aynı. Görünüm seçimi (kart/tablo) bu
//! bilgisayarın tercihlerinde saklanır (web `localStorage.kirokuSeriesView` / `kirokuMoviesView`).

use dioxus::prelude::*;

use crate::api::screen::*;
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::anime::format_watch_date;
use crate::utils::time::sleep_ms;

const SORT_OPTIONS: [(&str, &str); 8] = [
    ("name", "Ad"),
    ("year", "Yıl"),
    ("watch-status", "İzleme durumu"),
    ("progress", "İzleme ilerlemesi"),
    ("score", "Puanım"),
    ("imdb-rating", "IMDb puanı"),
    ("updated", "Son güncellenen"),
    ("added", "Son eklenen"),
];

/// Tablo sütunları: (anahtar, başlık, sıralama, sağa yaslı, yalnızca dizi)
const COLUMNS: [(&str, &str, &str, bool, bool); 8] = [
    ("name", "Ad", "name", false, false),
    ("year", "Yıl", "year", false, false),
    ("status", "Yayın", "status", false, true),
    ("watchStatus", "Durumum", "watch-status", false, false),
    ("progress", "Bölüm", "progress", true, true),
    ("score", "Puanım", "score", true, false),
    ("imdb", "IMDb", "imdb-rating", true, false),
    ("genres", "Türler", "", false, false),
];

pub fn route_of(kind: ScreenKind) -> Route {
    match kind {
        ScreenKind::Series => Route::Series,
        ScreenKind::Movie => Route::Movies,
    }
}

fn detail_route(kind: ScreenKind, id: i64) -> Route {
    match kind {
        ScreenKind::Series => Route::SeriesDetail(id),
        ScreenKind::Movie => Route::MovieDetail(id),
    }
}

fn kind_icon(kind: ScreenKind) -> IconName {
    if kind.is_series() { IconName::Series } else { IconName::Movie }
}

pub(crate) fn count_text(v: i64) -> String {
    if v <= 0 { String::new() } else { v.to_string() }
}

#[component]
pub(crate) fn LabeledDropdown(#[props(into)] label: String, children: Element) -> Element {
    rsx! {
        div { class: "textfield se-dd",
            div { class: "textfield-label", span { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" } }
            {children}
        }
    }
}

pub(crate) fn num_text(v: f64) -> String {
    if v <= 0.0 {
        String::new()
    } else if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

#[component]
pub fn WatchStatusChip(status: String) -> Element {
    let Some(label) = watch_status_label(&status) else { return rsx! {} };
    let color = watch_status_color(&status);
    rsx! { span { class: "ws-chip", style: "color: {color}; border-color: {color};", "{label}" } }
}

#[component]
pub fn ScreenLibraryPage(kind: ScreenKind) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let text = kind_text(kind);
    let is_series = kind.is_series();
    let mut query = use_signal(ScreenQuery::default);
    let mut search = use_signal(String::new);
    let mut data = use_signal(Vec::<ScreenTitle>::new);
    let mut pages = use_signal(|| 0usize);
    let mut total = use_signal(|| 0usize);
    let mut genres = use_signal(Vec::<String>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    // None: kapalı, Some(None): yeni kayıt, Some(Some(t)): düzenleme
    let mut editing = use_signal(|| None::<Option<ScreenTitle>>);
    let mut reload = use_signal(|| 0u32);
    let grid_view = if is_series { prefs.read().series_grid_view } else { prefs.read().movies_grid_view };

    // Arama 300 ms gecikmeyle sorguya yansır
    let mut search_gen = use_signal(|| 0u64);
    let on_search = move |v: String| {
        search.set(v.clone());
        let g = *search_gen.peek() + 1;
        search_gen.set(g);
        spawn(async move {
            sleep_ms(300).await;
            if *search_gen.peek() == g && query.peek().q != v {
                let mut q = query.write();
                q.q = v;
                q.page = 1;
            }
        });
    };

    let load_auth = auth.clone();
    use_effect(move || {
        let q = query();
        let _ = reload();
        let auth = load_auth.clone();
        loading.set(true);
        spawn(async move {
            match auth.api.screen_list(kind, &q).await {
                Ok(p) => {
                    data.set(p.data);
                    pages.set(p.pagination.pages);
                    total.set(p.pagination.total);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("Liste alınamadı: {}", e.user_message())));
                }
            }
            loading.set(false);
        });
    });
    let genre_auth = auth.clone();
    use_effect(move || {
        let _ = reload();
        let auth = genre_auth.clone();
        spawn(async move {
            if let Ok(g) = auth.api.screen_genres(kind).await {
                genres.set(g);
            }
        });
    });

    let mut patch = move |f: Box<dyn FnOnce(&mut ScreenQuery)>| {
        let mut q = query.write();
        f(&mut q);
        q.page = 1;
    };

    let ptw_auth = auth.clone();
    let toggle_ptw = use_callback(move |t: ScreenTitle| {
        let auth = ptw_auth.clone();
        spawn(async move {
            match auth.api.screen_update(kind, t.id, &serde_json::json!({ "planToWatch": !t.plan_to_watch })).await {
                Ok(u) => {
                    let list: Vec<ScreenTitle> = data.peek().iter().map(|x| if x.id == u.id { u.clone() } else { x.clone() }).collect();
                    data.set(list);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message());
                }
            }
        });
    });
    let open = use_callback(move |t: ScreenTitle| nav.go(detail_route(kind, t.id)));
    let edit = use_callback(move |t: ScreenTitle| editing.set(Some(Some(t))));

    let q = query();
    let list = data();
    let busy = loading();
    let count_label = if busy { "Yükleniyor…".to_string() } else { format!("{} {}", total(), text.one) };
    let ws_options: Vec<MenuOption> = std::iter::once(MenuOption::new("", "Durumum: hepsi"))
        .chain(WATCH_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v)))
        .chain(std::iter::once(MenuOption::new("NONE", "Durum yok")))
        .collect();
    let st_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "Yayın: hepsi")).chain(SERIES_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let genre_options: Vec<MenuOption> = genres().iter().map(|g| MenuOption::new(g.clone(), g.clone())).collect();
    let sort_options: Vec<MenuOption> =
        SORT_OPTIONS.iter().filter(|(k, _)| is_series || *k != "progress").map(|(k, v)| MenuOption::new(*k, *v)).collect();
    let page_id = if is_series { "series-page" } else { "movies-page" };

    rsx! {
        div { class: "anime-page", id: "{page_id}",
            div { class: "anime-head",
                div { class: "col",
                    span { class: "anime-title", "{text.title}" }
                    span { class: "t-meta muted", id: "screen-count", "{count_label}" }
                }
                div { class: "grow" }
                Button { id: "screen-add", label: text.add, icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                div { class: "view-toggle", role: "group", aria_label: "Görünüm",
                    div { class: if grid_view { "view-btn active" } else { "view-btn" }, id: "screen-view-grid", role: "button", title: "Izgara",
                        onclick: move |_| { let mut p = prefs.write(); if is_series { p.series_grid_view = true } else { p.movies_grid_view = true } },
                        Icon { name: IconName::Grid, class: "icon-s".to_string() } }
                    div { class: if !grid_view { "view-btn active" } else { "view-btn" }, id: "screen-view-table", role: "button", title: "Tablo",
                        onclick: move |_| { let mut p = prefs.write(); if is_series { p.series_grid_view = false } else { p.movies_grid_view = false } },
                        Icon { name: IconName::List, class: "icon-s".to_string() } }
                }
            }
            div { class: "screen-filters",
                SearchInput { id: "screen-search", value: search(), placeholder: "Ara", on_input: on_search, width: 200.0 }
                Dropdown { id: "screen-ws", label: "Durumum", value: q.watch_status.clone(), options: ws_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.watch_status = v)) }
                if is_series {
                    Dropdown { id: "screen-status", label: "Yayın", value: q.status.clone(), options: st_options,
                        on_change: move |v: String| patch(Box::new(move |q| q.status = v)) }
                }
                div { class: "screen-genres",
                    ComboBox { id: "screen-genre", label: "", placeholder: "Tür", multiple: true, options: genre_options, selected: q.genres.clone(),
                        on_change: move |v: Vec<String>| patch(Box::new(move |q| q.genres = v)) }
                }
                div { class: if q.mine { "scr-chip on" } else { "scr-chip" }, id: "screen-mine", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.mine = !q.mine)), "Listemdekiler" }
                div { class: if q.ptw { "scr-chip on" } else { "scr-chip" }, id: "screen-ptw", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.ptw = !q.ptw)), "Plan to Watch" }
                Dropdown { id: "screen-sort", label: "Sırala", icon: IconName::Sort, value: q.sort.clone(), options: sort_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.sort = v)) }
                IconButton { id: "screen-sort-dir", icon: if q.desc { IconName::ArrowDown } else { IconName::ArrowUp },
                    label: if q.desc { "Azalan" } else { "Artan" },
                    onclick: move |_| patch(Box::new(|q| q.desc = !q.desc)) }
            }
            div { class: "screen-body",
                if let Some(msg) = error() {
                    div { class: "screen-error",
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| reload += 1 }
                    }
                }
                if busy && list.is_empty() {
                    div { class: "screen-grid", for i in 0..12 { div { key: "{i}", class: "skeleton screen-card-sk" } } }
                } else if list.is_empty() && error().is_none() {
                    div { class: "screen-empty", id: "screen-empty",
                        span { class: "screen-empty-icon", Icon { name: kind_icon(kind), class: "icon-l".to_string() } }
                        span { class: "screen-empty-text", "{text.empty}" }
                        Button { label: text.add, variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                    }
                } else if grid_view {
                    div { class: if busy { "screen-grid dim" } else { "screen-grid" }, id: "screen-grid",
                        for t in list.iter().cloned() {
                            TitleCard { key: "{t.id}", t, kind, on_open: open, on_edit: edit, on_toggle_ptw: toggle_ptw }
                        }
                    }
                } else {
                    div { class: if busy { "screen-table dim" } else { "screen-table" }, id: "screen-table",
                        div { class: "st-row st-head",
                            for (key, label, sort, right, series_only) in COLUMNS {
                                if is_series || !series_only {
                                    {
                                        let active = !sort.is_empty() && q.sort == sort;
                                        let arrow = if active { if q.desc { " ↓" } else { " ↑" } } else { "" };
                                        rsx! {
                                            div { key: "{key}", class: format!("st-cell st-{key}{}{}", if right { " right" } else { "" }, if sort.is_empty() { "" } else { " st-sort" }),
                                                onclick: move |_| if !sort.is_empty() {
                                                    let (cur, desc) = { let q = query.peek(); (q.sort.clone(), q.desc) };
                                                    let next_desc = cur == sort && !desc;
                                                    patch(Box::new(move |q| { q.sort = sort.to_string(); q.desc = next_desc; }));
                                                },
                                                "{label}{arrow}"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "st-cell st-actions" }
                        }
                        for t in list.iter().cloned() {
                            TitleRow { key: "{t.id}", t, kind, on_open: open, on_edit: edit, on_toggle_ptw: toggle_ptw }
                        }
                    }
                }
                if pages() > 1 {
                    div { class: "screen-pages",
                        Pagination { page: q.page, total_pages: pages(), on_change: move |p: usize| query.write().page = p }
                    }
                }
            }
            if let Some(t) = editing() {
                ScreenEditor { kind, title: t, on_close: move |_| editing.set(None), on_saved: move |t: ScreenTitle| {
                    editing.set(None);
                    ui.success(format!("“{}” kaydedildi", t.name));
                    reload += 1;
                } }
            }
        }
    }
}

#[component]
fn TitleCard(
    t: ScreenTitle,
    kind: ScreenKind,
    on_open: Callback<ScreenTitle>,
    on_edit: Callback<ScreenTitle>,
    on_toggle_ptw: Callback<ScreenTitle>,
) -> Element {
    let pct = if kind.is_series() { t.progress() * 100.0 } else { 0.0 };
    let badge = if t.score > 0.0 {
        Some(num_text(t.score))
    } else if t.imdb_rating > 0.0 {
        Some(format!("IMDb {}", num_text(t.imdb_rating)))
    } else {
        None
    };
    let sub = t.subline(kind);
    let (t1, t2, t3) = (t.clone(), t.clone(), t.clone());
    rsx! {
        div { class: "screen-card",
            div { class: "screen-cover", role: "link", onclick: move |_| on_open.call(t1.clone()),
                if !t.cover.is_empty() {
                    img { src: "{t.cover}", alt: "" }
                } else {
                    div { class: "screen-cover-empty", Icon { name: kind_icon(kind), class: "icon-l".to_string() } }
                }
                if let Some(b) = badge {
                    span { class: "screen-badge", Icon { name: IconName::StarFilled, class: "icon-s".to_string() } "{b}" }
                }
                div { class: "screen-card-actions", onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    Tooltip { text: if t.plan_to_watch { "İzleyeceklerimden çıkar" } else { "İzleyeceklerime ekle" }, placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Plan to Watch",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_toggle_ptw.call(t2.clone()) },
                            Icon { name: if t.plan_to_watch { IconName::BookmarkFilled } else { IconName::Watchlist }, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "Düzenle", placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Düzenle",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_edit.call(t3.clone()) },
                            Icon { name: IconName::Edit, class: "icon-s".to_string() }
                        }
                    }
                }
                if pct > 0.0 {
                    div { class: "screen-progress", div { class: "screen-progress-fill", style: "width: {pct}%;" } }
                }
            }
            div { class: "screen-card-body",
                span { class: "screen-card-name", title: "{t.name}", "{t.name}" }
                span { class: "screen-card-sub", "{sub}" }
                div { class: "screen-card-foot", WatchStatusChip { status: t.watch_status.clone() } }
            }
        }
    }
}

#[component]
fn TitleRow(
    t: ScreenTitle,
    kind: ScreenKind,
    on_open: Callback<ScreenTitle>,
    on_edit: Callback<ScreenTitle>,
    on_toggle_ptw: Callback<ScreenTitle>,
) -> Element {
    let is_series = kind.is_series();
    let (t1, t2, t3) = (t.clone(), t.clone(), t.clone());
    let year = if t.year.is_empty() { "—".to_string() } else { t.year.clone() };
    let status = series_status_label(&t.status)
        .map(str::to_string)
        .unwrap_or_else(|| if t.status.is_empty() { "—".into() } else { t.status.clone() });
    let score = if t.score > 0.0 { num_text(t.score) } else { "—".into() };
    let imdb = if t.imdb_rating > 0.0 { format!("{:.1}", t.imdb_rating) } else { "—".into() };
    rsx! {
        div { class: "st-row", role: "link", onclick: move |_| on_open.call(t1.clone()),
            div { class: "st-cell st-name",
                if !t.cover.is_empty() { img { class: "st-thumb", src: "{t.cover}", alt: "" } }
                div { class: "col st-name-text",
                    span { class: "st-title ellipsis", "{t.name}" }
                    if !t.original_name.is_empty() { span { class: "st-orig ellipsis", "{t.original_name}" } }
                }
            }
            div { class: "st-cell st-year", "{year}" }
            if is_series { div { class: "st-cell st-status", "{status}" } }
            div { class: "st-cell st-watchStatus", WatchStatusChip { status: t.watch_status.clone() } }
            if is_series { div { class: "st-cell st-progress right", "{progress_text(t.episodes_watched, t.total_episodes)}" } }
            div { class: "st-cell st-score right", "{score}" }
            div { class: "st-cell st-imdb right", "{imdb}" }
            div { class: "st-cell st-genres", GenreChips { genres: t.genres.join(", "), max: 3, align_start: true } }
            div { class: "st-cell st-actions", onclick: move |e: MouseEvent| e.stop_propagation(), onmousedown: move |e: MouseEvent| e.stop_propagation(),
                IconButton { icon: if t.plan_to_watch { IconName::BookmarkFilled } else { IconName::Watchlist }, label: "Plan to Watch", onclick: move |_| on_toggle_ptw.call(t2.clone()) }
                IconButton { icon: IconName::Edit, label: "Düzenle", onclick: move |_| on_edit.call(t3.clone()) }
            }
        }
    }
}

// ---------- ekleme / düzenleme ----------

pub(crate) fn parse_num(v: &str) -> f64 {
    v.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0)
}

pub(crate) fn parse_count(v: &str) -> i64 {
    v.trim().parse::<i64>().unwrap_or(0).max(0)
}

pub(crate) fn split_genres(v: &str) -> Vec<String> {
    v.split(',').map(|g| g.trim().to_string()).filter(|g| !g.is_empty()).collect()
}

pub(crate) fn norm_num(v: &str) -> String {
    num_text(parse_num(v))
}

pub(crate) fn norm_count(v: &str) -> String {
    count_text(parse_count(v))
}

pub(crate) fn norm_genres(v: &str) -> String {
    split_genres(v).join(", ")
}

pub(crate) fn score_error(v: f64) -> Option<String> {
    (!(0.0..=10.0).contains(&v)).then(|| "0 ile 10 arasında olmalı".to_string())
}

#[component]
pub fn ScreenEditor(
    kind: ScreenKind,
    title: Option<ScreenTitle>,
    on_close: EventHandler<()>,
    on_saved: EventHandler<ScreenTitle>,
) -> Element {
    let auth = use_auth();
    let is_admin = auth.is_admin();
    let is_new = title.is_none();
    let is_series = kind.is_series();
    let text = kind_text(kind);
    let initial = title.clone().unwrap_or_default();
    let existing_id = initial.id;
    let mut form = use_signal(|| initial.clone());
    let mut search = use_signal(String::new);
    let mut results = use_signal(Vec::<ImdbHit>::new);
    let mut searching = use_signal(|| false);
    let mut loading_pick = use_signal(|| false);
    let mut picked = use_signal(|| !is_new);
    let mut show_catalog = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut search_gen = use_signal(|| 0u64);

    let search_auth = auth.clone();
    let on_search = move |v: String| {
        search.set(v.clone());
        let g = *search_gen.peek() + 1;
        search_gen.set(g);
        if v.trim().chars().count() < 2 {
            return;
        }
        let auth = search_auth.clone();
        spawn(async move {
            sleep_ms(400).await;
            if *search_gen.peek() != g {
                return;
            }
            searching.set(true);
            match auth.api.imdb_search(kind, v.trim()).await {
                Ok(r) if *search_gen.peek() == g => {
                    results.set(r);
                    error.set(None);
                }
                Ok(_) => {}
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("IMDb araması başarısız: {}", e.user_message())));
                }
            }
            searching.set(false);
        });
    };

    let pick_auth = auth.clone();
    let pick = use_callback(move |hit: ImdbHit| {
        if *loading_pick.peek() {
            return;
        }
        loading_pick.set(true);
        let auth = pick_auth.clone();
        spawn(async move {
            match auth.api.imdb_details(&hit.imdb_id).await {
                Ok(d) => {
                    let mut f = form.peek().clone();
                    // Kullanıcı alanları korunur, katalog alanları IMDb'den
                    f.name = d.name;
                    f.original_name = d.original_name;
                    f.year = d.year;
                    f.status = d.status;
                    f.total_seasons = d.total_seasons;
                    f.total_episodes = d.total_episodes;
                    f.runtime = d.runtime;
                    f.genres = d.genres;
                    f.director = d.director;
                    f.actors = d.actors;
                    f.plot = d.plot;
                    f.cover = d.cover;
                    f.imdb_id = if d.imdb_id.is_empty() { hit.imdb_id.clone() } else { d.imdb_id };
                    f.imdb_rating = d.imdb_rating;
                    form.set(f);
                    picked.set(true);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("IMDb ayrıntıları alınamadı: {}", e.user_message())));
                }
            }
            loading_pick.set(false);
        });
    });

    let save_auth = auth.clone();
    let save = use_callback(move |_: ()| {
        if *saving.peek() {
            return;
        }
        let f = form.peek().clone();
        if f.name.trim().is_empty() {
            error.set(Some("Ad boş olamaz".into()));
            return;
        }
        if score_error(f.score).is_some() || score_error(f.imdb_rating).is_some() {
            error.set(Some("Puanlar 0 ile 10 arasında olmalı".into()));
            return;
        }
        saving.set(true);
        let auth = save_auth.clone();
        spawn(async move {
            let body = save_body(&f, is_new || is_admin);
            let res =
                if is_new { auth.api.screen_create(kind, &body).await } else { auth.api.screen_update(kind, existing_id, &body).await };
            match res {
                Ok(t) => on_saved.call(t),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
            saving.set(false);
        });
    });

    let f = form();
    let modal_title = if is_new { text.add.to_string() } else { f.name.clone() };
    let st_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "—")).chain(SERIES_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let ws_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "—")).chain(WATCH_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let summary = [
        f.year.clone(),
        if is_series && f.total_seasons > 0 { format!("{} sezon", f.total_seasons) } else { f.runtime.clone() },
        if f.imdb_rating > 0.0 { format!("IMDb {}", num_text(f.imdb_rating)) } else { String::new() },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let ep_label = if f.total_episodes > 0 { format!("İzlenen bölüm / {}", f.total_episodes) } else { "İzlenen bölüm".to_string() };
    let is_picked = picked();

    macro_rules! field {
        ($id:expr, $label:expr, $get:expr, $set:expr) => {
            rsx! { TextField { id: $id, label: $label, value: $get, on_input: move |v: String| { let mut w = form.write(); ($set)(&mut *w, v) } } }
        };
    }

    rsx! {
        Modal { title: modal_title, id: "screen-editor", on_close: move |_| on_close.call(()),
            footer: rsx! {
                if is_new && is_picked {
                    Button { label: "Geri", variant: ButtonVariant::Ghost, onclick: move |_| picked.set(false) }
                }
                Button { label: "Vazgeç", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "screen-save", label: if saving() { "Kaydediliyor…" } else { "Kaydet" }, variant: ButtonVariant::Primary,
                    disabled: !is_picked || saving(), onclick: move |_| save(()) }
            },
            div { class: "col gap-3",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                if is_new && !is_picked {
                    div { class: "col gap-3",
                        TextField { id: "imdb-search", label: "IMDb'de ara", value: search(), autofocus: true, on_input: on_search,
                            trailing: if searching() || loading_pick() { Some(rsx! { span { class: "spinner" } }) } else { None } }
                        div { class: "imdb-results", id: "imdb-results",
                            for r in results() {
                                {
                                    let meta = [r.year.clone(), r.imdb_id.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                                    let hit = r.clone();
                                    rsx! {
                                        div { key: "{r.imdb_id}", class: "imdb-hit", role: "button", onclick: move |_| pick(hit.clone()),
                                            if !r.cover.is_empty() { img { src: "{r.cover}", alt: "" } }
                                            div { class: "col pf-fill",
                                                span { class: "imdb-hit-name ellipsis", "{r.name}" }
                                                span { class: "imdb-hit-meta ellipsis", "{meta}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "row",
                            Button { id: "screen-manual", label: "Elle gir", variant: ButtonVariant::Ghost, onclick: move |_| {
                                let name = search.peek().clone();
                                form.set(ScreenTitle { name, ..Default::default() });
                                error.set(None);
                                picked.set(true);
                                show_catalog.set(true);
                            } }
                        }
                    }
                }
                if is_picked {
                    div { class: "col gap-3",
                        if is_new || is_admin {
                            div { class: "row gap-3",
                                if !f.cover.is_empty() { img { class: "se-cover", src: "{f.cover}", alt: "" } }
                                div { class: "col pf-fill",
                                    span { class: "se-name", "{f.name}" }
                                    span { class: "t-meta muted", "{summary}" }
                                }
                                Button { id: "screen-catalog", label: if show_catalog() { "Gizle" } else { "Katalog bilgisi" }, variant: ButtonVariant::Ghost, onclick: move |_| show_catalog.toggle() }
                            }
                            if show_catalog() {
                                div { class: "se-grid",
                                    {field!("se-name", "Ad", f.name.clone(), |w: &mut ScreenTitle, v| w.name = v)}
                                    {field!("se-orig", "Orijinal ad", f.original_name.clone(), |w: &mut ScreenTitle, v| w.original_name = v)}
                                    TextField { id: "se-year", label: "Yıl", placeholder: if is_series { "2008–2013" } else { "2010" }, value: f.year.clone(), on_input: move |v| form.write().year = v }
                                    if is_series {
                                        LabeledDropdown { label: "Yayın durumu", Dropdown { id: "se-status", label: "—", value: f.status.clone(), options: st_options, on_change: move |v| form.write().status = v } }
                                    } else {
                                        TextField { id: "se-runtime", label: "Süre", placeholder: "148 min", value: f.runtime.clone(), on_input: move |v| form.write().runtime = v }
                                    }
                                    if is_series {
                                        DraftField { id: "se-seasons", label: "Sezon sayısı", value: count_text(f.total_seasons), normalize: Normalizer(norm_count), on_input: move |v: String| form.write().total_seasons = parse_count(&v) }
                                        DraftField { id: "se-total", label: "Toplam bölüm", value: count_text(f.total_episodes), normalize: Normalizer(norm_count), on_input: move |v: String| form.write().total_episodes = parse_count(&v) }
                                    }
                                    DraftField { id: "se-imdb-rating", label: "IMDb puanı (0-10)", value: num_text(f.imdb_rating), normalize: Normalizer(norm_num), error: score_error(f.imdb_rating), on_input: move |v: String| form.write().imdb_rating = parse_num(&v) }
                                    DraftField { id: "se-genres", label: "Türler (virgülle)", value: f.genres.join(", "), normalize: Normalizer(norm_genres),
                                        on_input: move |v: String| form.write().genres = split_genres(&v) }
                                    {field!("se-director", "Yönetmen", f.director.clone(), |w: &mut ScreenTitle, v| w.director = v)}
                                    {field!("se-actors", "Oyuncular", f.actors.clone(), |w: &mut ScreenTitle, v| w.actors = v)}
                                    div { class: "se-wide", {field!("se-cover", "Kapak adresi", f.cover.clone(), |w: &mut ScreenTitle, v| w.cover = v)} }
                                    TextField { id: "se-imdb-id", label: "IMDb ID", placeholder: "tt0903747", value: f.imdb_id.clone(), on_input: move |v: String| form.write().imdb_id = v.trim().to_string() }
                                    div { class: "se-wide", TextField { id: "se-plot", label: "Özet", multiline: true, value: f.plot.clone(), on_input: move |v| form.write().plot = v } }
                                }
                            }
                        }
                        div { class: "se-grid",
                            LabeledDropdown { label: "İzleme durumu", Dropdown { id: "se-ws", label: "—", value: f.watch_status.clone(), options: ws_options, on_change: move |v| form.write().watch_status = v } }
                            DraftField { id: "se-score", label: "Puanım (0-10)", value: num_text(f.score), normalize: Normalizer(norm_num), error: score_error(f.score), on_input: move |v: String| form.write().score = parse_num(&v) }
                            if is_series {
                                div { class: "se-wide",
                                    DraftField { id: "se-watched", label: ep_label, value: count_text(f.episodes_watched), normalize: Normalizer(norm_count),
                                        on_input: move |v: String| form.write().episodes_watched = parse_count(&v) }
                                }
                            }
                            DateField { id: "se-started", label: "Başladım", value: f.started_at.clone(), on_change: move |v| form.write().started_at = v }
                            DateField { id: "se-finished", label: "Bitirdim", value: f.finished_at.clone(), min: if f.started_at.is_empty() { None } else { Some(f.started_at.clone()) }, on_change: move |v| form.write().finished_at = v }
                        }
                        div { class: "row gap-3",
                            Toggle { id: "se-ptw", label: "Plan to Watch", checked: f.plan_to_watch, on_change: move |v| form.write().plan_to_watch = v }
                            span { class: "t-body", "Plan to Watch (izleyeceklerime ekle)" }
                        }
                        TextField { id: "se-notes", label: "Notlar", multiline: true, value: f.notes.clone(), on_input: move |v| form.write().notes = v }
                    }
                }
            }
        }
    }
}

// ---------- ayrıntı ----------

#[component]
pub(crate) fn Info(#[props(into)] label: String, value: String) -> Element {
    if value.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "sd-info",
            span { class: "sd-info-label", "{label}" }
            span { class: "sd-info-value", "{value}" }
        }
    }
}

#[component]
pub fn ScreenDetailPage(kind: ScreenKind, id: i64) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let is_admin = auth.is_admin();
    let text = kind_text(kind);
    let is_series = kind.is_series();
    let mut title = use_signal(|| None::<ScreenTitle>);
    let mut error = use_signal(|| None::<String>);
    let mut editing = use_signal(|| false);
    let mut confirm = use_signal(|| None::<&'static str>);

    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.screen_get(kind, id).await {
                Ok(t) => title.set(Some(t)),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
        });
    });

    let act_auth = auth.clone();
    let run_confirmed = move |what: &'static str| {
        let auth = act_auth.clone();
        spawn(async move {
            if what == "mine" {
                if let Err(e) = auth.api.screen_remove_mine(kind, id).await {
                    error.set(Some(e.user_message()));
                }
                if let Ok(t) = auth.api.screen_get(kind, id).await {
                    title.set(Some(t));
                }
                ui.info("Listenden çıkarıldı");
            } else {
                match auth.api.screen_remove(kind, id).await {
                    Ok(()) => nav.go(route_of(kind)),
                    Err(e) => error.set(Some(e.user_message())),
                }
            }
        });
    };

    let Some(t) = title() else {
        return rsx! {
            div { class: "detail-page", div { class: "detail-inner",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } } else { div { class: "skeleton sd-sk" } }
            } }
        };
    };
    let meta = [t.original_name.clone(), t.year.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let pct = t.progress() * 100.0;
    let link = t.imdb_link.clone();
    let name = t.name.clone();
    rsx! {
        div { class: "detail-page", id: "screen-detail",
            div { class: "detail-inner",
                div { class: "row",
                    Button { label: text.title, icon: IconName::Back, variant: ButtonVariant::Ghost, onclick: move |_| nav.go(route_of(kind)) }
                }
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                div { class: "sd-card sd-hero",
                    if !t.cover.is_empty() {
                        img { class: "sd-cover", src: "{t.cover}", alt: "" }
                    } else {
                        div { class: "sd-cover sd-cover-empty", Icon { name: kind_icon(kind), class: "icon-l".to_string() } }
                    }
                    div { class: "col gap-2 pf-fill",
                        div { class: "row gap-2 sd-title-row",
                            div { class: "col pf-fill",
                                span { class: "sd-name", id: "sd-name", "{t.name}" }
                                if !meta.is_empty() { span { class: "sd-meta", "{meta}" } }
                            }
                            IconButton { id: "sd-edit", icon: IconName::Edit, label: "Düzenle", onclick: move |_| editing.set(true) }
                        }
                        div { class: "row gap-2 wrap",
                            WatchStatusChip { status: t.watch_status.clone() }
                            if is_series && !t.status.is_empty() { span { class: "sd-chip", "{series_status_label(&t.status).unwrap_or(&t.status)}" } }
                            if t.imdb_rating > 0.0 { span { class: "sd-chip", "IMDb {t.imdb_rating:.1}" } }
                            if t.score > 0.0 { span { class: "sd-chip accent", "Puanım {num_text(t.score)}" } }
                            if t.plan_to_watch { span { class: "sd-chip outline", "Plan to Watch" } }
                        }
                        if is_series {
                            div { class: "col gap-1 sd-progress-box",
                                span { class: "t-meta muted", "{progress_text(t.episodes_watched, t.total_episodes)} bölüm izlendi" }
                                if t.total_episodes > 0 {
                                    div { class: "sd-progress", div { class: "sd-progress-fill", style: "width: {pct}%;" } }
                                }
                            }
                        }
                        GenreChips { genres: t.genres.join(", "), max: 12, align_start: true }
                        if !t.plot.is_empty() { span { class: "sd-plot", "{t.plot}" } }
                        if !link.is_empty() {
                            div { class: "row", Button { label: "IMDb'de aç", icon: IconName::External, variant: ButtonVariant::Ghost, onclick: move |_| open_external(&link) } }
                        }
                    }
                }
                div { class: "sd-columns",
                    div { class: "sd-card pf-fill",
                        span { class: "sd-card-title", "Bilgiler" }
                        Info { label: "Yıl", value: t.year.clone() }
                        if is_series { Info { label: "Sezon", value: if t.total_seasons > 0 { t.total_seasons.to_string() } else { String::new() } } }
                        if is_series { Info { label: "Bölüm", value: if t.total_episodes > 0 { t.total_episodes.to_string() } else { String::new() } } }
                        Info { label: "Süre", value: t.runtime.clone() }
                        Info { label: "Yönetmen", value: t.director.clone() }
                        Info { label: "Oyuncular", value: t.actors.clone() }
                    }
                    div { class: "sd-card pf-fill",
                        span { class: "sd-card-title", "Senin kaydın" }
                        Info { label: "Puan", value: if t.score > 0.0 { num_text(t.score) } else { "Puanlanmadı".into() } }
                        if is_series { Info { label: "İzlenen bölüm", value: progress_text(t.episodes_watched, t.total_episodes) } }
                        Info { label: "Başladım", value: format_watch_date(&t.started_at) }
                        Info { label: "Bitirdim", value: format_watch_date(&t.finished_at) }
                        if !t.notes.is_empty() { span { class: "sd-notes", "{t.notes}" } }
                        div { class: "row gap-2 sd-actions",
                            if t.in_my_list { Button { id: "sd-remove-mine", label: "Listemden çıkar", variant: ButtonVariant::Ghost, onclick: move |_| confirm.set(Some("mine")) } }
                            if is_admin { Button { id: "sd-remove", label: "Katalogdan sil", icon: IconName::Trash, variant: ButtonVariant::Danger, onclick: move |_| confirm.set(Some("catalog")) } }
                        }
                    }
                }
            }
            if editing() {
                ScreenEditor { kind, title: Some(t.clone()), on_close: move |_| editing.set(false), on_saved: move |nt: ScreenTitle| { editing.set(false); title.set(Some(nt)); } }
            }
            if let Some(what) = confirm() {
                ConfirmationDialog {
                    title: if what == "mine" { "Listemden çıkar" } else { "Katalogdan sil" },
                    message: if what == "mine" { format!("“{name}” listenden çıkarılsın mı? (Puan, durum ve notların silinir)") } else { format!("“{name}” katalogdan tamamen silinsin mi?") },
                    confirm_label: if what == "mine" { "Çıkar" } else { "Sil" },
                    destructive: true,
                    on_confirm: move |_| { confirm.set(None); run_confirmed(what) },
                    on_cancel: move |_| confirm.set(None),
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.screen-filters { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 0 var(--space-6) var(--space-3); flex-shrink: 0; position: relative; z-index: 3; background: var(--bg); }
.scr-chip { height: 32px; padding: 0 12px; border-radius: 16px; display: flex; align-items: center; font-size: 13px; font-weight: 500; cursor: pointer; color: var(--text-muted); border: 1px solid var(--hairline); }
.scr-chip:hover { color: var(--text); }
.scr-chip.on { color: var(--on-accent); background: var(--accent); border-color: var(--accent); }
.screen-genres { width: 180px; flex-shrink: 0; }
.screen-body { flex-grow: 1; min-height: 0; overflow-y: auto; padding: var(--space-2) var(--space-6) var(--space-6); }
.screen-error { display: flex; align-items: center; gap: 12px; padding: 10px 12px; margin-bottom: 16px; border-radius: 10px; color: var(--danger); background: rgba(239, 107, 115, 0.1); border: 1px solid rgba(239, 107, 115, 0.3); }
.screen-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 16px; }
.screen-grid.dim, .screen-table.dim { opacity: 0.6; }
.screen-card-sk { aspect-ratio: 2 / 3; border-radius: 14px; }
.screen-card { border-radius: 14px; overflow: hidden; background: var(--surface-1); border: 1px solid var(--hairline); display: flex; flex-direction: column; }
.screen-cover { position: relative; aspect-ratio: 2 / 3; cursor: pointer; background: var(--surface-2); }
.screen-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.screen-cover-empty { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; color: var(--text-faint); }
.screen-badge { position: absolute; top: 8px; left: 8px; height: 22px; padding: 0 8px; border-radius: 11px; display: flex; align-items: center; gap: 3px; font-size: 12px; font-weight: 600; color: #fff; background: rgba(0, 0, 0, 0.65); }
.screen-card-actions { position: absolute; top: 4px; right: 4px; display: flex; gap: 4px; opacity: 0; }
.screen-card:hover .screen-card-actions { opacity: 1; }
.screen-act { width: 30px; height: 30px; border-radius: 15px; display: flex; align-items: center; justify-content: center; color: #fff; background: rgba(0, 0, 0, 0.55); cursor: pointer; }
.screen-act:hover { background: rgba(0, 0, 0, 0.75); }
.screen-progress { position: absolute; left: 0; right: 0; bottom: 0; height: 4px; background: rgba(0, 0, 0, 0.35); }
.screen-progress-fill { height: 100%; background: var(--accent); }
.screen-card-body { padding: 10px; display: flex; flex-direction: column; gap: 4px; flex-grow: 1; }
.screen-card-name { font-weight: 600; font-size: 13.5px; line-height: 1.25; max-height: 34px; overflow: hidden; color: var(--text); }
.screen-card-sub { font-size: 11.5px; color: var(--text-muted); }
.screen-card-foot { margin-top: auto; display: flex; }
.ws-chip { height: 22px; padding: 0 8px; border-radius: 11px; display: inline-flex; align-items: center; font-size: 11px; font-weight: 600; border: 1px solid; background: rgba(255, 255, 255, 0.04); white-space: nowrap; }
.screen-empty { display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 64px 0; border-radius: 16px; border: 1px dashed rgba(255, 255, 255, 0.12); }
.screen-empty-icon { color: var(--accent); }
.screen-empty-text { font-weight: 600; color: var(--text); }
.screen-pages { display: flex; justify-content: center; margin-top: 24px; }
.screen-table { border-radius: 14px; border: 1px solid var(--hairline); overflow: hidden; }
.st-row { display: flex; align-items: center; min-height: 52px; border-top: 1px solid var(--hairline); cursor: pointer; }
.st-row:hover { background: var(--surface-1); }
.st-head { min-height: 40px; border-top: none; cursor: default; background: var(--surface-1); font-size: 12px; font-weight: 600; color: var(--text-muted); }
.st-cell { padding: 6px 10px; font-size: 13px; color: var(--text); min-width: 0; }
.st-head .st-cell { color: var(--text-muted); }
.st-cell.st-sort { cursor: pointer; }
.st-cell.st-sort:hover { color: var(--text); }
.st-cell.right { text-align: right; justify-content: flex-end; }
.st-name { flex: 3 1 0px; min-width: 220px; display: flex; align-items: center; gap: 10px; }
.st-name-text { min-width: 0; flex: 1 1 0px; }
.st-thumb { width: 32px; height: 46px; object-fit: cover; border-radius: 4px; flex-shrink: 0; }
.st-title { font-weight: 600; font-size: 13.5px; }
.st-orig { font-size: 11.5px; color: var(--text-muted); }
.st-year { width: 96px; flex-shrink: 0; }
.st-status { width: 110px; flex-shrink: 0; }
.st-watchStatus { width: 120px; flex-shrink: 0; }
.st-progress { width: 72px; flex-shrink: 0; }
.st-score { width: 72px; flex-shrink: 0; }
.st-imdb { width: 64px; flex-shrink: 0; }
.st-genres { flex: 2 1 0px; min-width: 180px; }
.st-actions { width: 84px; flex-shrink: 0; display: flex; }
.imdb-results { display: flex; flex-direction: column; gap: 8px; max-height: 380px; overflow-y: auto; }
.imdb-hit { display: flex; gap: 12px; padding: 8px; border-radius: 10px; cursor: pointer; border: 1px solid var(--hairline); align-items: center; }
.imdb-hit:hover { background: var(--surface-2); }
.imdb-hit img { width: 44px; height: 64px; object-fit: cover; border-radius: 6px; flex-shrink: 0; }
.imdb-hit-name { font-weight: 600; color: var(--text); }
.imdb-hit-meta { font-size: 12px; color: var(--text-muted); }
.se-cover { width: 56px; height: 80px; object-fit: cover; border-radius: 8px; flex-shrink: 0; }
.se-name { font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.se-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.se-dd .dropdown { display: flex; width: 100%; }
.se-dd .dropdown-trigger { flex: 1 1 0px; min-width: 0; max-width: none; }
.se-wide { grid-column: 1 / -1; }
.sd-sk { height: 320px; border-radius: 16px; }
.sd-card { padding: 20px; border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); display: flex; flex-direction: column; }
.sd-hero { flex-direction: row; gap: 20px; }
.sd-cover { width: 180px; border-radius: 12px; align-self: flex-start; object-fit: cover; flex-shrink: 0; }
.sd-cover-empty { aspect-ratio: 2 / 3; display: flex; align-items: center; justify-content: center; background: var(--surface-2); color: var(--text-faint); }
.sd-title-row { align-items: flex-start; }
.sd-name { font-size: 24px; font-weight: 700; line-height: 1.2; color: var(--text); }
.sd-meta { font-size: 14px; color: var(--text-muted); }
.sd-chip { height: 24px; padding: 0 9px; border-radius: 12px; display: inline-flex; align-items: center; font-size: 12px; font-weight: 600; color: var(--text); background: var(--surface-3); }
.sd-chip.accent { color: var(--on-accent); background: var(--accent); }
.sd-chip.outline { background: transparent; border: 1px solid var(--hairline); color: var(--text-muted); }
.sd-progress-box { max-width: 420px; }
.sd-progress { height: 5px; border-radius: 3px; background: var(--surface-3); overflow: hidden; }
.sd-progress-fill { height: 100%; background: var(--accent); }
.sd-plot { font-size: 14px; line-height: 1.55; color: var(--text-muted); white-space: pre-line; }
.sd-columns { display: flex; gap: 16px; align-items: flex-start; }
.sd-card-title { font-weight: 700; margin-bottom: 8px; color: var(--text); }
.sd-info { display: flex; justify-content: space-between; gap: 16px; padding: 6px 0; border-bottom: 1px solid rgba(255, 255, 255, 0.05); }
.sd-info-label { font-size: 13px; color: var(--text-muted); flex-shrink: 0; }
.sd-info-value { font-size: 13.5px; font-weight: 600; text-align: right; color: var(--text); }
.sd-notes { font-size: 13px; color: var(--text-muted); white-space: pre-wrap; margin-top: 10px; }
.sd-actions { margin-top: 12px; flex-wrap: wrap; }
.wrap { flex-wrap: wrap; }
@media (max-width: 899px) { .sd-columns { flex-direction: column; align-items: stretch; } .sd-hero { flex-direction: column; } }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_normalizers_keep_partial_input_stable() {
        // "7." ve "Dram, " yazılırken değer değişmemeli; böylece yerel metin korunur
        assert_eq!(norm_num("7."), num_text(7.0));
        assert_eq!(norm_num("7,5"), "7.5");
        assert_eq!(norm_num(""), "");
        assert_eq!(norm_genres("Drama, "), "Drama");
        assert_eq!(split_genres(" Drama ,, Crime"), vec!["Drama", "Crime"]);
        assert_eq!(norm_count("-3"), "");
        assert_eq!(count_text(62), "62");
    }

    #[test]
    fn score_bounds() {
        assert!(score_error(9.5).is_none());
        assert!(score_error(0.0).is_none());
        assert!(score_error(95.0).is_some());
    }
}
