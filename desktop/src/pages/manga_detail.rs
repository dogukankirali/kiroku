//! Manga ayrıntısı (web `app/manga/detail/page.tsx`, `components/manga/ChapterSourcesPanel.tsx`):
//! Kiroku kaydı + AniList ayrıntısı (uygulamadan sorgulanır) + bölüm listesi; kütüphane ayarları,
//! kütüphaneden bölüm ekleme ve (yönetici) MangaDex bağlama.
//!
//! Web'deki "Güncele gel (eklenti)" düğmesi tarayıcı eklentisine mesaj gönderir; masaüstünde
//! eklenti olmadığı için yoktur (docs/desktop/FEATURE_PARITY.md).

use dioxus::prelude::*;

use crate::anilist_detail::{MediaDetail, fetch_media_detail, format_fuzzy, plain_description};
use crate::api::manga::*;
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::manga_library::{LibraryConfig, LibraryKind, PASSWORD_KEY, library_path, open_cbz};
use crate::pages::manga::{MangaEditor, MangaStatusChip};
use crate::pages::screen::num_text;
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::use_auth;
use crate::state::ui::use_nav;

#[component]
pub fn MangaDetailPage(id: i64) -> Element {
    let auth = use_auth();
    let is_admin = auth.is_admin();
    let mut nav = use_nav();
    let mut manga = use_signal(|| None::<Manga>);
    let mut detail = use_signal(|| None::<MediaDetail>);
    let mut chapters = use_signal(Vec::<Chapter>::new);
    let mut lang = use_signal(|| "all".to_string());
    let mut error = use_signal(|| None::<String>);
    let mut editing = use_signal(|| false);
    let mut confirm = use_signal(|| None::<Chapter>);
    let mut chapters_gen = use_signal(|| 0u32);

    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.manga_get(id).await {
                Ok(m) => {
                    let (al, mal, name) = (m.anilist_id, m.mal_id, m.name.clone());
                    manga.set(Some(m));
                    // AniList ayrıntısı: hata sessizce yok sayılır (web `.catch(() => {})`)
                    if let Ok(Some(d)) = fetch_media_detail(Some(al), Some(mal), &name, "MANGA").await {
                        detail.set(Some(d));
                    }
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
        });
    });
    let ch_auth = auth.clone();
    use_effect(move || {
        let _ = chapters_gen();
        let auth = ch_auth.clone();
        spawn(async move {
            match auth.api.chapters(id).await {
                Ok(list) => chapters.set(list),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
        });
    });

    let rm_auth = auth.clone();
    let remove = move |ch: Chapter| {
        let auth = rm_auth.clone();
        spawn(async move {
            match auth.api.chapter_remove(ch.id).await {
                Ok(()) => chapters_gen += 1,
                Err(e) => error.set(Some(e.user_message())),
            }
        });
    };

    let Some(m) = manga() else {
        return rsx! {
            div { class: "detail-page", div { class: "detail-inner",
                if let Some(e) = error() { crate::pages::account::Alert { text: e } } else { div { class: "skeleton sd-sk" } }
            } }
        };
    };
    let all = chapters();
    let mut langs: Vec<String> = all.iter().map(|c| c.lang.clone()).collect();
    langs.sort();
    langs.dedup();
    let cur_lang = lang();
    let visible: Vec<&Chapter> = all.iter().filter(|c| cur_lang == "all" || c.lang == cur_lang).collect();
    let next = next_to_read(&visible, m.chapters_read).cloned();
    let next_number = all.iter().map(|c| c.number).fold(0.0_f64, f64::max).floor() as i64 + 1;
    let d = detail();
    let desc = plain_description(d.as_ref().and_then(|d| d.description.as_deref()));
    let native = d.as_ref().and_then(|d| d.title.native.clone()).unwrap_or_default();
    let subtitle = [m.english_name.clone(), native].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let start = d.as_ref().and_then(|d| format_fuzzy(d.start_date.as_ref()));
    let end = d.as_ref().and_then(|d| format_fuzzy(d.end_date.as_ref()));
    let site = d.as_ref().map(|d| d.site_url.clone()).unwrap_or_default();
    let banner = d.as_ref().and_then(|d| d.banner_image.clone()).filter(|b| !b.is_empty());
    let pct = m.progress() * 100.0;
    let mal_link = m.mal_link.clone();
    let digital_url = m.digital_url.clone();
    let lang_options: Vec<SegmentOption> = std::iter::once(SegmentOption::new("all", "Hepsi", None))
        .chain(langs.iter().map(|l| SegmentOption::new(l.clone(), if l.is_empty() { "—".to_string() } else { l.to_uppercase() }, None)))
        .collect();
    let mid = m.id;

    rsx! {
        div { class: "detail-page", id: "manga-detail",
            div { class: "detail-inner",
                div { class: "row",
                    Button { label: "Manga", icon: IconName::Back, variant: ButtonVariant::Ghost, onclick: move |_| nav.go(Route::Manga) }
                }
                if let Some(b) = banner { div { class: "md-banner", style: "background-image: url(\"{b}\");" } }
                if let Some(e) = error() {
                    div { class: "row gap-2",
                        div { class: "pf-fill", crate::pages::account::Alert { text: e } }
                        IconButton { icon: IconName::Close, label: "Kapat", onclick: move |_| error.set(None) }
                    }
                }
                div { class: "sd-card sd-hero",
                    if !m.cover.is_empty() {
                        img { class: "sd-cover", src: "{m.cover}", alt: "" }
                    }
                    div { class: "col gap-2 pf-fill",
                        div { class: "row gap-2 sd-title-row",
                            div { class: "col pf-fill",
                                span { class: "sd-name", id: "md-name", "{m.name}" }
                                if !subtitle.is_empty() { span { class: "sd-meta", "{subtitle}" } }
                            }
                            IconButton { id: "md-edit", icon: IconName::Edit, label: "Düzenle", onclick: move |_| editing.set(true) }
                        }
                        div { class: "row gap-2 wrap",
                            MangaStatusChip { status: m.read_status.clone() }
                            if let Some(f) = read_format_label(&m.read_format) { span { class: "sd-chip outline", "{f}" } }
                            if let Some(dc) = m.digital_chapter {
                                span { class: if digital_url.is_empty() { "sd-chip outline accent-text" } else { "sd-chip outline accent-text mg-link" },
                                    id: "md-digital",
                                    onclick: move |_| if !digital_url.is_empty() { open_external(&digital_url) },
                                    {format!("Dijitalde bölüm {}{}", num_text(dc), if m.digital_site.is_empty() { String::new() } else { format!(" · {}", m.digital_site) })}
                                }
                            }
                            if !m.series_name.is_empty() { span { class: "sd-chip outline", "Seri: {m.series_name}" } }
                            if !m.format.is_empty() { span { class: "sd-chip", "{format_label(&m.format)}" } }
                            if !m.status.is_empty() { span { class: "sd-chip", "{pub_status_label(&m.status)}" } }
                            if m.mal_score > 0.0 { span { class: "sd-chip", "Ortalama {m.mal_score:.1}" } }
                            if m.score > 0.0 { span { class: "sd-chip accent", "Puanım {num_text(m.score)}" } }
                        }
                        div { class: "col gap-1 sd-progress-box",
                            span { class: "t-meta muted", "{progress_text(m.chapters_read, m.total_chapters)} bölüm · {progress_text(m.volumes_read, m.total_volumes)} cilt" }
                            if m.total_chapters > 0 {
                                div { class: "sd-progress", div { class: "sd-progress-fill", style: "width: {pct}%;" } }
                            }
                        }
                        GenreChips { genres: m.genres.join(", "), max: 12, align_start: true }
                        if !desc.is_empty() { span { class: "sd-plot md-desc", id: "md-desc", "{desc}" } }
                        div { class: "row gap-3 wrap md-facts",
                            if let Some(s) = start { span { "Başlangıç: {s}" } }
                            if let Some(e) = end { span { "Bitiş: {e}" } }
                            if !site.is_empty() { span { class: "mg-link", onclick: move |_| open_external(&site), "AniList ↗" } }
                            if !mal_link.is_empty() { span { class: "mg-link", onclick: move |_| open_external(&mal_link), "MyAnimeList ↗" } }
                        }
                        if let Some(n) = next {
                            div { class: "row",
                                Button { id: "md-continue", variant: ButtonVariant::Primary, icon: IconName::Manga,
                                    label: format!("{}: Bölüm {}", if m.chapters_read > 0 { "Devam et" } else { "Okumaya başla" }, chapter_number_text(n.number)),
                                    onclick: move |_| nav.go(Route::MangaRead(mid, n.id)) }
                            }
                        }
                    }
                }
                div { class: "sd-card",
                    div { class: "row gap-2 wrap md-ch-head",
                        span { class: "sd-card-title pf-fill", "Bölümler ({visible.len()})" }
                        if langs.len() > 1 {
                            Segmented { id: "md-lang", options: lang_options, value: cur_lang.clone(), on_change: move |v| lang.set(v) }
                        }
                    }
                    if visible.is_empty() {
                        span { class: "t-meta muted", id: "md-no-chapters", "Henüz bölüm yok. Aşağıdan kütüphanendeki CBZ dosyalarını ekleyebilirsin." }
                    } else {
                        div { class: "md-chapters", id: "md-chapters",
                            for ch in visible.iter().map(|c| (*c).clone()) {
                                {
                                    let read = ch.number <= m.chapters_read as f64;
                                    let (cid, ch2) = (ch.id, ch.clone());
                                    let can_delete = is_admin || !ch.file_path.is_empty();
                                    rsx! {
                                        div { key: "{ch.id}", class: "md-ch row gap-2",
                                            div { class: if read { "col pf-fill md-ch-link read" } else { "col pf-fill md-ch-link" }, role: "link",
                                                onclick: move |_| nav.go(Route::MangaRead(mid, cid)),
                                                span { class: "md-ch-title ellipsis", "{ch.label()}" }
                                                span { class: "md-ch-meta ellipsis", "{ch.meta()}" }
                                            }
                                            if !ch.file_path.is_empty() {
                                                Tooltip { text: format!("Kütüphanemde: {}", ch.file_path), placement: TooltipPlacement::Bottom,
                                                    span { class: "md-ch-icon", Icon { name: IconName::Cloud, class: "icon-s".to_string() } }
                                                }
                                            }
                                            if can_delete {
                                                IconButton { icon: IconName::Trash, label: "Sil", onclick: move |_| confirm.set(Some(ch2.clone())) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "sd-card md-tools",
                    div { class: "md-tools-grid",
                        div { class: "pf-fill", LibrarySettings {} }
                        div { class: "pf-fill", LibraryChapterForm { manga: m.clone(), next_number, on_changed: move |_| chapters_gen += 1 } }
                    }
                    if is_admin {
                        MangaDexPanel { manga: m.clone(), on_changed: move |_| chapters_gen += 1 }
                    }
                }
            }
            if editing() {
                MangaEditor { manga: Some(m.clone()), on_close: move |_| editing.set(false), on_saved: move |nm: Manga| { editing.set(false); manga.set(Some(nm)); } }
            }
            if let Some(ch) = confirm() {
                ConfirmationDialog {
                    title: "Bölümü sil",
                    message: format!("{} silinsin mi?", ch.label()),
                    confirm_label: "Sil",
                    destructive: true,
                    on_confirm: move |_| { confirm.set(None); remove(ch.clone()) },
                    on_cancel: move |_| confirm.set(None),
                }
            }
        }
    }
}

/// Web `LibrarySettings`: kütüphane türü, adresi ve girişi. Şifre kimlik deposunda tutulur.
#[component]
pub fn LibrarySettings() -> Element {
    let auth = use_auth();
    let mut ui = crate::state::ui::use_ui();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let store = auth.store.clone();
    let mut cfg = use_signal(|| prefs.peek().manga_library.clone());
    let load_store = store.clone();
    let mut password = use_signal(move || load_store.load_secret(PASSWORD_KEY).unwrap_or_default());
    let mut saved = use_signal(|| false);
    let mut set = move |f: Box<dyn FnOnce(&mut LibraryConfig)>| {
        saved.set(false);
        f(&mut cfg.write());
    };
    let c = cfg();
    let kind_options =
        vec![MenuOption::new("webdav", "WebDAV"), MenuOption::new("http", "HTTP (Caddy)"), MenuOption::new("local", "Yerel klasör")];
    let save_store = store.clone();
    rsx! {
        div { class: "col gap-2", id: "library-settings",
            span { class: "sd-card-title", "Manga kütüphanem" }
            span { class: "t-meta muted",
                "CBZ dosyaları kendi sunucunda ya da bilgisayarında durur; bu ayarlar yalnızca bu bilgisayarda saklanır (şifre Windows Kimlik Bilgileri Yöneticisi'nde) ve Kiroku'ya gönderilmez."
            }
            div { class: "md-lib-grid",
                div { class: "md-lib-kind",
                    crate::pages::screen::LabeledDropdown { label: "Tür",
                        Dropdown { id: "lib-kind", label: "Tür", value: c.kind.key().to_string(), options: kind_options,
                            on_change: move |v: String| set(Box::new(move |c| c.kind = LibraryKind::from_key(&v))) }
                    }
                }
                if c.kind != LibraryKind::Local {
                    div { class: "pf-fill",
                        TextField { id: "lib-url", label: "Kütüphane adresi", placeholder: "https://…/Manga", value: c.url.clone(),
                            on_input: move |v: String| set(Box::new(move |c| c.url = v.trim().to_string())) }
                    }
                } else {
                    div { class: "row gap-2 pf-fill md-lib-folder",
                        Button { id: "lib-pick", label: "Klasör seç", icon: IconName::Folder, variant: ButtonVariant::Secondary, onclick: move |_| {
                            if let Some(p) = rfd::FileDialog::new().set_title("Manga kütüphanesi klasörü").pick_folder() {
                                let path = p.display().to_string();
                                set(Box::new(move |c| c.local_path = path));
                            }
                        } }
                        span { class: "t-meta muted ellipsis pf-fill", id: "lib-folder",
                            if c.local_path.is_empty() { "Klasör seçilmedi" } else { "{c.local_path}" }
                        }
                    }
                }
            }
            if c.kind != LibraryKind::Local {
                div { class: "se-grid",
                    TextField { id: "lib-user", label: "Kullanıcı", value: c.username.clone(), on_input: move |v: String| set(Box::new(move |c| c.username = v)) }
                    TextField { id: "lib-pass", label: "Şifre", password: true, value: password(), on_input: move |v: String| { saved.set(false); password.set(v) } }
                }
            }
            div { class: "row",
                Button { id: "lib-save", label: if saved() { "Kaydedildi" } else { "Kaydet" }, variant: ButtonVariant::Primary, onclick: move |_| {
                    let c = cfg.peek().clone();
                    let pw = if c.kind == LibraryKind::Local || c.username.is_empty() { String::new() } else { password.peek().clone() };
                    match save_store.save_secret(PASSWORD_KEY, &pw) {
                        Ok(()) => {
                            prefs.write().manga_library = c;
                            saved.set(true);
                        }
                        Err(e) => ui.error(e.user_message()),
                    }
                } }
            }
        }
    }
}

/// Web `LibraryChapterForm`: kütüphanede zaten duran bir CBZ'yi kaydeder. Dosya seçmek (isteğe bağlı)
/// sayfa sayısını ve ComicInfo.xml alanlarını doldurur; dosya yalnızca yerelde okunur, yüklenmez.
#[component]
pub fn LibraryChapterForm(manga: Manga, next_number: i64, on_changed: EventHandler<()>) -> Element {
    let auth = use_auth();
    let prefs: Signal<LocalPrefs> = use_context();
    let mut number = use_signal(|| next_number.to_string());
    let mut title = use_signal(String::new);
    let mut lang = use_signal(|| "tr".to_string());
    let mut scanlator = use_signal(String::new);
    let mut page_count = use_signal(|| 0usize);
    let mut path = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut msg = use_signal(|| None::<(bool, String)>);
    // Yeni bölüm eklendikçe önerilen numara güncellenir (kullanıcı yazmadıysa)
    let mut last_next = use_signal(|| next_number);
    if *last_next.peek() != next_number {
        last_next.set(next_number);
        number.set(next_number.to_string());
    }
    let num_value = number().trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let auto_path = library_path(&manga.name, num_value, &title());
    let series_folder = library_path(&manga.name, 0.0, "").split('/').next().unwrap_or("").to_string();

    let inspect = move |_| {
        let Some(file) = rfd::FileDialog::new().set_title("CBZ dosyası seç").add_filter("CBZ", &["cbz", "zip"]).pick_file() else {
            return;
        };
        let bytes = match std::fs::read(&file) {
            Ok(b) => b,
            Err(_) => {
                msg.set(Some((false, "CBZ okunamadı: dosya açılamadı".into())));
                return;
            }
        };
        match open_cbz(&bytes) {
            Ok(c) => {
                page_count.set(c.pages.len());
                let info = |k: &str| c.comic_info.get(k).filter(|v| !v.is_empty()).cloned();
                if let Some(n) = info("Number") {
                    number.set(n);
                }
                if let Some(t) = info("Title") {
                    title.set(t);
                }
                if let Some(l) = info("LanguageISO") {
                    lang.set(l.to_lowercase());
                }
                if let Some(s) = info("Translator").or_else(|| info("ScanInformation")) {
                    scanlator.set(s);
                }
                // Yerel kütüphanenin içindeki dosyanın yolu köke göre; değilse '<Seri>/<dosya>'
                let cfg = prefs.peek().manga_library.clone();
                let rel = (cfg.kind == LibraryKind::Local && !cfg.local_path.is_empty())
                    .then(|| file.strip_prefix(&cfg.local_path).ok().map(|p| p.to_string_lossy().replace('\\', "/")))
                    .flatten();
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                path.set(rel.unwrap_or_else(|| format!("{series_folder}/{name}")));
                msg.set(None);
            }
            Err(e) => msg.set(Some((false, format!("CBZ okunamadı: {e}")))),
        }
    };

    let save_auth = auth.clone();
    let mid = manga.id;
    let save = move |_| {
        if *busy.peek() {
            return;
        }
        let n = number.peek().trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
        let t = title.peek().clone();
        let p = path.peek().trim().to_string();
        let file_path = if p.is_empty() { library_path(&manga.name, n, &t) } else { p };
        let body = serde_json::json!({
            "filePath": file_path, "number": n, "title": t, "lang": lang.peek().clone(),
            "scanlator": scanlator.peek().clone(), "pageCount": *page_count.peek(),
        });
        busy.set(true);
        msg.set(None);
        let auth = save_auth.clone();
        spawn(async move {
            match auth.api.chapter_register(mid, &body).await {
                Ok(_) => {
                    msg.set(Some((true, "Bölüm eklendi".into())));
                    title.set(String::new());
                    path.set(String::new());
                    page_count.set(0);
                    on_changed.call(());
                }
                Err(e) => {
                    auth.handle_error(&e);
                    msg.set(Some((false, e.user_message())));
                }
            }
            busy.set(false);
        });
    };

    let pc = page_count();
    rsx! {
        div { class: "col gap-2", id: "library-chapter-form",
            span { class: "sd-card-title", "Kütüphaneden bölüm ekle" }
            if let Some((ok, text)) = msg() { crate::pages::account::Alert { text, success: ok } }
            div { class: "md-chform",
                div { class: "md-ch-num", TextField { id: "lc-number", label: "Bölüm", value: number(), on_input: move |v| number.set(v) } }
                div { class: "pf-fill", TextField { id: "lc-title", label: "Başlık", value: title(), on_input: move |v| title.set(v) } }
                div { class: "md-ch-lang", TextField { id: "lc-lang", label: "Dil", value: lang(), on_input: move |v: String| lang.set(v.to_lowercase()) } }
            }
            TextField { id: "lc-scan", label: "Çeviri grubu", value: scanlator(), on_input: move |v| scanlator.set(v) }
            TextField { id: "lc-path", label: "Dosya yolu", placeholder: auto_path, value: path(), on_input: move |v| path.set(v),
                hint: if pc > 0 { format!("{pc} sayfa") } else { "Kütüphane köküne göre".to_string() } }
            div { class: "row gap-2",
                Button { id: "lc-inspect", label: "CBZ'den doldur", icon: IconName::Upload, variant: ButtonVariant::Secondary, onclick: inspect }
                Button { id: "lc-save", label: "Ekle", variant: ButtonVariant::Primary, disabled: busy(), onclick: save }
            }
        }
    }
}

/// Web `MangaDexPanel` (yönetici): MangaDex başlığını bağlar ve bölüm listesini (yalnızca bilgi) kaydeder
#[component]
pub fn MangaDexPanel(manga: Manga, on_changed: EventHandler<()>) -> Element {
    let auth = use_auth();
    let mut query = use_signal(|| manga.name.clone());
    let mut hits = use_signal(|| None::<Vec<MangaDexHit>>);
    let mut linked = use_signal(|| manga.mangadex_id.clone());
    let mut langs = use_signal(|| vec!["tr".to_string(), "en".to_string()]);
    let mut busy = use_signal(String::new);
    let mut msg = use_signal(|| None::<(bool, String)>);
    let mid = manga.id;
    let mal = (manga.mal_id > 0).then_some(manga.mal_id);

    let search_auth = auth.clone();
    let search = use_callback(move |_: ()| {
        if !busy.peek().is_empty() {
            return;
        }
        let auth = search_auth.clone();
        let q = query.peek().clone();
        busy.set("search".into());
        msg.set(None);
        spawn(async move {
            match auth.api.mangadex_search(&q, mal).await {
                Ok(h) => hits.set(Some(h)),
                Err(e) => msg.set(Some((false, e.user_message()))),
            }
            busy.set(String::new());
        });
    });
    let link_auth = auth.clone();
    let link = move |uuid: String| {
        let auth = link_auth.clone();
        busy.set("link".into());
        msg.set(None);
        spawn(async move {
            match auth.api.manga_link_mangadex(mid, &uuid).await {
                Ok(()) => {
                    linked.set(uuid);
                    hits.set(None);
                }
                Err(e) => msg.set(Some((false, e.user_message()))),
            }
            busy.set(String::new());
        });
    };
    let import_auth = auth.clone();
    let import = move |_| {
        let auth = import_auth.clone();
        let (uuid, ls) = (linked.peek().clone(), langs.peek().clone());
        busy.set("import".into());
        msg.set(None);
        spawn(async move {
            let r = async {
                let list = auth.api.mangadex_chapters(&uuid, &ls).await?;
                if list.is_empty() {
                    return Ok(None);
                }
                auth.api.manga_save_mangadex(mid, &list).await.map(Some)
            }
            .await;
            match r {
                Ok(None) => msg.set(Some((false, "Seçilen dillerde okunabilir bölüm yok".into()))),
                Ok(Some(n)) => {
                    msg.set(Some((true, format!("{n} bölüm kaydedildi"))));
                    on_changed.call(());
                }
                Err(e) => msg.set(Some((false, e.user_message()))),
            }
            busy.set(String::new());
        });
    };

    let l = linked();
    let short: String = l.chars().take(8).collect();
    let md_url = format!("https://mangadex.org/title/{l}");
    let is_busy = !busy().is_empty();
    rsx! {
        div { class: "col gap-2 md-dex", id: "mangadex-panel",
            span { class: "sd-card-title", "MangaDex" }
            if let Some((ok, text)) = msg() { crate::pages::account::Alert { text, success: ok } }
            if !l.is_empty() {
                div { class: "row gap-3 wrap",
                    span { class: "t-meta muted", "Bağlı: " span { class: "mg-link", onclick: move |_| open_external(&md_url), "{short}…" } }
                    for (code, label) in [("tr", "Türkçe"), ("en", "İngilizce")] {
                        div { key: "{code}", class: "row gap-2",
                            Toggle { id: "md-lang-{code}", label, checked: langs().iter().any(|x| x == code), on_change: move |on: bool| {
                                let mut w = langs.write();
                                w.retain(|x| x != code);
                                if on { w.push(code.to_string()); }
                            } }
                            span { class: "t-body", "{label}" }
                        }
                    }
                    Button { id: "md-import", variant: ButtonVariant::Primary, disabled: langs().is_empty() || is_busy,
                        label: if busy() == "import" { "Alınıyor…" } else { "Bölüm listesini güncelle" }, onclick: import }
                    Button { label: "Değiştir", variant: ButtonVariant::Ghost, onclick: move |_| { linked.set(String::new()); hits.set(None); } }
                }
            } else {
                div { class: "row gap-2",
                    div { class: "pf-fill",
                        TextField { id: "md-query", label: "MangaDex'te ara", value: query(), on_input: move |v| query.set(v), on_enter: move |_| search(()) }
                    }
                    Button { id: "md-search", label: if busy() == "search" { "Aranıyor…" } else { "Ara" }, variant: ButtonVariant::Secondary, disabled: is_busy, onclick: move |_| search(()) }
                }
                if let Some(list) = hits() {
                    if list.is_empty() { span { class: "t-meta muted", "Sonuç yok" } }
                    div { class: "imdb-results",
                        for h in list {
                            {
                                let uuid = h.id.clone();
                                let mut link = link.clone();
                                let matched = mal.is_some() && h.mal_id == mal;
                                rsx! {
                                    div { key: "{h.id}", class: "imdb-hit", role: "button", onclick: move |_| link(uuid.clone()),
                                        if !h.cover.is_empty() { img { src: "{h.cover}", alt: "" } } else { div { class: "bk-hit-empty" } }
                                        div { class: "col pf-fill",
                                            span { class: "imdb-hit-name ellipsis", {format!("{}{}", h.title, if matched { " · MAL eşleşmesi" } else { "" })} }
                                            span { class: "imdb-hit-meta ellipsis", "{h.meta()}" }
                                        }
                                    }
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
.md-banner { height: 200px; border-radius: 16px; background-size: cover; background-position: center; flex-shrink: 0; }
.md-desc { max-height: 220px; overflow-y: auto; }
.md-facts { font-size: 12.5px; color: var(--text-muted); }
.md-ch-head { align-items: center; }
.md-chapters { display: flex; flex-direction: column; max-height: 520px; overflow-y: auto; }
.md-ch { align-items: center; padding: 6px 8px; border-radius: 8px; }
.md-ch:hover { background: var(--surface-2); }
.md-ch-link { cursor: pointer; min-width: 0; }
.md-ch-title { font-size: 14px; font-weight: 600; color: var(--text); }
.md-ch-link.read .md-ch-title { font-weight: 400; color: var(--text-muted); }
.md-ch-meta { font-size: 11.5px; color: var(--text-faint); }
.md-ch-icon { color: var(--text-muted); display: flex; }
.md-tools { gap: 24px; }
.md-tools-grid { display: flex; gap: 24px; align-items: flex-start; }
.md-lib-grid { display: flex; gap: 8px; align-items: flex-end; }
.md-lib-kind { width: 160px; flex-shrink: 0; }
.md-lib-folder { align-items: center; min-width: 0; }
.md-chform { display: flex; gap: 8px; }
.md-ch-num { width: 90px; flex-shrink: 0; }
.md-ch-lang { width: 80px; flex-shrink: 0; }
.accent-text { color: var(--accent); border-color: var(--accent); }
"#;
