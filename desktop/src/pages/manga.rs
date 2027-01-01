//! Manga (web `components/manga/MangaLibrary.tsx`, `MangaEditorDialog.tsx`, `LibrarySyncDialog.tsx`):
//! filtrelenmiş, sayfalı liste üzerinde kart ve tablo görünümü; AniList'te aramayla ya da elle
//! ekleme, düzenleme; yöneticinin AniList senkronu ve kütüphane eşitlemesi.
//!
//! Filtreler, sıralamalar, 11 tablo sütunu ve metinler web'dekiyle aynı. Ayrıntı ve okuyucu
//! `manga_detail` ve `manga_reader` modüllerinde.

use dioxus::prelude::*;

use crate::anilist::AniListError;
use crate::anilist_manga::{AniListManga, SyncEntry, manga_for_sync, search_manga};
use crate::api::manga::*;
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::manga_library::{LibraryAccess, LibraryError, list_library, parse_chapter_file};
use crate::pages::screen::{
    LabeledDropdown, count_text, norm_count, norm_genres, norm_num, num_text, parse_count, parse_num, score_error, split_genres,
};
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::{Auth, use_auth};
use crate::state::ui::{use_nav, use_ui};
use crate::utils::time::sleep_ms;

const SORT_OPTIONS: [(&str, &str); 7] = [
    ("name", "Ad"),
    ("read-status", "Okuma durumu"),
    ("progress", "Okuma ilerlemesi"),
    ("score", "Puanım"),
    ("mal-score", "MAL puanı"),
    ("updated", "Son güncellenen"),
    ("added", "Son eklenen"),
];

/// Tablo sütunları: (anahtar, başlık, sıralama, sağa yaslı) — web `COLUMNS`
const COLUMNS: [(&str, &str, &str, bool); 11] = [
    ("name", "Ad", "name", false),
    ("series", "Seri", "", false),
    ("status", "Yayın", "status", false),
    ("readStatus", "Durumum", "read-status", false),
    ("readFormat", "Okuma", "", false),
    ("digital", "Dijital bölüm", "", true),
    ("progress", "Bölüm", "progress", true),
    ("volumes", "Cilt", "", true),
    ("score", "Puanım", "score", true),
    ("malScore", "Ortalama", "mal-score", true),
    ("genres", "Türler", "", false),
];

/// Web `READ_STATUS_COLOR`
pub fn read_status_color(s: &str) -> &'static str {
    match s {
        "READING" => "var(--info)",
        "COMPLETED" => "var(--success)",
        "PAUSED" => "var(--warning)",
        "DROPPED" => "var(--danger)",
        _ => "var(--accent-soft)",
    }
}

#[component]
pub fn MangaStatusChip(status: String) -> Element {
    let Some(label) = read_status_label(&status) else { return rsx! {} };
    let color = read_status_color(&status);
    rsx! { span { class: "ws-chip", style: "color: {color}; border-color: {color};", "{label}" } }
}

/// Bu bilgisayarın kütüphane ayarı ve kimlik deposundaki şifresi
pub fn library_access(auth: &Auth, prefs: &LocalPrefs) -> LibraryAccess {
    LibraryAccess {
        config: prefs.manga_library.clone(),
        password: auth.store.load_secret(crate::manga_library::PASSWORD_KEY).unwrap_or_default(),
    }
}

