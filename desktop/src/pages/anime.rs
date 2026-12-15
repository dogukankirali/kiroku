//! Anime arşivi (web `app/anime/page.tsx`): sunucudan sayfa sayfa gelen liste, kart ve tablo
//! görünümü, sıralama menüsü, filtre paneli, düzenleme / watchlist'e ekleme / silme.
//!
//! Web ile aynı davranışlar:
//! - Kart görünümü 24'lük sayfalarla sonsuz kaydırma; tablo görünümü sunucu sayfalaması
//!   (sayfa başına 10/20/50/100). Görünüm, sütun sayısı, satır sayısı ve gizli sütunlar yerel tercih.
//! - Sıralama menüsü ve tablo başlıkları aynı sıralamayı paylaşır; filtre/sıralama değişince
//!   ilk sayfaya dönülür. Eski (yarıda kalmış) yanıtlar yeni sonucu ezmez (istek sürümü).
//! - Güncelleme her zaman tam kayıtla gönderilir (API_COMPATIBILITY §3).
//! - Üst çubuktaki arama ad filtresine yansır.

use dioxus::prelude::*;

use crate::api::anime::{AnimeFilters, AnimePage as ApiPage, AnimeQuery};
use crate::components::anime_grid::{GRID_MAX_COLUMNS, GRID_MIN_COLUMNS};
use crate::components::table::{self, AnimeColumn, AnimeSort};
use crate::components::*;
use crate::models::Anime;
use crate::state::prefs::LocalPrefs;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};

use super::anime_form::{AnimeCreateDialog, AnimeEditorDialog};

/// Web `SORT_OPTIONS`
pub const SORT_OPTIONS: &[(&str, &str)] = &[
    ("Name", "Ad"),
    ("WatchStatus", "İzleme ilerlemesi"),
    ("Score", "Puanım"),
    ("MALScore", "MAL puanı"),
    ("AnimeStatus", "Yayın durumu"),
    ("TotalNumberOfEpisodes", "Bölüm sayısı"),
    ("ID", "Son eklenen"),
];

/// Kart görünümünde bir istekte gelen kayıt (web `GRID_PRE_FETCH`)
pub const GRID_PAGE: usize = 24;

const STATUS_OPTIONS: &[(&str, &str)] = &[("Finished", "Tamamlandı"), ("Currently", "Yayında"), ("Not yet", "Henüz yayınlanmadı")];
const FORMAT_OPTIONS: &[(&str, &str)] = &[("false", "TV"), ("true", "Film")];
const WATCHLIST_OPTIONS: &[(&str, &str)] = &[("true", "Listede"), ("false", "Listede değil")];
const OPERANDS: &[&str] = &[">=", "<=", "=", ">", "<", "!="];

/// Tablo başlığındaki sıralama ↔ sıralama menüsündeki `orderBy`. Tabloda sütunu olmayan
/// alanlarda (MAL puanı, son eklenen) başlıkta ok gösterilmez.
fn table_sort(order_by: &str, descending: bool) -> AnimeSort {
    AnimeSort { column: AnimeColumn::from_id(order_by).unwrap_or(AnimeColumn::Cover), descending }
}

fn toggle(list: &mut Vec<String>, v: &str) {
    if let Some(p) = list.iter().position(|x| x == v) {
        list.remove(p);
    } else {
        list.push(v.to_string());
    }
}

#[derive(Clone, PartialEq)]
struct Loaded {
    items: Vec<Anime>,
    total: usize,
    pages: usize,
    page: usize,
}

