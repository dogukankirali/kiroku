//! Manga okuyucu (web `app/manga/read/page.tsx`, `lib/chapterPages.ts`): dikey (webtoon) ya da
//! sayfa sayfa okuma, sağdan sola seçeneği, genişliğe/yüksekliğe sığdırma, klavye ve dokunma
//! bölgeleriyle gezinme, önden yükleme, önceki/sonraki bölüm. Bölüm bitince okunan bölüm
//! kaydedilir; kalınan sayfa bölüm başına hatırlanır.
//!
//! Sayfa kaynakları:
//! - Kütüphane bölümleri (`file_path`): orijinal CBZ kullanıcının kütüphanesinden (WebDAV, HTTP ya
//!   da yerel klasör) ya da okuyucuda seçilen dosyadan okunur; sayfalar data adresi olarak gösterilir.
//! - MangaDex bölümleri: at-home adresleri doğrudan indirilir; olmazsa Worker'ın görsel vekili denenir.
//!
//! Okuyucu kabuk (kenar çubuğu, üst çubuk) olmadan tüm pencereyi kaplar (web'de tam ekran katman).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use dioxus::html::geometry::PixelsVector2D;
use dioxus::html::{Key, ScrollBehavior};
use dioxus::prelude::*;

use crate::api::ApiClient;
use crate::api::manga::*;
use crate::components::*;
use crate::manga_library::{CbzPage, LibraryError, LibraryKind, data_url, open_cbz, read_file};
use crate::pages::manga::library_access;
use crate::router::Route;
use crate::state::prefs::{LocalPrefs, ReaderSettings};
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};

/// Uzak sayfalar için yer tutucu yüksekliği (web: 900 px)
const PLACEHOLDER_H: f64 = 900.0;
/// Dikey modda mevcut sayfanın iki yanında çizilen sayfa sayısı (web: 6)
const WINDOW: usize = 6;

#[derive(Clone)]
enum Source {
    Cbz(Arc<Vec<CbzPage>>),
    Dex(Arc<Vec<String>>),
}

impl Source {
    fn count(&self) -> usize {
        match self {
            Self::Cbz(p) => p.len(),
            Self::Dex(u) => u.len(),
        }
    }
}

/// MangaDex sayfası: önce at-home sunucusundan doğrudan, olmazsa Worker vekilinden
async fn fetch_dex_page(api: &ApiClient, url: &str) -> Result<String, ()> {
    let direct = async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
            .build()
            .ok()?;
        let res = client.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        let kind = res.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("image/jpeg").to_string();
        let bytes = res.bytes().await.ok()?;
        Some(data_url(&kind, &bytes))
    }
    .await;
    if let Some(u) = direct {
        return Ok(u);
    }
    tracing::debug!("MangaDex sayfası doğrudan alınamadı, vekil deneniyor");
    match api.mangadex_image(url).await {
        Ok((bytes, kind)) => Ok(data_url(if kind.is_empty() { "image/jpeg" } else { &kind }, &bytes)),
        Err(_) => Err(()),
    }
}

/// Dikey modda kaydırma konumundaki sayfa: görünümün ortasından geçen sayfa
fn page_at(heights: &[f64], scroll_top: f64, viewport: f64) -> usize {
    let mid = scroll_top + viewport * 0.5;
    let mut y = 0.0;
    for (i, h) in heights.iter().enumerate() {
        y += h;
        if y > mid {
            return i;
        }
    }
    heights.len().saturating_sub(1)
}

fn offset_of(heights: &[f64], page: usize) -> f64 {
    heights.iter().take(page).sum()
}

