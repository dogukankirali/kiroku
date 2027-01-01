//! Kitaplar (web `components/book/BookLibrary.tsx`, `BookEditorDialog.tsx`, `BookDetail.tsx`):
//! filtrelenmiş, sayfalı liste üzerinde kart ve tablo görünümü; Google Books ve Open Library'de
//! birlikte aramayla (ISBN dahil) ekleme, elle giriş, düzenleme; ayrıntı sayfası.
//!
//! Filtreler, sıralamalar, sütunlar ve metinler web'dekiyle aynı. Diziler/Filmler sayfasının
//! kart, tablo, editör ve ayrıntı stilleri (`screen::CSS`) burada da kullanılır.

use dioxus::prelude::*;

use crate::api::books::*;
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::pages::screen::{
    Info, LabeledDropdown, count_text, norm_count, norm_genres, norm_num, num_text, parse_count, parse_num, score_error, split_genres,
};
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::anime::format_watch_date;
use crate::utils::time::sleep_ms;

const SORT_OPTIONS: [(&str, &str); 8] = [
    ("title", "Ad"),
    ("author", "Yazar"),
    ("year", "Yıl"),
    ("read-status", "Okuma durumu"),
    ("progress", "Okuma ilerlemesi"),
    ("score", "Puanım"),
    ("updated", "Son güncellenen"),
    ("added", "Son eklenen"),
];

/// Tablo sütunları: (anahtar, başlık, sıralama, sağa yaslı)
const COLUMNS: [(&str, &str, &str, bool); 7] = [
    ("title", "Kitap", "title", false),
    ("author", "Yazar", "author", false),
    ("year", "Yıl", "year", false),
    ("readStatus", "Durumum", "read-status", false),
    ("pages", "Sayfa", "progress", true),
    ("score", "Puanım", "score", true),
    ("genres", "Türler", "", false),
];

/// Web `BOOK_STATUS_COLOR`
fn read_status_color(s: &str) -> &'static str {
    match s {
        "READING" => "var(--info)",
        "COMPLETED" => "var(--success)",
        "PAUSED" => "var(--warning)",
        "DROPPED" => "var(--danger)",
        _ => "var(--accent-soft)",
    }
}

#[component]
pub fn BookStatusChip(status: String) -> Element {
    let Some(label) = read_status_label(&status) else { return rsx! {} };
    let color = read_status_color(&status);
    rsx! { span { class: "ws-chip", style: "color: {color}; border-color: {color};", "{label}" } }
}