#[component]
pub fn AnimePage() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut prefs = use_context::<Signal<LocalPrefs>>();
    let mut order_by = use_signal(|| "Name".to_string());
    let mut descending = use_signal(|| false);
    let mut filters = use_signal(AnimeFilters::default);
    let mut page = use_signal(|| 1usize);
    let mut data = use_signal(|| None::<Loaded>);
    let mut loading = use_signal(|| true);
    let mut loading_more = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut generation = use_signal(|| 0u64);
    let mut order = use_signal(|| AnimeColumn::ALL.to_vec());
    let mut show_filters = use_signal(|| false);
    let mut show_view = use_signal(|| false);
    let mut editing = use_signal(|| None::<Anime>);
    // Düzenleyici Watchlist'ten "İzledim, tamamla" ile açıldı: kayıtta izlendi (-1) ve listeden çıkar
    let mut from_watchlist = use_signal(|| false);
    let mut deleting = use_signal(|| None::<Anime>);
    let mut creating = use_signal(|| false);
    let mut syncing = use_signal(|| None::<i64>);
    let mut detail = use_signal(|| None::<i64>);
    // Aramadan açılan anime listede olmayabilir: tek kayıt olarak alınır
    let mut detail_fetched = use_signal(|| None::<Anime>);
    let mut busy = use_signal(|| false);
    let mut genre_list = use_signal(Vec::<String>::new);
    let mut series_list = use_signal(Vec::<crate::api::anime::Series>::new);

    let p = prefs();
    let grid_view = p.anime_grid_view;
    let rpp = p.table_rows_per_page;
    let columns = p.anime_grid_columns;
    let admin = auth.is_admin();
    let mut nav = use_nav();
    let cover_origin = auth.api.origin().to_string();

    // Türler ve seriler (filtre seçenekleri), bir kez
    let meta_api = auth.api.clone();
    use_hook(move || {
        let api = meta_api.clone();
        spawn(async move {
            if let Ok(g) = api.genres().await {
                genre_list.set(g.into_iter().map(|g| g.name).collect());
            }
            if let Ok(s) = api.series().await {
                series_list.set(s);
            }
        });
    });

    // Komut paletinden "Yeni anime ekle" (web `/anime?new=1`, yalnızca yönetici)
    let create_req = *ui.create_anime.read();
    use_effect(use_reactive!(|create_req, admin| {
        if create_req {
            ui.create_anime.set(false);
            if admin {
                creating.set(true);
            }
        }
    }));

    // Watchlist'ten "İzledim, tamamla" (web fromWatchList: WatchStatus -1, PlanToWatch false)
    let complete_req = *ui.complete_from_watchlist.read();
    let complete_auth = auth.clone();
    use_effect(use_reactive!(|complete_req| {
        let Some(id) = complete_req else { return };
        ui.complete_from_watchlist.set(None);
        let auth = complete_auth.clone();
        spawn(async move {
            match auth.api.anime_by_id(id).await {
                Ok(a) => {
                    from_watchlist.set(true);
                    editing.set(Some(Anime { watch_status: -1, plan_to_watch: false, ..a }));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(format!("Anime bilgisi bulunamadı, güncellenemedi: {}", e.user_message()));
                }
            }
        });
    }));

    // Üst çubuk aramasından seçilen anime (web `/anime/detail?id=`)
    let open_req = *ui.open_anime.read();
    let open_auth = auth.clone();
    use_effect(use_reactive!(|open_req| {
        let Some(id) = open_req else { return };
        ui.open_anime.set(None);
        detail.set(Some(id));
        let auth = open_auth.clone();
        spawn(async move {
            match auth.api.anime_by_id(id).await {
                Ok(a) => detail_fetched.set(Some(a)),
                Err(e) => {
                    auth.handle_error(&e);
                    detail.set(None);
                    ui.error(format!("Anime açılamadı: {}", e.user_message()));
                }
            }
        });
    }));

    // Üst çubukta Enter ile gönderilen arama ad filtresine yansır (web: ?q=)
    let query = ui.anime_query.read().clone();
    use_effect(use_reactive!(|query| {
        if filters.peek().name != query {
            filters.write().name = query.clone();
        }
    }));

    // Liste isteği: görünüm, filtre, sıralama ya da sayfa değişince. Kart görünümünde 1. sayfa
    // listeyi baştan kurar, sonrakiler sona eklenir.
    let fetch_auth = auth.clone();
    let fetch = use_callback(move |(target, append): (usize, bool)| {
        let gen_now = *generation.peek() + 1;
        generation.set(gen_now);
        if append {
            loading_more.set(true);
        } else {
            loading.set(true);
        }
        error.set(None);
        let grid = prefs.peek().anime_grid_view;
        let q = AnimeQuery {
            page: target,
            count: if grid { GRID_PAGE } else { prefs.peek().table_rows_per_page },
            order_by: order_by.peek().clone(),
            descending: *descending.peek(),
            filters: filters.peek().clone(),
        };
        let auth = fetch_auth.clone();
        spawn(async move {
            let result: Result<ApiPage, _> = auth.api.anime_table(&q).await;
            if *generation.peek() != gen_now {
                return; // daha yeni bir istek var
            }
            match result {
                Ok(res) => {
                    let mut items = if append { data.peek().as_ref().map(|d| d.items.clone()).unwrap_or_default() } else { Vec::new() };
                    items.extend(res.data);
                    data.set(Some(Loaded {
                        items,
                        total: res.pagination.total_item_count,
                        pages: res.pagination.total_page_count,
                        page: target,
                    }));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
            loading.set(false);
            loading_more.set(false);
        });
    });
    let key = (grid_view, rpp, order_by(), descending(), filters(), if grid_view { 1 } else { page() });
    use_effect(use_reactive!(|key| {
        let target = key.5;
        fetch.call((target, false));
    }));
    // Filtre ya da sıralama değişince ilk sayfa (web: setPage(1))
    let reset_key = (order_by(), descending(), filters(), rpp, grid_view);
    use_effect(use_reactive!(|reset_key| {
        let _ = &reset_key;
        if *page.peek() != 1 {
            page.set(1);
        }
    }));

    let loaded = data();
    let total = loaded.as_ref().map(|d| d.total);
    let items = loaded.as_ref().map(|d| d.items.clone()).unwrap_or_default();
    let has_more = loaded.as_ref().is_some_and(|d| d.page < d.pages);
    let f = filters();
    let active = f.active_count();
    let access = ActionAccess { logged_in: true, admin, syncing: syncing(), sync: true };
    let hidden = p.table_hidden_columns.clone();
    let hidden_for_merge = hidden.clone();
    let visible = table::visible_columns(&order(), &hidden);
    let detail_item =
        detail().and_then(|id| items.iter().find(|a| a.id == id).cloned().or_else(|| detail_fetched().filter(|a| a.id == id)));

    // Bir kaydı yerinde güncelle (web refreshAfterMutation "update": yeniden istek yok)
    let mut replace = move |a: Anime| {
        if detail_fetched.peek().as_ref().is_some_and(|d| d.id == a.id) {
            detail_fetched.set(Some(a.clone()));
        }
        if let Some(d) = data.write().as_mut()
            && let Some(x) = d.items.iter_mut().find(|x| x.id == a.id)
        {
            *x = a;
        }
    };
    let save_auth = auth.clone();
    let save = use_callback(move |(a, msg): (Anime, &'static str)| {
        let auth = save_auth.clone();
        busy.set(true);
        spawn(async move {
            match auth.api.update_anime(&a).await {
                Ok(()) => {
                    replace(a);
                    editing.set(None);
                    from_watchlist.set(false);
                    ui.success(msg);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(format!(
                        "{}: {}",
                        if msg == "Watchlist'e eklendi" {
                            "Watchlist'e eklenirken hata oluştu"
                        } else {
                            "Anime güncellenirken hata oluştu"
                        },
                        e.user_message()
                    ));
                }
            }
            busy.set(false);
        });
    });
    // Yeni anime (web createAnime → refreshAfterMutation("create"): liste baştan alınır)
    let create_auth = auth.clone();
    let create = use_callback(move |a: Anime| {
        let auth = create_auth.clone();
        busy.set(true);
        spawn(async move {
            match auth.api.create_anime(&a).await {
                Ok(()) => {
                    creating.set(false);
                    ui.success("Anime eklendi");
                    fetch.call((1, false));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(format!("Anime eklenirken hata oluştu: {}", e.user_message()));
                }
            }
            busy.set(false);
        });
    });
    // Tek anime senkronu (web syncOne, yönetici): AniList'teki güncel değerler zorla yazılır,
    // ardından kayıt yeniden alınır; kullanıcıların puan, bölüm ve notları değişmez
    let sync_auth = auth.clone();
    let sync_one = use_callback(move |a: Anime| {
        let auth = sync_auth.clone();
        syncing.set(Some(a.id));
        spawn(async move {
            let id_mal = crate::anilist::mal_id_from_link(&a.mal_anime_link);
            let result: Result<(Anime, Option<String>), String> = async {
                let media = crate::anilist::media_for_single_sync(&a.name, id_mal).await.map_err(|e| e.to_string())?;
                if media.is_empty() {
                    return Err("AniList'te bulunamadı".to_string());
                }
                let res = auth.api.sync_batch(vec![crate::api::sync::SyncItem { id: a.id, media }], true).await.map_err(|e| {
                    auth.handle_error(&e);
                    e.user_message()
                })?;
                if res.updated == 0 {
                    return Err(res.errors.first().cloned().unwrap_or_else(|| "Güncellenemedi".into()));
                }
                let fresh = auth.api.anime_by_id(a.id).await.map_err(|e| e.user_message())?;
                Ok((fresh, res.messages.first().cloned()))
            }
            .await;
            match result {
                Ok((fresh, msg)) => {
                    ui.success(match msg {
                        Some(m) => format!("Senkronize edildi: {m}"),
                        None => "Senkronize edildi".to_string(),
                    });
                    replace(fresh);
                }
                Err(e) => ui.error(e),
            }
            syncing.set(None);
        });
    });
    // Toplu senkron bitince liste yeniden alınır
    let sync_run = use_context::<crate::state::sync::SyncRun>();
    let sync_done = *sync_run.finished.read();
    use_effect(use_reactive!(|sync_done| if sync_done > 0 {
        fetch.call((1, false));
    }));
    let on_action = move |(action, id): (AnimeAction, i64)| {
        let Some(a) = data.peek().as_ref().and_then(|d| d.items.iter().find(|x| x.id == id).cloned()) else { return };
        match action {
            AnimeAction::AddToWatchlist => save.call((Anime { plan_to_watch: true, ..a }, "Watchlist'e eklendi")),
            AnimeAction::Edit => editing.set(Some(a)),
            AnimeAction::Delete => deleting.set(Some(a)),
            AnimeAction::Sync => sync_one.call(a),
        }
    };
    let delete_auth = auth.clone();

    let sort_options: Vec<MenuOption> = SORT_OPTIONS.iter().map(|(v, l)| MenuOption::new(*v, *l)).collect();
    let count_label = match total {
        None if error.read().is_some() => String::new(),
        None => "Yükleniyor…".to_string(),
        Some(n) if !f.name.trim().is_empty() => format!("{n} anime · “{}” araması", f.name.trim()),
        Some(n) => format!("{n} anime"),
    };

    rsx! {
        div { class: "anime-page", id: "anime-page",
            div { class: "anime-head",
                div { class: "col",
                    span { class: "anime-title", "Anime arşivi" }
                    span { class: "t-meta muted", id: "anime-count", "{count_label}" }
                }
                div { class: "grow" }
                Button {
                    id: "anime-filters",
                    label: if active > 0 { format!("Filtreler ({active})") } else { "Filtreler".to_string() },
                    icon: IconName::Filter,
                    onclick: move |_| show_filters.toggle(),
                }
                if admin {
                    if sync_run.running() {
                        Tooltip { text: "Senkronizasyonu durdur", placement: TooltipPlacement::Bottom,
                            div { class: "head-icon danger", role: "button", id: "anime-sync-stop", aria_label: "Senkronizasyonu durdur",
                                onclick: move |_| sync_run.stop(ui),
                                Icon { name: IconName::Sync, class: "icon-s spin".to_string() }
                            }
                        }
                    } else {
                        Tooltip { text: "Tüm animeleri MAL ile senkronize et", placement: TooltipPlacement::Bottom,
                            div { class: "head-icon", role: "button", id: "anime-sync-all", aria_label: "Senkronize et",
                                onclick: { let auth = auth.clone(); move |_| sync_run.start(auth.clone(), ui) },
                                Icon { name: IconName::Sync, class: "icon-s".to_string() }
                            }
                        }
                    }
                }
                if !grid_view {
                    Button { id: "anime-view-settings", label: "Tablo görünümü", icon: IconName::Columns, onclick: move |_| show_view.toggle() }
                }
                Dropdown {
                    id: "anime-sort",
                    label: "Sırala",
                    icon: IconName::Sort,
                    value: order_by(),
                    options: sort_options,
                    on_change: move |v: String| order_by.set(v),
                    align_end: true,
                }
                IconButton {
                    id: "anime-sort-dir",
                    icon: if descending() { IconName::ArrowDown } else { IconName::ArrowUp },
                    label: if descending() { "Azalan" } else { "Artan" },
                    onclick: move |_| descending.toggle(),
                }
                if grid_view {
                    div { class: "grid-cols", id: "grid-cols",
                        span { class: "t-meta muted", "Sütun {columns}" }
                        IconButton { id: "grid-cols-dec", icon: IconName::Minus, label: "Daha az sütun", disabled: columns <= GRID_MIN_COLUMNS,
                            onclick: move |_| { let c = prefs.peek().anime_grid_columns; prefs.write().anime_grid_columns = c.saturating_sub(1).max(GRID_MIN_COLUMNS); } }
                        IconButton { id: "grid-cols-inc", icon: IconName::Plus, label: "Daha çok sütun", disabled: columns >= GRID_MAX_COLUMNS,
                            onclick: move |_| { let c = prefs.peek().anime_grid_columns; prefs.write().anime_grid_columns = (c + 1).min(GRID_MAX_COLUMNS); } }
                    }
                }
                div { class: "view-toggle", role: "group", aria_label: "Görünüm",
                    div { class: if !grid_view { "view-btn active" } else { "view-btn" }, id: "view-table", role: "button", title: "Tablo görünümü",
                        onclick: move |_| prefs.write().anime_grid_view = false, Icon { name: IconName::List, class: "icon-s".to_string() } }
                    div { class: if grid_view { "view-btn active" } else { "view-btn" }, id: "view-grid", role: "button", title: "Kart görünümü",
                        onclick: move |_| prefs.write().anime_grid_view = true, Icon { name: IconName::Grid, class: "icon-s".to_string() } }
                }
                Button { id: "anime-watchlist", label: "Watchlist", icon: IconName::Watchlist, onclick: move |_| nav.go(crate::router::Route::Watchlist) }
                if admin {
                    Button { id: "anime-new", label: "Yeni anime", icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| creating.set(true) }
                }
            }
            if show_filters() {
                AnimeFilterPanel { filters: f.clone(), genres: genre_list(), series: series_list().into_iter().map(|s| s.name).collect(), on_change: move |nf: AnimeFilters| {
                    if nf.name != f.name { ui.anime_query.set(nf.name.clone()); ui.search_query.set(nf.name.clone()); }
                    filters.set(nf);
                } }
            }
            if show_view() && !grid_view {
                TableViewSettings {
                    columns: order(),
                    hidden: hidden.clone(),
                    on_hidden: move |h: Vec<String>| prefs.write().table_hidden_columns = h,
                    rows_per_page: rpp,
                    on_rows_per_page: move |n| prefs.write().table_rows_per_page = n,
                }
            }
            if let Some(msg) = error() {
                div { class: "anime-error", role: "alert", id: "anime-error",
                    Icon { name: IconName::Warning, class: "icon-s".to_string() }
                    span { class: "grow", "Liste alınamadı: {msg}" }
                    Button { label: "Tekrar dene", onclick: move |_| fetch.call((1, false)) }
                }
            }
            if grid_view && !(error.read().is_some() && items.is_empty()) {
                AnimeGrid {
                    items: items.clone(),
                    columns,
                    loading: loading() && items.is_empty(),
                    loading_more: loading_more(),
                    has_more,
                    cover_origin: cover_origin.clone(),
                    access,
                    on_action,
                    on_open: move |id| detail.set(Some(id)),
                    on_load_more: move |_| {
                        let next = data.peek().as_ref().map(|d| d.page + 1).unwrap_or(1);
                        fetch.call((next, true));
                    },
                }
            } else if !grid_view {
                AnimeTable {
                    rows: items.clone(),
                    total: total.unwrap_or(0),
                    page: page(),
                    rows_per_page: rpp,
                    on_page: move |n| page.set(n),
                    loading: loading(),
                    columns: visible,
                    on_columns: move |next: Vec<AnimeColumn>| {
                        let merged = table::merge_order(&next, &order(), &hidden_for_merge);
                        order.set(merged);
                    },
                    sort: table_sort(&order_by(), descending()),
                    on_sort: move |s: AnimeSort| { order_by.set(s.column.id().to_string()); descending.set(s.descending); },
                    access,
                    on_action,
                    on_genre: move |g: String| { let mut nf = filters.peek().clone(); toggle(&mut nf.genres, &g); filters.set(nf); },
                    on_open: move |id| detail.set(Some(id)),
                    cover_origin: cover_origin.clone(),
                }
            }
        }
        if let Some(a) = editing() {
            AnimeEditorDialog {
                anime: a,
                admin,
                busy: busy(),
                genres: genre_list(),
                series: series_list(),
                cover_origin: cover_origin.clone(),
                on_close: move |_| { editing.set(None); from_watchlist.set(false); },
                on_save: move |a: Anime| {
                    let a = if from_watchlist() { Anime { watch_status: -1, plan_to_watch: false, ..a } } else { a };
                    save.call((a, "Anime güncellendi"));
                },
                on_delete: admin.then_some(EventHandler::new(move |a: Anime| { editing.set(None); deleting.set(Some(a)); })),
            }
        }
        if creating() {
            AnimeCreateDialog {
                busy: busy(),
                genres: genre_list(),
                series: series_list(),
                cover_origin: cover_origin.clone(),
                on_close: move |_| creating.set(false),
                on_create: move |a: Anime| create.call(a),
            }
        }
        if let Some(a) = deleting() {
            ConfirmationDialog {
                title: "Anime silinsin mi?",
                message: format!("{}: bu kayıt, türleri ve watchlist girdisiyle birlikte kalıcı olarak silinir.", a.name),
                confirm_label: "Sil",
                destructive: true,
                busy: busy(),
                on_confirm: move |_| {
                    let auth = delete_auth.clone();
                    let id = a.id;
                    busy.set(true);
                    spawn(async move {
                        match auth.api.delete_anime(id).await {
                            Ok(()) => {
                                if let Some(d) = data.write().as_mut() {
                                    d.items.retain(|x| x.id != id);
                                    d.total = d.total.saturating_sub(1);
                                }
                                ui.success("Anime silindi");
                            }
                            Err(e) => {
                                auth.handle_error(&e);
                                ui.error(format!("Anime silinirken hata oluştu: {}", e.user_message()));
                            }
                        }
                        busy.set(false);
                        deleting.set(None);
                    });
                },
                on_cancel: move |_| deleting.set(None),
            }
        }
        if let Some(a) = detail_item {
            Modal { title: a.name.clone(), id: "anime-detail", size: ModalSize::Large, on_close: move |_| detail.set(None),
                footer: rsx! {
                    Button { label: "Düzenle", icon: IconName::Edit, onclick: { let a = a.clone(); move |_| { detail.set(None); editing.set(Some(a.clone())); } } }
                    Button { label: "Kapat", onclick: move |_| detail.set(None) }
                },
                AnimeDetailPanel { anime: a.clone(), cover_origin: cover_origin.clone(), on_genre: move |g: String| {
                    detail.set(None);
                    let mut nf = filters.peek().clone();
                    toggle(&mut nf.genres, &g);
                    filters.set(nf);
                } }
            }
        }
    }
}

#[component]
fn ChipGroup(
    #[props(into)] label: String,
    options: Vec<(String, String)>,
    selected: Vec<String>,
    on_toggle: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "filter-group",
            span { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" }
            div { class: "filter-chips",
                for (value, text) in options {
                    FilterChip { key: "{value}", label: text, selected: selected.contains(&value), on_toggle: move |_| on_toggle.call(value.clone()) }
                }
            }
        }
    }
}