#[component]
pub fn MangaReaderPage(manga_id: i64, chapter_id: i64) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let settings: ReaderSettings = prefs.read().reader;
    let mut manga = use_signal(|| None::<Manga>);
    let mut chapters = use_signal(Vec::<Chapter>::new);
    let mut source = use_signal(|| None::<Source>);
    let mut urls = use_signal(HashMap::<usize, Result<String, ()>>::new);
    let mut requested = use_signal(HashSet::<usize>::new);
    let mut page = use_signal(|| 0usize);
    let mut bars = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut lib_error = use_signal(|| None::<LibraryError>);
    let mut retry = use_signal(|| 0u32);
    let mut finished = use_signal(|| false);
    let mut heights = use_signal(Vec::<f64>::new);
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut view = use_signal(|| (1200.0_f64, 900.0_f64));
    let mut container = use_signal(|| None::<Rc<MountedData>>);
    let mut restore = use_signal(|| None::<usize>);
    let mut slider_el = use_signal(|| None::<Rc<MountedData>>);

    use_drop(move || {
        ui.register_content(None);
        ui.focus_shell();
    });

    // Manga ve bölüm listesi
    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            let (m, list) = futures_util::join!(auth.api.manga_get(manga_id), auth.api.chapters(manga_id));
            match (m, list) {
                (Ok(m), Ok(list)) => {
                    manga.set(Some(m));
                    chapters.set(list);
                }
                (Err(e), _) | (_, Err(e)) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                }
            }
        });
    });

    let chapter = chapters.read().iter().find(|c| c.id == chapter_id).cloned();

    // Sayfa kaynağı (bölüm listesi gelince ve "tekrar dene"de)
    let src_auth = auth.clone();
    use_effect(move || {
        let _ = retry();
        let Some(ch) = chapters.read().iter().find(|c| c.id == chapter_id).cloned() else { return };
        let auth = src_auth.clone();
        source.set(None);
        urls.set(HashMap::new());
        requested.set(HashSet::new());
        lib_error.set(None);
        finished.set(false);
        spawn(async move {
            let src: Result<Source, String> = if !ch.file_path.is_empty() {
                let access = library_access(&auth, &prefs.peek());
                match read_file(&access, &ch.file_path).await {
                    Ok(bytes) => match open_cbz(&bytes) {
                        Ok(c) if !c.pages.is_empty() => Ok(Source::Cbz(Arc::new(c.pages))),
                        Ok(_) => Err("CBZ içinde gösterilebilir sayfa yok (JPEG, PNG, WebP, GIF)".into()),
                        Err(e) => Err(e.to_string()),
                    },
                    Err(e) => {
                        lib_error.set(Some(e));
                        return;
                    }
                }
            } else if ch.source == "mangadex" {
                match auth.api.mangadex_pages(&ch.external_id).await {
                    Ok(list) if !list.is_empty() => Ok(Source::Dex(Arc::new(list))),
                    Ok(_) => Err("Bölümde sayfa yok".into()),
                    Err(e) => {
                        auth.handle_error(&e);
                        Err(e.user_message())
                    }
                }
            } else {
                Err(format!("Bu kaynaktan ({}) okunamıyor", ch.source))
            };
            match src {
                Ok(s) => {
                    let n = s.count();
                    let saved = prefs.peek().reader_positions.get(&ch.id).copied().unwrap_or(0).min(n.saturating_sub(1));
                    heights.set(vec![PLACEHOLDER_H; n]);
                    page.set(saved);
                    restore.set((saved > 0).then_some(saved));
                    source.set(Some(s));
                }
                Err(e) => error.set(Some(format!("Bölüm açılamadı: {e}"))),
            }
        });
    });

    // Görünen pencere + önden yükleme; uzaktaki CBZ sayfalarının data adresleri bırakılır
    let fetch_auth = auth.clone();
    use_effect(move || {
        let p = page();
        let vertical = prefs.read().reader.vertical;
        let Some(src) = source() else { return };
        let n = src.count();
        let (from, to) = if vertical { (p.saturating_sub(WINDOW), (p + WINDOW + 1).min(n)) } else { (p, (p + 4).min(n)) };
        let mut wanted: Vec<usize> = (from..to).collect();
        if vertical {
            wanted.extend(0..2.min(n));
        }
        if let Source::Cbz(pages) = &src {
            let mut map = urls.write();
            map.retain(|i, _| (*i as isize - p as isize).unsigned_abs() <= WINDOW * 2 || *i < 2);
            for i in wanted {
                map.entry(i).or_insert_with(|| Ok(pages[i].data_url()));
            }
            return;
        }
        let Source::Dex(list) = src else { return };
        for i in wanted {
            if requested.peek().contains(&i) {
                continue;
            }
            requested.write().insert(i);
            let (auth, url) = (fetch_auth.clone(), list[i].clone());
            spawn(async move {
                let r = fetch_dex_page(&auth.api, &url).await;
                urls.write().insert(i, r);
            });
        }
    });

    // Konumu hatırla; son sayfaya gelince bölüm okundu sayılır (bir kez)
    let progress_auth = auth.clone();
    use_effect(move || {
        let p = page();
        let Some(n) = source.read().as_ref().map(Source::count) else { return };
        let Some(ch) = chapters.peek().iter().find(|c| c.id == chapter_id).cloned() else { return };
        if prefs.peek().reader_positions.get(&ch.id).copied() != Some(p) || p == 0 || p + 1 >= n {
            prefs.write().set_reader_position(ch.id, p, n);
        }
        if p + 1 >= n && !*finished.peek() {
            finished.set(true);
            let read = manga.peek().as_ref().map(|m| m.chapters_read).unwrap_or(0);
            let num = ch.number.floor() as i64;
            if ch.number >= 1.0 && read < num {
                let auth = progress_auth.clone();
                spawn(async move {
                    if let Ok(m) = auth.api.manga_save_progress(manga_id, num).await {
                        manga.set(Some(m));
                    }
                });
            }
        }
    });

    let (prev, next) = match &chapter {
        Some(c) => neighbours(&chapters.read(), c),
        None => (None, None),
    };
    let go_chapter = use_callback(move |c: Option<Chapter>| {
        if let Some(c) = c {
            nav.go(Route::MangaRead(manga_id, c.id));
        }
    });
    let close = use_callback(move |_: ()| nav.go(Route::MangaDetail(manga_id)));

    let scroll_to = move |y: f64| {
        if let Some(el) = container.peek().clone() {
            spawn(async move {
                let _ = el.scroll(PixelsVector2D::new(0.0, y.max(0.0)), ScrollBehavior::Instant).await;
            });
        }
    };

    // Dikey: konumu geri yükle (ilk ölçümler gelince)
    use_effect(move || {
        let Some(p) = restore() else { return };
        let h = heights.read().clone();
        if h.len() > p && settings.vertical {
            restore.set(None);
            let y = offset_of(&h, p);
            spawn(async move {
                crate::utils::time::sleep_ms(50).await;
                scroll_to(y);
            });
        }
    });

    let next_s = next.clone();
    let prev_s = prev.clone();
    let step = use_callback(move |dir: i32| {
        let Some(n) = source.peek().as_ref().map(Source::count) else { return };
        if prefs.peek().reader.vertical {
            let (_, h) = *view.peek();
            scroll_to(*scroll_top.peek() + dir as f64 * h * 0.85);
            return;
        }
        let target = *page.peek() as i64 + dir as i64;
        if target >= n as i64 {
            go_chapter(next_s.clone());
        } else if target < 0 {
            go_chapter(prev_s.clone());
        } else {
            page.set(target as usize);
            scroll_to(0.0);
        }
    });

    let key_next = next.clone();
    let key_prev = prev.clone();
    let onkeydown = move |e: KeyboardEvent| {
        if *ui.text_input_focused.peek() {
            return;
        }
        let s = prefs.peek().reader;
        let shift = e.modifiers().shift();
        let (fwd, back) = if s.rtl { (NamedKey::ArrowLeft, NamedKey::ArrowRight) } else { (NamedKey::ArrowRight, NamedKey::ArrowLeft) };
        let key = e.key();
        let handled = match &key {
            Key::Named(k) if *k == fwd || *k == NamedKey::PageDown || (!s.vertical && *k == NamedKey::ArrowDown) => {
                step(1);
                true
            }
            Key::Named(k) if *k == back || *k == NamedKey::PageUp || (!s.vertical && *k == NamedKey::ArrowUp) => {
                step(-1);
                true
            }
            Key::Character(c) if c == " " => {
                step(if shift { -1 } else { 1 });
                true
            }
            Key::Character(c) if c == "]" || c.eq_ignore_ascii_case("n") => {
                go_chapter(key_next.clone());
                true
            }
            Key::Character(c) if c == "[" || c.eq_ignore_ascii_case("p") => {
                go_chapter(key_prev.clone());
                true
            }
            Key::Named(NamedKey::Escape) => {
                close(());
                true
            }
            _ => false,
        };
        if handled {
            e.prevent_default();
            e.stop_propagation();
        }
    };

    // Dokunma bölgeleri: kenar üçte birlikler sayfa çevirir (sağdan solada ters), orta araç çubuğunu açar/kapatır
    let ontap = move |e: MouseEvent| {
        let (w, _) = *view.peek();
        let x = e.client_coordinates().x / w.max(1.0);
        let s = prefs.peek().reader;
        if s.vertical || (x > 0.33 && x < 0.67) {
            bars.toggle();
            return;
        }
        let right = x >= 0.67;
        step(if right != s.rtl { 1 } else { -1 });
    };

    let mut update = move |f: Box<dyn FnOnce(&mut ReaderSettings)>| {
        let mut p = prefs.write();
        f(&mut p.reader);
    };

    let m = manga();
    let src = source();
    let count = src.as_ref().map(Source::count).unwrap_or(0);
    let cur = page().min(count.saturating_sub(1));
    let map = urls();
    let (_, vh) = view();
    let same_lang: Vec<MenuOption> = match &chapter {
        Some(c) => chapters.read().iter().filter(|x| x.lang == c.lang).map(|x| MenuOption::new(x.id.to_string(), x.label())).collect(),
        None => Vec::new(),
    };
    let bars_on = bars();
    let mode_value = if settings.vertical { "vertical" } else { "paged" }.to_string();
    let img_style = |vertical: bool| -> String {
        match (vertical, settings.fit_width) {
            (true, true) => "width: 100%;".into(),
            (true, false) => format!("max-width: 100%; max-height: {vh}px;"),
            (false, true) => "width: 100%;".into(),
            (false, false) => format!("max-width: 100%; max-height: {vh}px;"),
        }
    };
    let column_class = if settings.vertical && settings.fit_width { "rd-column narrow" } else { "rd-column" };
    let (prev_b, next_b, prev_e, next_e) = (prev.clone(), next.clone(), prev.clone(), next.clone());
    let slider_pct = if count > 1 { cur as f64 / (count - 1) as f64 * 100.0 } else { 0.0 };
    // Kaydırıcı: tıklanan noktanın oranı, kaydırıcının ekrandaki dikdörtgeninden hesaplanır
    let set_from_slider = move |client_x: f64| {
        let Some(el) = slider_el.peek().clone() else { return };
        spawn(async move {
            let Ok(rect) = el.get_client_rect().await else { return };
            let n = source.peek().as_ref().map(Source::count).unwrap_or(0);
            if n == 0 || rect.size.width <= 0.0 {
                return;
            }
            let mut frac = ((client_x - rect.origin.x) / rect.size.width).clamp(0.0, 1.0);
            if prefs.peek().reader.rtl {
                frac = 1.0 - frac;
            }
            let p = (frac * (n - 1) as f64).round() as usize;
            page.set(p);
            if prefs.peek().reader.vertical {
                scroll_to(offset_of(&heights.peek(), p));
            }
        });
    };

    if let Some(e) = error() {
        return rsx! {
            div { class: "reader", id: "reader",
                div { class: "rd-center col gap-3",
                    crate::pages::account::Alert { text: e }
                    Button { label: "Geri", icon: IconName::Back, onclick: move |_| close(()) }
                }
            }
        };
    }

    rsx! {
        div { class: "reader", id: "reader", tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                ui.register_content(Some(el.clone()));
                spawn(async move { let _ = el.set_focus(true).await; });
            },
            onkeydown,
            onresize: move |e: ResizeEvent| if let Ok(s) = e.get_content_box_size() { view.set((s.width, s.height)) },
            div { class: "rd-scroll", id: "reader-scroll",
                onmounted: move |e: MountedEvent| container.set(Some(e.data())),
                onscroll: move |e: ScrollEvent| {
                    let y = e.scroll_top();
                    scroll_top.set(y);
                    if prefs.peek().reader.vertical && source.peek().is_some() && restore.peek().is_none() {
                        let p = page_at(&heights.peek(), y, view.peek().1);
                        if p != *page.peek() {
                            page.set(p);
                        }
                    }
                },
                div { class: "{column_class}", onclick: ontap,
                    if let Some(le) = lib_error() {
                        div { class: "rd-center col gap-3", id: "reader-lib-error", onclick: move |e: MouseEvent| e.stop_propagation(),
                            span { class: "rd-msg", "{le}" }
                            if let Some(c) = chapter.as_ref() { span { class: "rd-path", "{c.file_path}" } }
                            div { class: "row gap-2 wrap rd-actions",
                                Button { id: "reader-pick-folder", label: "Kütüphane klasörünü seç", icon: IconName::Folder, variant: ButtonVariant::Secondary, onclick: move |_| {
                                    if let Some(p) = rfd::FileDialog::new().set_title("Manga kütüphanesi klasörü").pick_folder() {
                                        let mut w = prefs.write();
                                        w.manga_library.kind = LibraryKind::Local;
                                        w.manga_library.local_path = p.display().to_string();
                                        drop(w);
                                        retry += 1;
                                    }
                                } }
                                Button { id: "reader-pick-file", label: "CBZ dosyasını seç", variant: ButtonVariant::Primary, onclick: move |_| {
                                    let Some(f) = rfd::FileDialog::new().set_title("CBZ dosyası seç").add_filter("CBZ", &["cbz", "zip"]).pick_file() else { return };
                                    match std::fs::read(&f).map_err(|_| "dosya okunamadı".to_string()).and_then(|b| open_cbz(&b).map_err(|e| e.to_string())) {
                                        Ok(c) if !c.pages.is_empty() => {
                                            let n = c.pages.len();
                                            lib_error.set(None);
                                            urls.set(HashMap::new());
                                            heights.set(vec![PLACEHOLDER_H; n]);
                                            page.set(0);
                                            finished.set(false);
                                            source.set(Some(Source::Cbz(Arc::new(c.pages))));
                                        }
                                        Ok(_) => error.set(Some("CBZ açılamadı: gösterilebilir sayfa yok".into())),
                                        Err(e) => error.set(Some(format!("CBZ açılamadı: {e}"))),
                                    }
                                } }
                                Button { label: "Kütüphane ayarları", variant: ButtonVariant::Ghost, onclick: move |_| close(()) }
                            }
                        }
                    } else if let Some(src) = src.as_ref() {
                        if settings.vertical {
                            for i in 0..src.count() {
                                div { key: "{i}", class: "rd-page",
                                    onresize: move |e: ResizeEvent| if let Ok(s) = e.get_border_box_size() {
                                        let mut h = heights.write();
                                        if i < h.len() && (h[i] - s.height).abs() > 0.5 { h[i] = s.height; }
                                    },
                                    if (i as isize - cur as isize).unsigned_abs() <= WINDOW || i < 2 {
                                        match map.get(&i) {
                                            Some(Ok(u)) => rsx! { img { class: "rd-img", src: "{u}", alt: "Sayfa {i + 1}", style: img_style(true), draggable: "false" } },
                                            Some(Err(())) => rsx! { div { class: "rd-failed", "Sayfa {i + 1} yüklenemedi" } },
                                            None => rsx! { div { class: "rd-loading", span { class: "spinner" } } },
                                        }
                                    } else {
                                        div { style: "height: {heights.peek().get(i).copied().unwrap_or(PLACEHOLDER_H)}px;" }
                                    }
                                }
                            }
                            div { class: "rd-end col gap-3", id: "reader-end", onclick: move |e: MouseEvent| e.stop_propagation(),
                                span { class: "rd-end-title", "Bölüm sonu" }
                                div { class: "row gap-2",
                                    if let Some(p) = prev_e.clone() {
                                        Button { label: format!("Önceki: {}", chapter_number_text(p.number)), variant: ButtonVariant::Secondary, onclick: move |_| go_chapter(Some(p.clone())) }
                                    }
                                    if let Some(n) = next_e.clone() {
                                        Button { id: "reader-next-end", label: format!("Sonraki: {}", chapter_number_text(n.number)), variant: ButtonVariant::Primary, onclick: move |_| go_chapter(Some(n.clone())) }
                                    } else {
                                        Button { label: "Mangaya dön", variant: ButtonVariant::Primary, onclick: move |_| close(()) }
                                    }
                                }
                            }
                        } else {
                            div { class: "rd-paged", style: "min-height: {vh}px;",
                                match map.get(&cur) {
                                    Some(Ok(u)) => rsx! { img { class: "rd-img", id: "reader-page-img", src: "{u}", alt: "Sayfa {cur + 1}", style: img_style(false), draggable: "false" } },
                                    Some(Err(())) => rsx! { div { class: "rd-failed", "Sayfa {cur + 1} yüklenemedi" } },
                                    None => rsx! { div { class: "rd-loading", span { class: "spinner" } } },
                                }
                            }
                        }
                    } else {
                        div { class: "rd-center", span { class: "spinner" } }
                    }
                }
            }
            div { class: if bars_on { "rd-bar rd-top" } else { "rd-bar rd-top hidden" }, id: "reader-top",
                Tooltip { text: "Kapat (Esc)", placement: TooltipPlacement::Bottom,
                    IconButton { id: "reader-close", icon: IconName::Close, label: "Kapat", onclick: move |_| close(()) }
                }
                div { class: "col pf-fill rd-titles",
                    span { class: "rd-name ellipsis", {m.as_ref().map(|m| m.name.clone()).unwrap_or_default()} }
                    if let Some(c) = chapter.as_ref() {
                        div { class: "rd-ch-select",
                            Dropdown { id: "reader-chapter", label: c.label(), value: c.id.to_string(), options: same_lang,
                                on_change: move |v: String| {
                                    let id: i64 = v.parse().unwrap_or(0);
                                    let c = chapters.peek().iter().find(|c| c.id == id).cloned();
                                    go_chapter(c);
                                } }
                        }
                    }
                }
                Segmented { id: "reader-mode", value: mode_value,
                    options: vec![SegmentOption::new("vertical", "Dikey", None), SegmentOption::new("paged", "Sayfa sayfa", None)],
                    on_change: move |v: String| {
                        let vertical = v == "vertical";
                        update(Box::new(move |s| s.vertical = vertical));
                        if vertical { restore.set(Some(*page.peek())); }
                    } }
                Tooltip { text: if settings.rtl { "Sağdan sola" } else { "Soldan sağa" }, placement: TooltipPlacement::Bottom,
                    div { class: if settings.rtl { "rd-toggle on" } else { "rd-toggle" }, id: "reader-rtl", role: "button",
                        onclick: move |_| update(Box::new(|s| s.rtl = !s.rtl)),
                        Icon { name: IconName::Shuffle, class: "icon-s".to_string() }
                        span { if settings.rtl { "Sağdan sola" } else { "Soldan sağa" } }
                    }
                }
                Tooltip { text: if settings.fit_width { "Genişliğe sığdır" } else { "Yüksekliğe sığdır" }, placement: TooltipPlacement::Bottom,
                    div { class: "rd-toggle", id: "reader-fit", role: "button",
                        onclick: move |_| update(Box::new(|s| s.fit_width = !s.fit_width)),
                        Icon { name: IconName::Columns, class: "icon-s".to_string() }
                        span { if settings.fit_width { "Genişlik" } else { "Yükseklik" } }
                    }
                }
            }
            if src.is_some() {
                div { class: if bars_on { "rd-bar rd-bottom" } else { "rd-bar rd-bottom hidden" }, id: "reader-bottom",
                    style: if settings.rtl { "flex-direction: row-reverse;" } else { "" },
                    Tooltip { text: "Önceki bölüm ([)", placement: TooltipPlacement::Top,
                        IconButton { id: "reader-prev", icon: if settings.rtl { IconName::ChevronRight } else { IconName::ChevronLeft }, label: "Önceki bölüm",
                            disabled: prev_b.is_none(), onclick: move |_| go_chapter(prev_b.clone()) }
                    }
                    div { class: "rd-slider", id: "reader-slider",
                        onmounted: move |e: MountedEvent| slider_el.set(Some(e.data())),
                        onmousedown: move |e: MouseEvent| set_from_slider(e.client_coordinates().x),
                        onmousemove: move |e: MouseEvent| if !e.held_buttons().is_empty() { set_from_slider(e.client_coordinates().x) },
                        div { class: "rd-track",
                            div { class: "rd-fill", style: if settings.rtl { format!("width: {slider_pct}%; margin-left: auto;") } else { format!("width: {slider_pct}%;") } }
                        }
                        div { class: "rd-thumb", style: if settings.rtl { format!("right: calc({slider_pct}% - 7px);") } else { format!("left: calc({slider_pct}% - 7px);") } }
                    }
                    span { class: "rd-count", id: "reader-count", "{cur + 1} / {count}" }
                    Tooltip { text: "Sonraki bölüm (])", placement: TooltipPlacement::Top,
                        IconButton { id: "reader-next", icon: if settings.rtl { IconName::ChevronLeft } else { IconName::ChevronRight }, label: "Sonraki bölüm",
                            disabled: next_b.is_none(), onclick: move |_| go_chapter(next_b.clone()) }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.reader { position: relative; flex-grow: 1; height: 100%; min-height: 0; background: #0a0a0c; color: #eee; overflow: hidden; display: flex; flex-direction: column; }
.rd-scroll { position: absolute; left: 0; right: 0; top: 0; bottom: 0; overflow-y: auto; }
.rd-column { min-height: 100%; margin: 0 auto; width: 100%; }
.rd-column.narrow { max-width: 900px; }
.rd-page { display: flex; justify-content: center; }
.rd-img { display: block; margin: 0 auto; height: auto; }
.rd-paged { display: flex; align-items: center; justify-content: center; }
.rd-loading { height: 600px; width: 100%; display: flex; align-items: center; justify-content: center; }
.rd-failed { height: 300px; width: 100%; display: flex; align-items: center; justify-content: center; color: #999; }
.rd-center { height: 100%; min-height: 600px; display: flex; align-items: center; justify-content: center; padding: 0 16px; text-align: center; }
.rd-msg { font-size: 15px; color: #ddd; }
.rd-path { font-size: 12px; color: #888; }
.rd-actions { justify-content: center; }
.rd-end { padding: 64px 0; align-items: center; color: #ddd; }
.rd-end-title { font-weight: 600; font-size: 15px; }
.rd-bar { position: absolute; left: 0; right: 0; z-index: 5; display: flex; align-items: center; gap: 8px; padding: 6px 16px; background: rgba(10, 10, 12, 0.92); color: #eee; }
.rd-top { top: 0; }
.rd-bottom { bottom: 0; }
.rd-bar.hidden { display: none; }
.rd-titles { min-width: 0; gap: 2px; }
.rd-name { font-size: 13.5px; font-weight: 600; }
.rd-ch-select .dropdown-trigger { max-width: 420px; height: 26px; font-size: 12px; }
.rd-toggle { height: 30px; padding: 0 10px; border-radius: 8px; display: flex; align-items: center; gap: 6px; font-size: 12px; color: #bbb; cursor: pointer; border: 1px solid rgba(255, 255, 255, 0.12); }
.rd-toggle:hover { color: #fff; }
.rd-toggle.on { color: var(--accent); border-color: var(--accent); }
.rd-slider { position: relative; flex: 1 1 0px; min-width: 0; height: 24px; margin: 0 8px; cursor: pointer; display: flex; align-items: center; }
.rd-track { width: 100%; height: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.18); display: flex; }
.rd-fill { height: 100%; border-radius: 2px; background: var(--accent); }
.rd-thumb { position: absolute; top: 5px; width: 14px; height: 14px; border-radius: 7px; background: var(--accent); }
.rd-count { font-size: 12px; min-width: 56px; text-align: center; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_tracking_uses_viewport_middle() {
        let h = [1000.0, 1000.0, 500.0];
        assert_eq!(page_at(&h, 0.0, 800.0), 0);
        assert_eq!(page_at(&h, 700.0, 800.0), 1);
        assert_eq!(page_at(&h, 1800.0, 800.0), 2);
        assert_eq!(page_at(&h, 9000.0, 800.0), 2);
        assert_eq!(offset_of(&h, 2), 2000.0);
    }
}