#[component]
pub fn MangaLibraryPage() -> Element {
    let auth = use_auth();
    let is_admin = auth.is_admin();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mut query = use_signal(MangaQuery::default);
    let mut search = use_signal(String::new);
    let mut data = use_signal(Vec::<Manga>::new);
    let mut pages = use_signal(|| 0usize);
    let mut total = use_signal(|| 0usize);
    let mut genres = use_signal(Vec::<String>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    // None: kapalı, Some(None): yeni manga, Some(Some(m)): düzenleme
    let mut editing = use_signal(|| None::<Option<Manga>>);
    let mut library_sync = use_signal(|| false);
    let mut syncing = use_signal(|| None::<(usize, usize)>);
    let mut reload = use_signal(|| 0u32);
    let grid_view = prefs.read().manga_grid_view;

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
            match auth.api.manga_list(&q).await {
                Ok(p) => {
                    data.set(p.data);
                    pages.set(p.pagination.pages);
                    total.set(p.pagination.total);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("Manga listesi alınamadı: {}", e.user_message())));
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
            if let Ok(g) = auth.api.manga_genres().await {
                genres.set(g);
            }
        });
    });

    let mut patch = move |f: Box<dyn FnOnce(&mut MangaQuery)>| {
        let mut q = query.write();
        f(&mut q);
        q.page = 1;
    };

    let ptr_auth = auth.clone();
    let toggle_ptr = use_callback(move |m: Manga| {
        let auth = ptr_auth.clone();
        spawn(async move {
            match auth.api.manga_update(m.id, &serde_json::json!({ "planToRead": !m.plan_to_read })).await {
                Ok(u) => {
                    let list: Vec<Manga> = data.peek().iter().map(|x| if x.id == u.id { u.clone() } else { x.clone() }).collect();
                    data.set(list);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message());
                }
            }
        });
    });
    let open = use_callback(move |m: Manga| nav.go(Route::MangaDetail(m.id)));
    let edit = use_callback(move |m: Manga| editing.set(Some(Some(m))));

    // Yönetici: katalog verisini AniList'ten 10'arlık gruplar hâlinde tazeler (uygulama → AniList,
    // sonuçlar → Worker); hız sınırında bekleyip aynı grubu tekrar dener
    let sync_auth = auth.clone();
    let sync_all = move |_| {
        if syncing.peek().is_some() {
            return;
        }
        let auth = sync_auth.clone();
        spawn(async move {
            let result: Result<i64, String> = async {
                let mut all: Vec<Manga> = Vec::new();
                let mut page = 1;
                loop {
                    let q = MangaQuery { page, count: 500, ..Default::default() };
                    let res = auth.api.manga_list(&q).await.map_err(|e| e.user_message())?;
                    all.extend(res.data);
                    if page >= res.pagination.pages {
                        break;
                    }
                    page += 1;
                }
                syncing.set(Some((0, all.len())));
                let mut updated = 0;
                let mut i = 0;
                while i < all.len() {
                    let group = &all[i..(i + 10).min(all.len())];
                    let entries: Vec<SyncEntry> =
                        group.iter().map(|m| SyncEntry { anilist_id: m.anilist_id, mal_id: m.mal_id, name: m.name.clone() }).collect();
                    let found = match manga_for_sync(&entries).await {
                        Ok(f) => f,
                        Err(AniListError::RateLimited(secs)) => {
                            sleep_ms(secs * 1000).await;
                            continue;
                        }
                        Err(e) => return Err(e.to_string()),
                    };
                    let items: Vec<serde_json::Value> = group
                        .iter()
                        .zip(found.iter())
                        .filter_map(|(m, a)| {
                            let a = a.as_ref()?;
                            // Adla arama başka bir kaydı bulabilir: başka satırın AniList kimliği alınmaz
                            if m.anilist_id == 0 && all.iter().any(|o| o.anilist_id == a.id) {
                                return None;
                            }
                            Some(a.sync_item(m.id))
                        })
                        .collect();
                    if !items.is_empty() {
                        updated += auth.api.manga_sync_batch(&items).await.map_err(|e| e.user_message())?;
                    }
                    i += 10;
                    syncing.set(Some((i.min(all.len()), all.len())));
                }
                Ok(updated)
            }
            .await;
            match result {
                Ok(n) => {
                    ui.success(format!("Sync tamamlandı: {n} manga güncellendi"));
                    reload += 1;
                }
                Err(e) => ui.error(format!("Sync başarısız: {e}")),
            }
            syncing.set(None);
        });
    };

    let q = query();
    let list = data();
    let busy = loading();
    let count_label = if busy { "Yükleniyor…".to_string() } else { format!("{} manga", total()) };
    let rs_options: Vec<MenuOption> = std::iter::once(MenuOption::new("", "Durumum: hepsi"))
        .chain(READ_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v)))
        .chain(std::iter::once(MenuOption::new("NONE", "Durum yok")))
        .collect();
    let pub_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "Yayın: hepsi")).chain(PUB_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let genre_options: Vec<MenuOption> = genres().iter().map(|g| MenuOption::new(g.clone(), g.clone())).collect();
    let sort_options: Vec<MenuOption> = SORT_OPTIONS.iter().map(|(k, v)| MenuOption::new(*k, *v)).collect();
    let sync_state = syncing();

    rsx! {
        div { class: "anime-page", id: "manga-page",
            div { class: "anime-head",
                div { class: "col",
                    span { class: "anime-title", "Manga" }
                    span { class: "t-meta muted", id: "manga-count", "{count_label}" }
                }
                div { class: "grow" }
                if is_admin {
                    Button { id: "manga-anilist-sync", icon: IconName::Sync, variant: ButtonVariant::Secondary, disabled: sync_state.is_some(),
                        label: match sync_state { Some((d, t)) => format!("Sync {d}/{t}"), None => "AniList Sync".to_string() },
                        onclick: sync_all }
                }
                Button { id: "manga-library-sync", label: "Kütüphane sync", icon: IconName::Folder, variant: ButtonVariant::Secondary, onclick: move |_| library_sync.set(true) }
                Button { id: "manga-add", label: "Manga ekle", icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                div { class: "view-toggle", role: "group", aria_label: "Görünüm",
                    div { class: if grid_view { "view-btn active" } else { "view-btn" }, id: "manga-view-grid", role: "button", title: "Izgara",
                        onclick: move |_| prefs.write().manga_grid_view = true,
                        Icon { name: IconName::Grid, class: "icon-s".to_string() } }
                    div { class: if !grid_view { "view-btn active" } else { "view-btn" }, id: "manga-view-table", role: "button", title: "Tablo",
                        onclick: move |_| prefs.write().manga_grid_view = false,
                        Icon { name: IconName::List, class: "icon-s".to_string() } }
                }
            }
            div { class: "screen-filters",
                SearchInput { id: "manga-search", value: search(), placeholder: "Ara", on_input: on_search, width: 200.0 }
                Dropdown { id: "manga-rs", label: "Durumum", value: q.read_status.clone(), options: rs_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.read_status = v)) }
                Dropdown { id: "manga-pub", label: "Yayın", value: q.status.clone(), options: pub_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.status = v)) }
                div { class: "screen-genres",
                    ComboBox { id: "manga-genre", label: "", placeholder: "Tür", multiple: true, options: genre_options, selected: q.genres.clone(),
                        on_change: move |v: Vec<String>| patch(Box::new(move |q| q.genres = v)) }
                }
                div { class: if q.mine { "scr-chip on" } else { "scr-chip" }, id: "manga-mine", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.mine = !q.mine)), "Listemdekiler" }
                div { class: if q.ptr { "scr-chip on" } else { "scr-chip" }, id: "manga-ptr", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.ptr = !q.ptr)), "Plan to Read" }
                Dropdown { id: "manga-sort", label: "Sırala", icon: IconName::Sort, value: q.sort.clone(), options: sort_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.sort = v)) }
                IconButton { id: "manga-sort-dir", icon: if q.desc { IconName::ArrowDown } else { IconName::ArrowUp },
                    label: if q.desc { "Azalan" } else { "Artan" },
                    onclick: move |_| patch(Box::new(|q| q.desc = !q.desc)) }
            }
            div { class: "screen-body",
                if let Some((d, t)) = sync_state {
                    div { class: "mg-sync-bar", div { class: "screen-progress-fill", style: "width: {d as f64 / t.max(1) as f64 * 100.0}%;" } }
                }
                if let Some(msg) = error() {
                    div { class: "screen-error",
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| reload += 1 }
                    }
                }
                if busy && list.is_empty() {
                    div { class: "screen-grid", for i in 0..12 { div { key: "{i}", class: "skeleton screen-card-sk" } } }
                } else if list.is_empty() && error().is_none() {
                    div { class: "screen-empty", id: "manga-empty",
                        span { class: "screen-empty-icon", Icon { name: IconName::Manga, class: "icon-l".to_string() } }
                        span { class: "screen-empty-text", "Burada henüz manga yok" }
                        Button { label: "İlk mangayı ekle", variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                    }
                } else if grid_view {
                    div { class: if busy { "screen-grid dim" } else { "screen-grid" }, id: "manga-grid",
                        for m in list.iter().cloned() {
                            MangaCard { key: "{m.id}", m, on_open: open, on_edit: edit, on_toggle_ptr: toggle_ptr }
                        }
                    }
                } else {
                    div { class: if busy { "screen-table mg-table dim" } else { "screen-table mg-table" }, id: "manga-table",
                        div { class: "mg-table-inner",
                            div { class: "st-row st-head",
                                for (key, label, sort, right) in COLUMNS {
                                    {
                                        let active = !sort.is_empty() && q.sort == sort;
                                        let arrow = if active { if q.desc { " ↓" } else { " ↑" } } else { "" };
                                        rsx! {
                                            div { key: "{key}", class: format!("st-cell mt-{key}{}{}", if right { " right" } else { "" }, if sort.is_empty() { "" } else { " st-sort" }),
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
                                div { class: "st-cell st-actions" }
                            }
                            for m in list.iter().cloned() {
                                MangaRow { key: "{m.id}", m, on_open: open, on_edit: edit, on_toggle_ptr: toggle_ptr }
                            }
                        }
                    }
                }
                if pages() > 1 {
                    div { class: "screen-pages",
                        Pagination { page: q.page, total_pages: pages(), on_change: move |p: usize| query.write().page = p }
                    }
                }
            }
            if let Some(m) = editing() {
                MangaEditor { manga: m, on_close: move |_| editing.set(None), on_saved: move |m: Manga| {
                    editing.set(None);
                    ui.success(format!("“{}” kaydedildi", m.name));
                    reload += 1;
                } }
            }
            if library_sync() {
                LibrarySyncDialog { on_close: move |_| library_sync.set(false), on_done: move |_| reload += 1 }
            }
        }
    }
}

#[component]
fn MangaCard(m: Manga, on_open: Callback<Manga>, on_edit: Callback<Manga>, on_toggle_ptr: Callback<Manga>) -> Element {
    let pct = m.progress() * 100.0;
    let sub = m.subline();
    let (m1, m2, m3) = (m.clone(), m.clone(), m.clone());
    rsx! {
        div { class: "screen-card",
            div { class: "screen-cover", role: "link", onclick: move |_| on_open.call(m1.clone()),
                if !m.cover.is_empty() {
                    img { src: "{m.cover}", alt: "" }
                } else {
                    div { class: "screen-cover-empty", Icon { name: IconName::Manga, class: "icon-l".to_string() } }
                }
                if m.score > 0.0 {
                    span { class: "screen-badge", Icon { name: IconName::StarFilled, class: "icon-s".to_string() } "{num_text(m.score)}" }
                }
                div { class: "screen-card-actions", onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    Tooltip { text: if m.plan_to_read { "Okuma listesinden çıkar" } else { "Okuma listesine ekle" }, placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Plan to Read",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_toggle_ptr.call(m2.clone()) },
                            Icon { name: if m.plan_to_read { IconName::BookmarkFilled } else { IconName::Watchlist }, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "Düzenle", placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Düzenle",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_edit.call(m3.clone()) },
                            Icon { name: IconName::Edit, class: "icon-s".to_string() }
                        }
                    }
                }
                if pct > 0.0 {
                    div { class: "screen-progress", div { class: "screen-progress-fill", style: "width: {pct}%;" } }
                }
            }
            div { class: "screen-card-body",
                span { class: "screen-card-name", title: "{m.name}", "{m.name}" }
                span { class: "screen-card-sub ellipsis", "{sub}" }
                div { class: "screen-card-foot", MangaStatusChip { status: m.read_status.clone() } }
            }
        }
    }
}

#[component]
fn MangaRow(m: Manga, on_open: Callback<Manga>, on_edit: Callback<Manga>, on_toggle_ptr: Callback<Manga>) -> Element {
    let (m1, m2, m3) = (m.clone(), m.clone(), m.clone());
    let dash = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
    let series = dash(&m.series_name);
    let status = dash(&pub_status_label(&m.status));
    let format = read_format_label(&m.read_format).unwrap_or("—");
    let score = if m.score > 0.0 { num_text(m.score) } else { "—".into() };
    let mal = if m.mal_score > 0.0 { format!("{:.1}", m.mal_score) } else { "—".into() };
    let digital_url = m.digital_url.clone();
    let digital_tip = format!("{} · kaldığın bölümü aç", if m.digital_site.is_empty() { "Okuma sitesi" } else { &m.digital_site });
    rsx! {
        div { class: "st-row", role: "link", onclick: move |_| on_open.call(m1.clone()),
            div { class: "st-cell st-name mt-name",
                if !m.cover.is_empty() { img { class: "st-thumb", src: "{m.cover}", alt: "" } }
                div { class: "col st-name-text",
                    span { class: "st-title ellipsis", "{m.name}" }
                    if !m.english_name.is_empty() { span { class: "st-orig ellipsis", "{m.english_name}" } }
                }
            }
            div { class: "st-cell mt-series ellipsis", "{series}" }
            div { class: "st-cell mt-status ellipsis", "{status}" }
            div { class: "st-cell mt-readStatus", MangaStatusChip { status: m.read_status.clone() } }
            div { class: "st-cell mt-readFormat", "{format}" }
            div { class: "st-cell mt-digital right",
                match m.digital_chapter {
                    Some(d) if !digital_url.is_empty() => rsx! {
                        Tooltip { text: digital_tip, placement: TooltipPlacement::Bottom,
                            span { class: "mg-link", role: "link",
                                onclick: move |e: MouseEvent| { e.stop_propagation(); open_external(&digital_url) },
                                "{num_text(d)}"
                            }
                        }
                    },
                    Some(d) => rsx! { "{num_text(d)}" },
                    None => rsx! { "—" },
                }
            }
            div { class: "st-cell mt-progress right", "{progress_text(m.chapters_read, m.total_chapters)}" }
            div { class: "st-cell mt-volumes right", "{progress_text(m.volumes_read, m.total_volumes)}" }
            div { class: "st-cell mt-score right", "{score}" }
            div { class: "st-cell mt-malScore right", "{mal}" }
            div { class: "st-cell mt-genres", GenreChips { genres: m.genres.join(", "), max: 3, align_start: true } }
            div { class: "st-cell st-actions", onclick: move |e: MouseEvent| e.stop_propagation(), onmousedown: move |e: MouseEvent| e.stop_propagation(),
                IconButton { icon: if m.plan_to_read { IconName::BookmarkFilled } else { IconName::Watchlist }, label: "Plan to Read", onclick: move |_| on_toggle_ptr.call(m2.clone()) }
                IconButton { icon: IconName::Edit, label: "Düzenle", onclick: move |_| on_edit.call(m3.clone()) }
            }
        }
    }
}

// ---------- ekleme / düzenleme ----------

fn norm_opt_num(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() { String::new() } else { norm_num(t) }
}

#[component]
pub fn MangaEditor(manga: Option<Manga>, on_close: EventHandler<()>, on_saved: EventHandler<Manga>) -> Element {
    let auth = use_auth();
    let is_admin = auth.is_admin();
    let is_new = manga.is_none();
    let initial = manga.clone().unwrap_or_else(Manga::empty);
    let existing_id = initial.id;
    let mut form = use_signal(|| initial.clone());
    let mut search = use_signal(String::new);
    let mut results = use_signal(Vec::<AniListManga>::new);
    let mut searching = use_signal(|| false);
    let mut picked = use_signal(|| !is_new);
    let mut show_catalog = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut search_gen = use_signal(|| 0u64);

    // AniList araması (400 ms gecikmeli)
    let on_search = move |v: String| {
        search.set(v.clone());
        let g = *search_gen.peek() + 1;
        search_gen.set(g);
        if v.trim().chars().count() < 2 {
            return;
        }
        spawn(async move {
            sleep_ms(400).await;
            if *search_gen.peek() != g {
                return;
            }
            searching.set(true);
            let r = search_manga(v.trim()).await;
            if *search_gen.peek() != g {
                return;
            }
            match r {
                Ok(list) => {
                    results.set(list);
                    error.set(None);
                }
                Err(e) => error.set(Some(format!("AniList araması başarısız: {e}"))),
            }
            searching.set(false);
        });
    };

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
        if score_error(f.score).is_some() {
            error.set(Some("Puan 0-10 arasında olmalı".into()));
            return;
        }
        saving.set(true);
        let auth = save_auth.clone();
        spawn(async move {
            let body = manga_body(&f, is_new || is_admin);
            let res = if is_new { auth.api.manga_create(&body).await } else { auth.api.manga_update(existing_id, &body).await };
            match res {
                Ok(m) => on_saved.call(m),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
            saving.set(false);
        });
    });

    let f = form();
    let modal_title = if is_new { "Manga ekle".to_string() } else { f.name.clone() };
    let with_dash = |items: &[(&'static str, &'static str)]| -> Vec<MenuOption> {
        std::iter::once(MenuOption::new("", "—")).chain(items.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect()
    };
    let pub_options = with_dash(&PUB_STATUSES);
    let format_options = with_dash(&FORMATS);
    let rs_options = with_dash(&READ_STATUSES);
    let rf_options = with_dash(&READ_FORMATS);
    let summary = f.summary();
    let ch_label = if f.total_chapters > 0 { format!("Okunan bölüm / {}", f.total_chapters) } else { "Okunan bölüm".to_string() };
    let vol_label = if f.total_volumes > 0 { format!("Okunan cilt / {}", f.total_volumes) } else { "Okunan cilt".to_string() };
    let digital_text = f.digital_chapter.map(num_text).unwrap_or_default();
    let is_picked = picked();

    macro_rules! field {
        ($id:expr, $label:expr, $get:expr, $set:expr) => {
            rsx! { TextField { id: $id, label: $label, value: $get, on_input: move |v: String| { let mut w = form.write(); ($set)(&mut *w, v) } } }
        };
    }

    rsx! {
        Modal { title: modal_title, id: "manga-editor", on_close: move |_| on_close.call(()),
            footer: rsx! {
                if is_new && is_picked {
                    Button { label: "Geri", variant: ButtonVariant::Ghost, onclick: move |_| picked.set(false) }
                }
                Button { label: "Vazgeç", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "manga-save", label: if saving() { "Kaydediliyor…" } else { "Kaydet" }, variant: ButtonVariant::Primary,
                    disabled: !is_picked || saving(), onclick: move |_| save(()) }
            },
            div { class: "col gap-3",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                if is_new && !is_picked {
                    div { class: "col gap-3",
                        TextField { id: "manga-search-al", label: "AniList'te ara", value: search(), autofocus: true, on_input: on_search,
                            trailing: if searching() { Some(rsx! { span { class: "spinner" } }) } else { None } }
                        div { class: "imdb-results", id: "manga-results",
                            for r in results() {
                                {
                                    let hit = r.clone();
                                    let thumb = r.thumb();
                                    rsx! {
                                        div { key: "{r.id}", class: "imdb-hit", role: "button",
                                            onclick: move |_| {
                                                let mut f = form.peek().clone();
                                                hit.apply_to(&mut f);
                                                form.set(f);
                                                picked.set(true);
                                                error.set(None);
                                            },
                                            if !thumb.is_empty() { img { src: "{thumb}", alt: "" } } else { div { class: "bk-hit-empty" } }
                                            div { class: "col pf-fill",
                                                span { class: "imdb-hit-name ellipsis", "{r.display_title()}" }
                                                span { class: "imdb-hit-meta ellipsis", "{r.meta()}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "row",
                            Button { id: "manga-manual", label: "Elle gir", variant: ButtonVariant::Ghost, onclick: move |_| {
                                let name = search.peek().clone();
                                form.set(Manga { name, ..Manga::empty() });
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
                                Button { id: "manga-catalog", label: if show_catalog() { "Gizle" } else { "Katalog bilgisi" }, variant: ButtonVariant::Ghost, onclick: move |_| show_catalog.toggle() }
                            }
                            if show_catalog() {
                                div { class: "se-grid",
                                    {field!("me-name", "Ad", f.name.clone(), |w: &mut Manga, v| w.name = v)}
                                    {field!("me-english", "İngilizce ad", f.english_name.clone(), |w: &mut Manga, v| w.english_name = v)}
                                    div { class: "se-wide", {field!("me-series", "Seri", f.series_name.clone(), |w: &mut Manga, v| w.series_name = v)} }
                                    LabeledDropdown { label: "Yayın durumu", Dropdown { id: "me-status", label: "—", value: f.status.clone(), options: pub_options, on_change: move |v| form.write().status = v } }
                                    LabeledDropdown { label: "Biçim", Dropdown { id: "me-format", label: "—", value: f.format.clone(), options: format_options, on_change: move |v| form.write().format = v } }
                                    DraftField { id: "me-total-ch", label: "Toplam bölüm", value: count_text(f.total_chapters), normalize: Normalizer(norm_count), on_input: move |v: String| form.write().total_chapters = parse_count(&v) }
                                    DraftField { id: "me-total-vol", label: "Toplam cilt", value: count_text(f.total_volumes), normalize: Normalizer(norm_count), on_input: move |v: String| form.write().total_volumes = parse_count(&v) }
                                    DraftField { id: "me-mal", label: "Ortalama puan (0-10)", value: num_text(f.mal_score), normalize: Normalizer(norm_num), error: score_error(f.mal_score), on_input: move |v: String| form.write().mal_score = parse_num(&v) }
                                    DraftField { id: "me-genres", label: "Türler (virgülle)", value: f.genres.join(", "), normalize: Normalizer(norm_genres),
                                        on_input: move |v: String| form.write().genres = split_genres(&v) }
                                    div { class: "se-wide", {field!("me-cover", "Kapak adresi", f.cover.clone(), |w: &mut Manga, v| w.cover = v)} }
                                    div { class: "se-wide", {field!("me-mal-link", "MAL bağlantısı", f.mal_link.clone(), |w: &mut Manga, v| w.mal_link = v)} }
                                }
                            }
                        }
                        div { class: "se-grid",
                            LabeledDropdown { label: "Okuma durumu", Dropdown { id: "me-rs", label: "—", value: f.read_status.clone(), options: rs_options, on_change: move |v| form.write().read_status = v } }
                            DraftField { id: "me-score", label: "Puanım (0-10)", value: num_text(f.score), normalize: Normalizer(norm_num), error: score_error(f.score), on_input: move |v: String| form.write().score = parse_num(&v) }
                            DraftField { id: "me-read", label: ch_label, value: count_text(f.chapters_read), normalize: Normalizer(norm_count),
                                on_input: move |v: String| form.write().chapters_read = parse_count(&v) }
                            DraftField { id: "me-vol", label: vol_label, value: count_text(f.volumes_read), normalize: Normalizer(norm_count),
                                on_input: move |v: String| form.write().volumes_read = parse_count(&v) }
                            LabeledDropdown { label: "Okuma biçimi", Dropdown { id: "me-rf", label: "—", value: f.read_format.clone(), options: rf_options, on_change: move |v| form.write().read_format = v } }
                            DraftField { id: "me-digital", label: "Dijitalde kalınan bölüm", value: digital_text, normalize: Normalizer(norm_opt_num),
                                on_input: move |v: String| form.write().digital_chapter = if v.trim().is_empty() { None } else { Some(parse_num(&v).max(0.0)) } }
                            DateField { id: "me-started", label: "Başlama", value: f.started_at.clone(), on_change: move |v| form.write().started_at = v }
                            DateField { id: "me-finished", label: "Bitiş", value: f.finished_at.clone(), min: if f.started_at.is_empty() { None } else { Some(f.started_at.clone()) }, on_change: move |v| form.write().finished_at = v }
                        }
                        div { class: "row gap-3",
                            Toggle { id: "me-ptr", label: "Plan to Read", checked: f.plan_to_read, on_change: move |v| form.write().plan_to_read = v }
                            span { class: "t-body", "Plan to Read (okuma listeme ekle)" }
                        }
                        TextField { id: "me-notes", label: "Notlar", multiline: true, value: f.notes.clone(), on_input: move |v| form.write().notes = v }
                    }
                }
            }
        }
    }
}

// ---------- kütüphane eşitlemesi ----------

/// Web `LibrarySyncDialog`: kökteki her klasör bir seri, içindeki .cbz dosyaları bölümler; yalnızca
/// dosya yolu, numara ve başlık Kiroku'ya gider.
#[component]
pub fn LibrarySyncDialog(on_close: EventHandler<()>, on_done: EventHandler<()>) -> Element {
    let auth = use_auth();
    let prefs: Signal<LocalPrefs> = use_context();
    let mut prune = use_signal(|| false);
    let mut progress = use_signal(|| None::<(String, usize, usize)>);
    let mut results = use_signal(Vec::<LibrarySyncResult>::new);
    let mut error = use_signal(|| None::<String>);

    let run_auth = auth.clone();
    let run = move |_| {
        if progress.peek().is_some() {
            return;
        }
        error.set(None);
        results.set(Vec::new());
        let auth = run_auth.clone();
        let access = library_access(&auth, &prefs.peek());
        let prune_all = *prune.peek();
        spawn(async move {
            progress.set(Some(("Kütüphane listeleniyor".into(), 0, 1)));
            let outcome: Result<(), String> = async {
                let library = list_library(&access, |d, t| progress.set(Some(("Klasörler okunuyor".into(), d, t))))
                    .await
                    .map_err(|e: LibraryError| e.to_string())?;
                let n = library.len();
                for (i, s) in library.into_iter().enumerate() {
                    progress.set(Some((s.series.clone(), i, n)));
                    if s.files.is_empty() && !prune_all {
                        continue;
                    }
                    let chapters: Vec<serde_json::Value> = s
                        .files
                        .iter()
                        .map(|p| {
                            let (number, title) = parse_chapter_file(p);
                            serde_json::json!({ "filePath": p, "number": number, "title": title })
                        })
                        .collect();
                    let mut body = serde_json::json!({ "series": s.series, "chapters": chapters, "prune": prune_all });
                    let o = body.as_object_mut().expect("nesne");
                    if let Some(v) = s.meta.anilist_id {
                        o.insert("anilistId".into(), v.into());
                    }
                    if let Some(v) = s.meta.mal_id {
                        o.insert("malId".into(), v.into());
                    }
                    if let Some(v) = s.meta.name.clone() {
                        o.insert("name".into(), v.into());
                    }
                    let r = auth.api.library_sync(&body).await.map_err(|e| {
                        auth.handle_error(&e);
                        e.user_message()
                    })?;
                    results.write().push(r);
                }
                Ok(())
            }
            .await;
            match outcome {
                Ok(()) => on_done.call(()),
                Err(e) => error.set(Some(e)),
            }
            progress.set(None);
        });
    };

    let res = results();
    let added: i64 = res.iter().map(|r| r.added).sum();
    let created = res.iter().filter(|r| r.created).count();
    let removed: i64 = res.iter().map(|r| r.removed).sum();
    let busy = progress().is_some();
    let summary = format!(
        "{} seri · {added} yeni bölüm · {created} yeni manga{}",
        res.len(),
        if removed > 0 { format!(" · {removed} bölüm kaldırıldı") } else { String::new() }
    );

    rsx! {
        Modal { title: "Kütüphane sync", id: "library-sync", on_close: move |_| if !busy { on_close.call(()) },
            footer: rsx! {
                Button { label: "Kapat", variant: ButtonVariant::Ghost, disabled: busy, onclick: move |_| on_close.call(()) }
                Button { id: "library-sync-run", label: "Sync başlat", variant: ButtonVariant::Primary, disabled: busy, onclick: run }
            },
            div { class: "col gap-3",
                crate::pages::manga_detail::LibrarySettings {}
                span { class: "t-meta muted",
                    "Kökteki her klasör bir seri, içindeki .cbz dosyaları bölümler (ör. “Bölüm 12 - Başlık.cbz”). Klasördeki series.json varsa AniList / MAL id ile, yoksa seri adıyla eşleşir; eşleşmezse yeni manga eklenir."
                }
                div { class: "row gap-3",
                    Toggle { id: "library-sync-prune", label: "Kaldır", checked: prune(), on_change: move |v| prune.set(v) }
                    span { class: "t-body", "Kütüphanede artık olmayan bölümleri listeden kaldır" }
                }
                if let Some((step, d, t)) = progress() {
                    div { class: "col gap-1",
                        div { class: "sd-progress", div { class: "sd-progress-fill", style: "width: {d as f64 / t.max(1) as f64 * 100.0}%;" } }
                        span { class: "t-meta muted ellipsis", "{step}" }
                    }
                }
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                if !res.is_empty() {
                    div { class: "col gap-2",
                        div { class: "auth-alert success", id: "library-sync-summary", Icon { name: IconName::CheckCircle, class: "icon-s".to_string() } span { "{summary}" } }
                        div { class: "mg-sync-list",
                            for r in res.iter() {
                                div { key: "{r.manga_id}", class: "row mg-sync-row",
                                    span { class: "pf-fill ellipsis", {format!("{}{}", r.manga_name, if r.created { " (yeni)" } else { "" })} }
                                    span { class: "muted", {format!("+{} · {} mevcut{}", r.added, r.updated, if r.skipped > 0 { format!(" · {} atlandı", r.skipped) } else { String::new() })} }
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
.mg-table { overflow-x: auto; }
.mg-table-inner { min-width: 1240px; }
.mt-name { flex: 3 1 0px; min-width: 200px; }
.mt-series { width: 116px; flex-shrink: 0; }
.mt-status { width: 104px; flex-shrink: 0; }
.mt-readStatus { width: 110px; flex-shrink: 0; }
.mt-readFormat { width: 72px; flex-shrink: 0; }
.mt-digital { width: 96px; flex-shrink: 0; }
.mt-progress { width: 64px; flex-shrink: 0; }
.mt-volumes { width: 56px; flex-shrink: 0; }
.mt-score { width: 64px; flex-shrink: 0; }
.mt-malScore { width: 76px; flex-shrink: 0; }
.mt-genres { flex: 2 1 0px; min-width: 150px; }
.mg-link { color: var(--accent); cursor: pointer; }
.mg-link:hover { text-decoration: underline; }
.mg-sync-bar { height: 4px; border-radius: 2px; background: var(--surface-3); margin-bottom: 16px; overflow: hidden; }
.mg-sync-list { max-height: 220px; overflow-y: auto; font-size: 12.5px; display: flex; flex-direction: column; gap: 2px; }
.mg-sync-row { justify-content: space-between; gap: 8px; }
"#;