#[component]
fn NumberCondition(#[props(into)] label: String, value: Option<(String, f64)>, on_change: EventHandler<Option<(String, f64)>>) -> Element {
    let (op, n) = value.clone().unwrap_or((">=".to_string(), 0.0));
    let ops: Vec<MenuOption> = OPERANDS.iter().map(|o| MenuOption::new(*o, *o)).collect();
    let op_for_input = op.clone();
    rsx! {
        div { class: "filter-group",
            span { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" }
            div { class: "row gap-2",
                Dropdown { label: "Koşul", value: op.clone(), options: ops, on_change: move |o: String| on_change.call(Some((o, n))) }
                TextField {
                    label: "Değer",
                    value: if n == 0.0 { String::new() } else { format!("{n}") },
                    on_input: move |v: String| {
                        let num = v.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
                        on_change.call(if num == 0.0 { None } else { Some((op_for_input.clone(), num)) });
                    },
                }
            }
        }
    }
}

/// Web `TableFilters` alanları: İsim, Yayın durumu, Format, Watchlist, Puan, Bölüm sayısı, Türler, Seri
#[component]
fn AnimeFilterPanel(filters: AnimeFilters, genres: Vec<String>, series: Vec<String>, on_change: EventHandler<AnimeFilters>) -> Element {
    let opts = |list: &[(&str, &str)]| list.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect::<Vec<_>>();
    let genre_opts: Vec<(String, String)> = genres.iter().map(|g| (g.clone(), crate::utils::genres::genre_label(g).to_string())).collect();
    let series_opts: Vec<(String, String)> = series.iter().map(|s| (s.clone(), s.clone())).collect();
    let f = filters.clone();
    let edit = move |change: &dyn Fn(&mut AnimeFilters)| {
        let mut nf = f.clone();
        change(&mut nf);
        on_change.call(nf);
    };
    let (e1, e2, e3, e4, e5, e6, e7, e8) =
        (edit.clone(), edit.clone(), edit.clone(), edit.clone(), edit.clone(), edit.clone(), edit.clone(), edit.clone());
    let active = filters.active_count();
    rsx! {
        div { class: "anime-filter-panel", id: "anime-filter-panel",
            FilterPanel { title: "Filtreler", active_count: active, on_clear: move |_| on_change.call(AnimeFilters::default()),
                div { class: "filter-grid",
                    div { class: "filter-group wide",
                        TextField { id: "filter-name", label: "İsim", value: filters.name.clone(), on_input: move |v: String| e1(&|f: &mut AnimeFilters| f.name = v.clone()) }
                    }
                    ChipGroup { label: "Yayın durumu", options: opts(STATUS_OPTIONS), selected: filters.status.clone(), on_toggle: move |v: String| e2(&|f: &mut AnimeFilters| toggle(&mut f.status, &v)) }
                    ChipGroup { label: "Format", options: opts(FORMAT_OPTIONS), selected: filters.format.clone(), on_toggle: move |v: String| e3(&|f: &mut AnimeFilters| toggle(&mut f.format, &v)) }
                    ChipGroup { label: "Watchlist", options: opts(WATCHLIST_OPTIONS), selected: filters.watchlist.clone(), on_toggle: move |v: String| e4(&|f: &mut AnimeFilters| toggle(&mut f.watchlist, &v)) }
                    NumberCondition { label: "Puan", value: filters.score.clone(), on_change: move |c: Option<(String, f64)>| e5(&|f: &mut AnimeFilters| f.score = c.clone()) }
                    NumberCondition { label: "Bölüm sayısı", value: filters.episodes.clone(), on_change: move |c: Option<(String, f64)>| e6(&|f: &mut AnimeFilters| f.episodes = c.clone()) }
                    if !genre_opts.is_empty() {
                        div { class: "filter-group wide",
                            ChipGroup { label: "Türler", options: genre_opts, selected: filters.genres.clone(), on_toggle: move |v: String| e7(&|f: &mut AnimeFilters| toggle(&mut f.genres, &v)) }
                        }
                    }
                    if !series_opts.is_empty() {
                        div { class: "filter-group wide",
                            ChipGroup { label: "Seri", options: series_opts, selected: filters.series.clone(), on_toggle: move |v: String| e8(&|f: &mut AnimeFilters| toggle(&mut f.series, &v)) }
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.anime-page { flex-grow: 1; display: flex; flex-direction: column; min-height: 0; }
.anime-head { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-4) var(--space-6) var(--space-3); flex-shrink: 0; position: relative; z-index: 4; background: var(--bg); }
.anime-title { font-size: 21px; font-weight: 700; letter-spacing: -0.015em; line-height: 1.2; color: var(--text); }
.grid-cols { display: flex; align-items: center; gap: 2px; padding: 0 var(--space-2); }
.view-toggle { display: flex; gap: 2px; padding: 3px; height: 38px; border-radius: 10px; background: var(--surface-2); border: 1px solid var(--hairline); }
.view-btn { width: 32px; display: flex; align-items: center; justify-content: center; border-radius: 7px; color: var(--text-muted); cursor: pointer; }
.view-btn:hover { color: var(--text); }
.view-btn.active { background: var(--accent-wash); color: var(--accent-soft); }
.head-icon { width: 38px; height: 38px; display: flex; align-items: center; justify-content: center; border-radius: var(--radius-m); background: var(--surface-2); border: 1px solid var(--hairline); color: var(--text-muted); cursor: pointer; }
.head-icon:hover { color: var(--text); border-color: var(--text-faint); }
.head-icon.danger { color: var(--danger); }
.anime-filter-panel { padding: 0 var(--space-6) var(--space-3); flex-shrink: 0; position: relative; z-index: 3; background: var(--bg); }
.filter-grid { display: flex; flex-wrap: wrap; gap: var(--space-4); }
.filter-group { display: flex; flex-direction: column; gap: 6px; min-width: 220px; }
.filter-group.wide { width: 100%; }
.filter-chips { display: flex; flex-wrap: wrap; gap: 6px; }
.anime-error { display: flex; align-items: center; gap: var(--space-2); margin: 0 var(--space-6) var(--space-3); padding: 10px 12px; border-radius: var(--radius-m); color: var(--danger); background: rgba(239, 107, 115, 0.1); border: 1px solid rgba(239, 107, 115, 0.3); font-size: 13px; }
.editor-sub { margin-top: -8px; margin-bottom: var(--space-3); font-size: 13px; }
.align-end { align-items: flex-end; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_menu_and_table_share_order_by() {
        assert_eq!(table_sort("Score", true), AnimeSort { column: AnimeColumn::Score, descending: true });
        assert_eq!(table_sort("MALScore", false).column, AnimeColumn::Cover, "tabloda sütunu yok, ok gösterilmez");
        assert_eq!(SORT_OPTIONS.len(), 7);
    }

    #[test]
    fn toggle_adds_and_removes() {
        let mut v = vec!["A".to_string()];
        toggle(&mut v, "B");
        toggle(&mut v, "A");
        assert_eq!(v, vec!["B".to_string()]);
    }
}