#[component]
pub fn BookLibraryPage() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mut query = use_signal(BookQuery::default);
    let mut search = use_signal(String::new);
    let mut data = use_signal(Vec::<Book>::new);
    let mut pages = use_signal(|| 0usize);
    let mut total = use_signal(|| 0usize);
    let mut genres = use_signal(Vec::<String>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    // None: kapalı, Some(None): yeni kitap, Some(Some(b)): düzenleme
    let mut editing = use_signal(|| None::<Option<Book>>);
    let mut reload = use_signal(|| 0u32);
    let grid_view = prefs.read().books_grid_view;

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
            match auth.api.book_list(&q).await {
                Ok(p) => {
                    data.set(p.data);
                    pages.set(p.pagination.pages);
                    total.set(p.pagination.total);
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(format!("Kitap listesi alınamadı: {}", e.user_message())));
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
            if let Ok(g) = auth.api.book_genres().await {
                genres.set(g);
            }
        });
    });

    let mut patch = move |f: Box<dyn FnOnce(&mut BookQuery)>| {
        let mut q = query.write();
        f(&mut q);
        q.page = 1;
    };

    let ptr_auth = auth.clone();
    let toggle_ptr = use_callback(move |b: Book| {
        let auth = ptr_auth.clone();
        spawn(async move {
            match auth.api.book_update(b.id, &serde_json::json!({ "planToRead": !b.plan_to_read })).await {
                Ok(u) => {
                    let list: Vec<Book> = data.peek().iter().map(|x| if x.id == u.id { u.clone() } else { x.clone() }).collect();
                    data.set(list);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message());
                }
            }
        });
    });
    let open = use_callback(move |b: Book| nav.go(Route::BookDetail(b.id)));
    let edit = use_callback(move |b: Book| editing.set(Some(Some(b))));

    let q = query();
    let list = data();
    let busy = loading();
    let count_label = if busy { "Yükleniyor…".to_string() } else { format!("{} kitap", total()) };
    let rs_options: Vec<MenuOption> = std::iter::once(MenuOption::new("", "Durumum: hepsi"))
        .chain(READ_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v)))
        .chain(std::iter::once(MenuOption::new("NONE", "Durum yok")))
        .collect();
    let lang_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "Dil: hepsi")).chain(LANGUAGES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let genre_options: Vec<MenuOption> = genres().iter().map(|g| MenuOption::new(g.clone(), g.clone())).collect();
    let sort_options: Vec<MenuOption> = SORT_OPTIONS.iter().map(|(k, v)| MenuOption::new(*k, *v)).collect();

    rsx! {
        div { class: "anime-page", id: "books-page",
            div { class: "anime-head",
                div { class: "col",
                    span { class: "anime-title", "Kitaplar" }
                    span { class: "t-meta muted", id: "books-count", "{count_label}" }
                }
                div { class: "grow" }
                Button { id: "books-add", label: "Kitap ekle", icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                div { class: "view-toggle", role: "group", aria_label: "Görünüm",
                    div { class: if grid_view { "view-btn active" } else { "view-btn" }, id: "books-view-grid", role: "button", title: "Izgara",
                        onclick: move |_| prefs.write().books_grid_view = true,
                        Icon { name: IconName::Grid, class: "icon-s".to_string() } }
                    div { class: if !grid_view { "view-btn active" } else { "view-btn" }, id: "books-view-table", role: "button", title: "Tablo",
                        onclick: move |_| prefs.write().books_grid_view = false,
                        Icon { name: IconName::List, class: "icon-s".to_string() } }
                }
            }
            div { class: "screen-filters",
                SearchInput { id: "books-search", value: search(), placeholder: "Kitap, yazar ya da ISBN", on_input: on_search, width: 220.0 }
                Dropdown { id: "books-rs", label: "Durumum", value: q.read_status.clone(), options: rs_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.read_status = v)) }
                Dropdown { id: "books-lang", label: "Dil", value: q.language.clone(), options: lang_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.language = v)) }
                div { class: "screen-genres",
                    ComboBox { id: "books-genre", label: "", placeholder: "Tür", multiple: true, options: genre_options, selected: q.genres.clone(),
                        on_change: move |v: Vec<String>| patch(Box::new(move |q| q.genres = v)) }
                }
                div { class: if q.mine { "scr-chip on" } else { "scr-chip" }, id: "books-mine", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.mine = !q.mine)), "Listemdekiler" }
                div { class: if q.ptr { "scr-chip on" } else { "scr-chip" }, id: "books-ptr", role: "button", tabindex: "0",
                    onclick: move |_| patch(Box::new(|q| q.ptr = !q.ptr)), "Plan to Read" }
                Dropdown { id: "books-sort", label: "Sırala", icon: IconName::Sort, value: q.sort.clone(), options: sort_options,
                    on_change: move |v: String| patch(Box::new(move |q| q.sort = v)) }
                IconButton { id: "books-sort-dir", icon: if q.desc { IconName::ArrowDown } else { IconName::ArrowUp },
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
                    div { class: "screen-empty", id: "books-empty",
                        span { class: "screen-empty-icon", Icon { name: IconName::Book, class: "icon-l".to_string() } }
                        span { class: "screen-empty-text", "Burada henüz kitap yok" }
                        Button { label: "Kitap ekle", variant: ButtonVariant::Primary, onclick: move |_| editing.set(Some(None)) }
                    }
                } else if grid_view {
                    div { class: if busy { "screen-grid dim" } else { "screen-grid" }, id: "books-grid",
                        for b in list.iter().cloned() {
                            BookCard { key: "{b.id}", b, on_open: open, on_edit: edit, on_toggle_ptr: toggle_ptr }
                        }
                    }
                } else {
                    div { class: if busy { "screen-table dim" } else { "screen-table" }, id: "books-table",
                        div { class: "st-row st-head",
                            for (key, label, sort, right) in COLUMNS {
                                {
                                    let active = !sort.is_empty() && q.sort == sort;
                                    let arrow = if active { if q.desc { " ↓" } else { " ↑" } } else { "" };
                                    rsx! {
                                        div { key: "{key}", class: format!("st-cell bt-{key}{}{}", if right { " right" } else { "" }, if sort.is_empty() { "" } else { " st-sort" }),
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
                        for b in list.iter().cloned() {
                            BookRow { key: "{b.id}", b, on_open: open, on_edit: edit, on_toggle_ptr: toggle_ptr }
                        }
                    }
                }
                if pages() > 1 {
                    div { class: "screen-pages",
                        Pagination { page: q.page, total_pages: pages(), on_change: move |p: usize| query.write().page = p }
                    }
                }
            }
            if let Some(b) = editing() {
                BookEditor { book: b, on_close: move |_| editing.set(None), on_saved: move |b: Book| {
                    editing.set(None);
                    ui.success(format!("“{}” kaydedildi", b.title));
                    reload += 1;
                } }
            }
        }
    }
}

#[component]
fn BookCard(b: Book, on_open: Callback<Book>, on_edit: Callback<Book>, on_toggle_ptr: Callback<Book>) -> Element {
    let pct = b.progress() * 100.0;
    let sub = b.subline();
    let (b1, b2, b3) = (b.clone(), b.clone(), b.clone());
    rsx! {
        div { class: "screen-card",
            div { class: "screen-cover", role: "link", onclick: move |_| on_open.call(b1.clone()),
                if !b.cover.is_empty() {
                    img { src: "{b.cover}", alt: "" }
                } else {
                    div { class: "screen-cover-empty", Icon { name: IconName::Book, class: "icon-l".to_string() } }
                }
                if b.score > 0.0 {
                    span { class: "screen-badge", Icon { name: IconName::StarFilled, class: "icon-s".to_string() } "{num_text(b.score)}" }
                }
                div { class: "screen-card-actions", onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    Tooltip { text: if b.plan_to_read { "Okuyacaklarımdan çıkar" } else { "Okuyacaklarıma ekle" }, placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Plan to Read",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_toggle_ptr.call(b2.clone()) },
                            Icon { name: if b.plan_to_read { IconName::BookmarkFilled } else { IconName::Watchlist }, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "Düzenle", placement: TooltipPlacement::Bottom,
                        div { class: "screen-act", role: "button", aria_label: "Düzenle",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_edit.call(b3.clone()) },
                            Icon { name: IconName::Edit, class: "icon-s".to_string() }
                        }
                    }
                }
                if pct > 0.0 {
                    div { class: "screen-progress", div { class: "screen-progress-fill", style: "width: {pct}%;" } }
                }
            }
            div { class: "screen-card-body",
                span { class: "screen-card-name", title: "{b.title}", "{b.title}" }
                span { class: "screen-card-sub ellipsis", "{sub}" }
                div { class: "screen-card-foot", BookStatusChip { status: b.read_status.clone() } }
            }
        }
    }
}

#[component]
fn BookRow(b: Book, on_open: Callback<Book>, on_edit: Callback<Book>, on_toggle_ptr: Callback<Book>) -> Element {
    let (b1, b2, b3) = (b.clone(), b.clone(), b.clone());
    let authors = if b.authors.is_empty() { "—".to_string() } else { b.authors.join(", ") };
    let year = year_of(&b.published_date);
    let year = if year.is_empty() { "—".to_string() } else { year.to_string() };
    let score = if b.score > 0.0 { num_text(b.score) } else { "—".into() };
    rsx! {
        div { class: "st-row", role: "link", onclick: move |_| on_open.call(b1.clone()),
            div { class: "st-cell st-name",
                if !b.cover.is_empty() { img { class: "st-thumb", src: "{b.cover}", alt: "" } }
                div { class: "col st-name-text",
                    span { class: "st-title ellipsis", "{b.title}" }
                    if !b.subtitle.is_empty() { span { class: "st-orig ellipsis", "{b.subtitle}" } }
                }
            }
            div { class: "st-cell bt-author ellipsis", "{authors}" }
            div { class: "st-cell bt-year", "{year}" }
            div { class: "st-cell bt-readStatus", BookStatusChip { status: b.read_status.clone() } }
            div { class: "st-cell bt-pages right", "{pages_text(b.pages_read, b.page_count)}" }
            div { class: "st-cell bt-score right", "{score}" }
            div { class: "st-cell bt-genres", GenreChips { genres: b.genres.join(", "), max: 3, align_start: true } }
            div { class: "st-cell st-actions", onclick: move |e: MouseEvent| e.stop_propagation(), onmousedown: move |e: MouseEvent| e.stop_propagation(),
                IconButton { icon: if b.plan_to_read { IconName::BookmarkFilled } else { IconName::Watchlist }, label: "Plan to Read", onclick: move |_| on_toggle_ptr.call(b2.clone()) }
                IconButton { icon: IconName::Edit, label: "Düzenle", onclick: move |_| on_edit.call(b3.clone()) }
            }
        }
    }
}

// ---------- ekleme / düzenleme ----------

#[component]
pub fn BookEditor(book: Option<Book>, on_close: EventHandler<()>, on_saved: EventHandler<Book>) -> Element {
    let auth = use_auth();
    let is_admin = auth.is_admin();
    let is_new = book.is_none();
    let initial = book.clone().unwrap_or_default();
    let existing_id = initial.id;
    let mut form = use_signal(|| initial.clone());
    let mut search = use_signal(String::new);
    let mut results = use_signal(Vec::<BookHit>::new);
    let mut searching = use_signal(|| false);
    let mut notice = use_signal(String::new);
    let mut picked = use_signal(|| !is_new);
    let mut show_catalog = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut search_gen = use_signal(|| 0u64);

    // İki kaynakta birlikte arama (450 ms gecikmeli); biri hata verirse diğerinin sonuçları gösterilir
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
            sleep_ms(450).await;
            if *search_gen.peek() != g {
                return;
            }
            searching.set(true);
            let q = v.trim().to_string();
            let (google, ol) = futures_util::join!(auth.api.google_books_search(&q), search_open_library(&q));
            if *search_gen.peek() != g {
                return;
            }
            if let Err(e) = &google {
                auth.handle_error(e);
            }
            let mut all = Vec::new();
            if let Ok(g) = &google {
                all.extend(g.iter().cloned());
            }
            if let Ok(o) = &ol {
                all.extend(o.iter().cloned());
            }
            results.set(all);
            notice.set(match &google {
                Err(e) => format!("Google Books: {}. Yalnızca Open Library sonuçları gösteriliyor.", e.user_message()),
                Ok(_) => String::new(),
            });
            error.set(match (&google, &ol) {
                (Err(_), Err(e)) => Some(format!("Arama başarısız: {}", e.user_message())),
                _ => None,
            });
            searching.set(false);
        });
    };

    let mut pick = move |hit: BookHit| {
        let mut f = form.peek().clone();
        let h = hit.book.clone();
        // Kullanıcı alanları korunur, katalog alanları seçilen sonuçtan
        f.title = h.title;
        f.subtitle = h.subtitle;
        f.authors = h.authors;
        f.publisher = h.publisher;
        f.published_date = h.published_date;
        f.page_count = h.page_count;
        f.isbn = h.isbn;
        f.language = h.language;
        f.genres = h.genres;
        f.description = h.description;
        f.cover = h.cover;
        f.google_id = h.google_id;
        f.open_library_key = h.open_library_key.clone();
        form.set(f);
        picked.set(true);
        error.set(None);
        // Open Library arama sonucu özet içermez; eserin sayfasından alınır
        if hit.source == BookSource::OpenLibrary && !h.open_library_key.is_empty() && hit.book.description.is_empty() {
            spawn(async move {
                let d = open_library_description(&h.open_library_key).await;
                if !d.is_empty() {
                    form.write().description = d;
                }
            });
        }
    };

    let save_auth = auth.clone();
    let save = use_callback(move |_: ()| {
        if *saving.peek() {
            return;
        }
        let f = form.peek().clone();
        if f.title.trim().is_empty() {
            error.set(Some("Kitap adı boş olamaz".into()));
            return;
        }
        if score_error(f.score).is_some() {
            error.set(Some("Puan 0 ile 10 arasında olmalı".into()));
            return;
        }
        saving.set(true);
        let auth = save_auth.clone();
        spawn(async move {
            let body = book_body(&f, is_new || is_admin);
            let res = if is_new { auth.api.book_create(&body).await } else { auth.api.book_update(existing_id, &body).await };
            match res {
                Ok(b) => on_saved.call(b),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
            saving.set(false);
        });
    });

    let f = form();
    let modal_title = if is_new { "Kitap ekle".to_string() } else { f.title.clone() };
    let mut lang_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "—")).chain(LANGUAGES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    if !f.language.is_empty() && !LANGUAGES.iter().any(|(k, _)| *k == f.language) {
        lang_options.push(MenuOption::new(f.language.clone(), f.language.clone()));
    }
    let rs_options: Vec<MenuOption> =
        std::iter::once(MenuOption::new("", "—")).chain(READ_STATUSES.iter().map(|(k, v)| MenuOption::new(*k, *v))).collect();
    let summary = f.summary(false);
    let pages_label = if f.page_count > 0 { format!("Okunan sayfa / {}", f.page_count) } else { "Okunan sayfa".to_string() };
    let is_picked = picked();

    macro_rules! field {
        ($id:expr, $label:expr, $get:expr, $set:expr) => {
            rsx! { TextField { id: $id, label: $label, value: $get, on_input: move |v: String| { let mut w = form.write(); ($set)(&mut *w, v) } } }
        };
    }

    rsx! {
        Modal { title: modal_title, id: "book-editor", on_close: move |_| on_close.call(()),
            footer: rsx! {
                if is_new && is_picked {
                    Button { label: "Geri", variant: ButtonVariant::Ghost, onclick: move |_| picked.set(false) }
                }
                Button { label: "Vazgeç", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "book-save", label: if saving() { "Kaydediliyor…" } else { "Kaydet" }, variant: ButtonVariant::Primary,
                    disabled: !is_picked || saving(), onclick: move |_| save(()) }
            },
            div { class: "col gap-3",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                if is_new && !is_picked {
                    div { class: "col gap-3",
                        TextField { id: "book-search", label: "Kitap adı, yazar ya da ISBN", value: search(), autofocus: true, on_input: on_search,
                            trailing: if searching() { Some(rsx! { span { class: "spinner" } }) } else { None } }
                        if !notice().is_empty() {
                            div { class: "auth-alert info", id: "book-notice", Icon { name: IconName::Info, class: "icon-s".to_string() } span { "{notice}" } }
                        }
                        div { class: "imdb-results", id: "book-results",
                            for r in results() {
                                {
                                    let meta = r.book.summary(true);
                                    let hit = r.clone();
                                    rsx! {
                                        div { key: "{r.key()}", class: "imdb-hit", role: "button", onclick: move |_| pick(hit.clone()),
                                            if !r.book.cover.is_empty() { img { src: "{r.book.cover}", alt: "" } } else { div { class: "bk-hit-empty" } }
                                            div { class: "col pf-fill",
                                                span { class: "imdb-hit-name ellipsis", "{r.book.title}" }
                                                span { class: "imdb-hit-meta ellipsis", "{meta}" }
                                            }
                                            span { class: "bk-source", "{r.source.label()}" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "row",
                            Button { id: "book-manual", label: "Elle gir", variant: ButtonVariant::Ghost, onclick: move |_| {
                                let title = search.peek().clone();
                                form.set(Book { title, ..Default::default() });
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
                                    span { class: "se-name", "{f.title}" }
                                    span { class: "t-meta muted", "{summary}" }
                                }
                                Button { id: "book-catalog", label: if show_catalog() { "Gizle" } else { "Katalog bilgisi" }, variant: ButtonVariant::Ghost, onclick: move |_| show_catalog.toggle() }
                            }
                            if show_catalog() {
                                div { class: "se-grid",
                                    {field!("be-title", "Kitap adı", f.title.clone(), |w: &mut Book, v| w.title = v)}
                                    {field!("be-subtitle", "Alt başlık", f.subtitle.clone(), |w: &mut Book, v| w.subtitle = v)}
                                    DraftField { id: "be-authors", label: "Yazar(lar) (virgülle)", value: f.authors.join(", "), normalize: Normalizer(norm_genres),
                                        on_input: move |v: String| form.write().authors = split_genres(&v) }
                                    {field!("be-publisher", "Yayınevi", f.publisher.clone(), |w: &mut Book, v| w.publisher = v)}
                                    TextField { id: "be-date", label: "Yayın tarihi", placeholder: "2016 ya da 2016-05-12", value: f.published_date.clone(), on_input: move |v| form.write().published_date = v }
                                    DraftField { id: "be-pages", label: "Sayfa sayısı", value: count_text(f.page_count), normalize: Normalizer(norm_count), on_input: move |v: String| form.write().page_count = parse_count(&v) }
                                    TextField { id: "be-isbn", label: "ISBN", value: f.isbn.clone(), on_input: move |v: String| form.write().isbn = v.trim().to_string() }
                                    LabeledDropdown { label: "Dil", Dropdown { id: "be-lang", label: "—", value: f.language.clone(), options: lang_options, on_change: move |v| form.write().language = v } }
                                    DraftField { id: "be-genres", label: "Türler (virgülle)", value: f.genres.join(", "), normalize: Normalizer(norm_genres),
                                        on_input: move |v: String| form.write().genres = split_genres(&v) }
                                    {field!("be-cover", "Kapak adresi", f.cover.clone(), |w: &mut Book, v| w.cover = v)}
                                    div { class: "se-wide", TextField { id: "be-desc", label: "Özet", multiline: true, value: f.description.clone(), on_input: move |v| form.write().description = v } }
                                }
                            }
                        }
                        div { class: "se-grid",
                            LabeledDropdown { label: "Okuma durumu", Dropdown { id: "be-rs", label: "—", value: f.read_status.clone(), options: rs_options, on_change: move |v| form.write().read_status = v } }
                            DraftField { id: "be-score", label: "Puanım (0-10)", value: num_text(f.score), normalize: Normalizer(norm_num), error: score_error(f.score), on_input: move |v: String| form.write().score = parse_num(&v) }
                            div { class: "se-wide",
                                DraftField { id: "be-read", label: pages_label, value: count_text(f.pages_read), normalize: Normalizer(norm_count),
                                    on_input: move |v: String| form.write().pages_read = parse_count(&v) }
                            }
                            DateField { id: "be-started", label: "Başladım", value: f.started_at.clone(), on_change: move |v| form.write().started_at = v }
                            DateField { id: "be-finished", label: "Bitirdim", value: f.finished_at.clone(), min: if f.started_at.is_empty() { None } else { Some(f.started_at.clone()) }, on_change: move |v| form.write().finished_at = v }
                        }
                        div { class: "row gap-3",
                            Toggle { id: "be-ptr", label: "Plan to Read", checked: f.plan_to_read, on_change: move |v| form.write().plan_to_read = v }
                            span { class: "t-body", "Plan to Read (okuyacaklarıma ekle)" }
                        }
                        TextField { id: "be-notes", label: "Notlar", multiline: true, value: f.notes.clone(), on_input: move |v| form.write().notes = v }
                    }
                }
            }
        }
    }
}

// ---------- ayrıntı ----------

#[component]
pub fn BookDetailPage(id: i64) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let is_admin = auth.is_admin();
    let mut book = use_signal(|| None::<Book>);
    let mut error = use_signal(|| None::<String>);
    let mut editing = use_signal(|| false);
    let mut confirm = use_signal(|| None::<&'static str>);

    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.book_get(id).await {
                Ok(b) => book.set(Some(b)),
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
                if let Err(e) = auth.api.book_remove_mine(id).await {
                    error.set(Some(e.user_message()));
                }
                if let Ok(b) = auth.api.book_get(id).await {
                    book.set(Some(b));
                }
                ui.info("Listenden çıkarıldı");
            } else {
                match auth.api.book_remove(id).await {
                    Ok(()) => nav.go(Route::Books),
                    Err(e) => error.set(Some(e.user_message())),
                }
            }
        });
    };

    let Some(b) = book() else {
        return rsx! {
            div { class: "detail-page", div { class: "detail-inner",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } } else { div { class: "skeleton sd-sk" } }
            } }
        };
    };
    let pct = b.progress() * 100.0;
    let google = b.google_link.clone();
    let ol = b.open_library_link.clone();
    let title = b.title.clone();
    rsx! {
        div { class: "detail-page", id: "book-detail",
            div { class: "detail-inner",
                div { class: "row",
                    Button { label: "Kitaplar", icon: IconName::Back, variant: ButtonVariant::Ghost, onclick: move |_| nav.go(Route::Books) }
                }
                if let Some(e) = error() { crate::pages::account::Alert { text: e } }
                div { class: "sd-card sd-hero",
                    if !b.cover.is_empty() {
                        img { class: "sd-cover", src: "{b.cover}", alt: "" }
                    } else {
                        div { class: "sd-cover sd-cover-empty", Icon { name: IconName::Book, class: "icon-l".to_string() } }
                    }
                    div { class: "col gap-2 pf-fill",
                        div { class: "row gap-2 sd-title-row",
                            div { class: "col pf-fill",
                                span { class: "sd-name", id: "bd-name", "{b.title}" }
                                if !b.subtitle.is_empty() { span { class: "sd-meta", "{b.subtitle}" } }
                                if !b.authors.is_empty() { span { class: "bd-authors", "{b.authors.join(\", \")}" } }
                            }
                            IconButton { id: "bd-edit", icon: IconName::Edit, label: "Düzenle", onclick: move |_| editing.set(true) }
                        }
                        div { class: "row gap-2 wrap",
                            BookStatusChip { status: b.read_status.clone() }
                            if b.score > 0.0 { span { class: "sd-chip accent", "Puanım {num_text(b.score)}" } }
                            if b.plan_to_read { span { class: "sd-chip outline", "Plan to Read" } }
                        }
                        div { class: "col gap-1 sd-progress-box",
                            span { class: "t-meta muted", "{pages_text(b.pages_read, b.page_count)} sayfa okundu" }
                            if b.page_count > 0 {
                                div { class: "sd-progress", div { class: "sd-progress-fill", style: "width: {pct}%;" } }
                            }
                        }
                        GenreChips { genres: b.genres.join(", "), max: 12, align_start: true }
                        if !b.description.is_empty() { span { class: "sd-plot bd-desc", "{b.description}" } }
                        if !google.is_empty() || !ol.is_empty() {
                            div { class: "row gap-2 wrap",
                                if !google.is_empty() { Button { label: "Google Books", icon: IconName::External, variant: ButtonVariant::Ghost, onclick: move |_| open_external(&google) } }
                                if !ol.is_empty() { Button { label: "Open Library", icon: IconName::External, variant: ButtonVariant::Ghost, onclick: move |_| open_external(&ol) } }
                            }
                        }
                    }
                }
                div { class: "sd-columns",
                    div { class: "sd-card pf-fill",
                        span { class: "sd-card-title", "Bilgiler" }
                        Info { label: "Yayınevi", value: b.publisher.clone() }
                        Info { label: "Yayın tarihi", value: b.published_date.clone() }
                        Info { label: "Sayfa", value: if b.page_count > 0 { b.page_count.to_string() } else { String::new() } }
                        Info { label: "Dil", value: language_label(&b.language) }
                        Info { label: "ISBN", value: b.isbn.clone() }
                    }
                    div { class: "sd-card pf-fill",
                        span { class: "sd-card-title", "Senin kaydın" }
                        Info { label: "Puan", value: if b.score > 0.0 { num_text(b.score) } else { "Puanlanmadı".into() } }
                        Info { label: "Okunan sayfa", value: pages_text(b.pages_read, b.page_count) }
                        Info { label: "Başladım", value: format_watch_date(&b.started_at) }
                        Info { label: "Bitirdim", value: format_watch_date(&b.finished_at) }
                        if !b.notes.is_empty() { span { class: "sd-notes", "{b.notes}" } }
                        div { class: "row gap-2 sd-actions",
                            if b.in_my_list { Button { id: "bd-remove-mine", label: "Listemden çıkar", variant: ButtonVariant::Ghost, onclick: move |_| confirm.set(Some("mine")) } }
                            if is_admin { Button { id: "bd-remove", label: "Katalogdan sil", icon: IconName::Trash, variant: ButtonVariant::Danger, onclick: move |_| confirm.set(Some("catalog")) } }
                        }
                    }
                }
            }
            if editing() {
                BookEditor { book: Some(b.clone()), on_close: move |_| editing.set(false), on_saved: move |nb: Book| { editing.set(false); book.set(Some(nb)); } }
            }
            if let Some(what) = confirm() {
                ConfirmationDialog {
                    title: if what == "mine" { "Listemden çıkar" } else { "Katalogdan sil" },
                    message: if what == "mine" { format!("“{title}” listenden çıkarılsın mı? (Puan, durum ve notların silinir)") } else { format!("“{title}” katalogdan tamamen silinsin mi?") },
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
.bt-author { flex: 2 1 0px; min-width: 140px; }
.bt-year { width: 64px; flex-shrink: 0; }
.bt-readStatus { width: 120px; flex-shrink: 0; }
.bt-pages { width: 84px; flex-shrink: 0; }
.bt-score { width: 72px; flex-shrink: 0; }
.bt-genres { flex: 2 1 0px; min-width: 180px; }
.bt-title { flex: 3 1 0px; min-width: 220px; }
.bk-source { height: 20px; padding: 0 8px; border-radius: 10px; display: inline-flex; align-items: center; font-size: 10.5px; font-weight: 600; color: var(--text-muted); background: var(--surface-3); white-space: nowrap; flex-shrink: 0; }
.bk-hit-empty { width: 44px; height: 64px; border-radius: 6px; background: var(--surface-2); flex-shrink: 0; }
.auth-alert.info { color: var(--info); background: rgba(108, 168, 255, 0.1); border-color: rgba(108, 168, 255, 0.3); }
.bd-authors { font-size: 14.5px; color: var(--text); margin-top: 2px; }
.bd-desc { max-height: 260px; overflow-y: auto; }
"#;
