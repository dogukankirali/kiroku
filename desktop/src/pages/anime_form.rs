//! Anime formu ve pencereleri: web `AnimeForm.tsx`, `AnimeEditorDialog.tsx`,
//! `AnimeCreateDialog.tsx` ve `WatchDates.tsx` ile aynı alanlar ve kurallar.
//!
//! - Solda kapak (yoksa "Kapak yok"); katalog alanları açıksa "Görsel yükle" ve görsel URL'si.
//! - İsim, yayın durumu, format (TV/Film), izlenen bölüm ("Tamamlandı olarak işaretle"),
//!   toplam bölüm, puan (0–100 kaydırıcı + sayı), türler (çoklu), seri, MAL puanı,
//!   Watchlist ve Waitlist, izleme tarihleri (yalnızca var olan kayıtta), linkler, notlar.
//! - Yönetici değilse katalog alanları kilitli (web #39); kullanıcı alanları herkese açık.
//! - "Yeni anime" penceresi AniList'te arar (en az 3 harf, 400 ms bekleme) ve seçilen sonucu
//!   forma yazar; kalan alanlar elle doldurulabilir.

use base64::Engine;
use dioxus::prelude::*;

use crate::anilist::{AniListHit, search_anime};
use crate::api::anime::Series;
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::models::Anime;
use crate::state::ui::use_ui;
use crate::utils::anime::is_web_link;
use crate::utils::genres::genre_label;
use crate::utils::time::sleep_ms;

/// Web `STATUS_OPTIONS`
pub const STATUS_OPTIONS: &[(&str, &str)] =
    &[("Finished", "Tamamlandı"), ("Currently Airing", "Yayında"), ("Not yet aired", "Henüz yayınlanmadı"), ("Unknown", "Bilinmiyor")];

/// Taşıma sırasında eski kayıtlara yazılan "tarih bilinmiyor" işareti (web `OLD_RECORD_DATE`)
pub const OLD_RECORD_DATE: &str = "2000-01-01";

/// Görsel dosyası en fazla bu kadar olabilir (base64 olarak kayda gömülür)
pub const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;

/// Yayın durumu seçenekleri; listede olmayan bir değer (ör. AniList'ten gelen) de gösterilir
pub fn status_options(current: &str) -> Vec<MenuOption> {
    let mut opts: Vec<MenuOption> = STATUS_OPTIONS.iter().map(|(v, l)| MenuOption::new(*v, *l)).collect();
    if !current.is_empty() && !STATUS_OPTIONS.iter().any(|(v, _)| *v == current) {
        opts.push(MenuOption::new(current, current));
    }
    opts
}

/// Tür seçenekleri: DB'deki türler + seçili olup listede olmayanlar (aramadan gelenler)
pub fn genre_options(all: &[String], selected: &[String]) -> Vec<MenuOption> {
    let mut opts: Vec<MenuOption> = all.iter().map(|g| MenuOption::new(g.clone(), genre_label(g))).collect();
    for g in selected {
        if !all.contains(g) {
            opts.push(MenuOption::new(g.clone(), genre_label(g)));
        }
    }
    opts
}

pub fn split_genres(genre: &str) -> Vec<String> {
    genre.split(',').map(str::trim).filter(|g| !g.is_empty()).map(String::from).collect()
}

/// Görsel dosyasını `data:` adresine çevirir (web `FileReader.readAsDataURL`)
pub fn image_data_url(name: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_COVER_BYTES {
        return Err("Görsel 5 MB'tan büyük olamaz".into());
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => return Err("Desteklenen biçimler: PNG, JPG, WEBP, GIF".into()),
    };
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn parse_i(v: &str) -> i64 {
    v.trim().parse::<i64>().unwrap_or(0).max(0)
}

fn parse_f(v: &str) -> f64 {
    v.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0)
}

#[component]
pub fn AnimeForm(
    draft: Signal<Anime>,
    genres: Vec<String>,
    series: Vec<Series>,
    cover_origin: String,
    #[props(default)] catalog_locked: bool,
    #[props(default)] read_only: bool,
) -> Element {
    let mut ui = use_ui();
    let mut draft = draft;
    let mut cover_url = use_signal(String::new);
    let d = draft();
    let lock = read_only || catalog_locked;
    let total = d.total_episodes.max(0);
    let watched = d.watch_status.max(0);
    let score = if d.score > 0.0 { d.score.round() as u32 } else { 0 };
    let cover = if d.cover.is_empty() { String::new() } else { d.cover_url(&cover_origin) };
    let selected_genres = split_genres(&d.genre);
    let g_opts = genre_options(&genres, &selected_genres);
    let s_opts: Vec<MenuOption> = series.iter().map(|s| MenuOption::new(s.id.to_string(), s.name.clone())).collect();
    let series_for_change = series.clone();
    let selected_series: Vec<String> = if d.series > 0 { vec![d.series.to_string()] } else { Vec::new() };

    let mut apply_url = move || {
        let u = cover_url.peek().trim().to_string();
        if !u.is_empty() {
            draft.write().cover = u;
            cover_url.set(String::new());
        }
    };
    let pick_file = move |_| {
        let file =
            rfd::FileDialog::new().set_title("Kapak görseli seç").add_filter("Görsel", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
        let Some(path) = file else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| image_data_url(&name, &b)) {
            Ok(url) => draft.write().cover = url,
            Err(msg) => ui.error(format!("Görsel yüklenemedi: {msg}")),
        }
    };

    let link_open = |url: String| -> Option<Element> {
        is_web_link(&url).then(|| {
            rsx! {
                div { class: "date-toggle", role: "button", title: "Tarayıcıda aç", aria_label: "Tarayıcıda aç",
                    onclick: move |e: MouseEvent| { e.stop_propagation(); open_external(&url) },
                    Icon { name: IconName::External, class: "icon-s".to_string() }
                }
            }
        })
    };

    rsx! {
        div { class: "aform",
            div { class: "aform-cover-col",
                div { class: "aform-cover",
                    if cover.is_empty() {
                        div { class: "aform-nocover",
                            Icon { name: IconName::Image, class: "icon".to_string() }
                            span { "Kapak yok" }
                        }
                    } else {
                        img { src: "{cover}", alt: "" }
                    }
                }
                if !lock {
                    Button { id: "af-upload", label: "Görsel yükle", icon: IconName::Upload, onclick: pick_file }
                    TextField {
                        id: "af-cover-url",
                        label: "Görsel URL'si",
                        placeholder: "ya da görsel URL'si",
                        value: cover_url(),
                        on_input: move |v| cover_url.set(v),
                        on_enter: move |_| apply_url(),
                        on_blur: move |_| apply_url(),
                    }
                }
            }
            div { class: "aform-fields",
                div { class: "wide",
                    TextField { id: "af-name", label: "İsim", placeholder: "Anime adı", value: d.name.clone(), disabled: lock, autofocus: !read_only && d.name.is_empty(),
                        on_input: move |v| draft.write().name = v }
                }
                div { class: "col gap-1",
                    span { class: "t-label faint", "YAYIN DURUMU" }
                    Dropdown { id: "af-status", label: "Yayın durumu", value: if d.anime_status.is_empty() { "Finished".to_string() } else { d.anime_status.clone() },
                        options: status_options(&d.anime_status), disabled: lock, on_change: move |v| draft.write().anime_status = v }
                }
                div { class: "col gap-1",
                    span { class: "t-label faint", "FORMAT" }
                    Segmented {
                        id: "af-format",
                        options: vec![SegmentOption::new("tv", "TV", Some(IconName::Tv)), SegmentOption::new("movie", "Film", Some(IconName::Movie))],
                        value: if d.is_movie { "movie" } else { "tv" },
                        disabled: lock,
                        on_change: move |v: String| draft.write().is_movie = v == "movie",
                    }
                }
                TextField {
                    id: "af-watched",
                    label: "İzlenen bölüm",
                    value: watched.to_string(),
                    hint: if total > 0 { format!("{} / {total}", watched.min(total)) } else { String::new() },
                    disabled: read_only,
                    on_input: move |v: String| draft.write().watch_status = parse_i(&v),
                    trailing: (!read_only && total > 0 && watched < total).then(|| rsx! {
                        Tooltip { text: "Tamamlandı olarak işaretle", placement: TooltipPlacement::Top,
                            div { class: "date-toggle done", role: "button", id: "af-complete", aria_label: "Tamamlandı olarak işaretle",
                                onclick: move |e: MouseEvent| { e.stop_propagation(); let t = draft.peek().total_episodes; draft.write().watch_status = t; },
                                Icon { name: IconName::DoneAll, class: "icon-s".to_string() }
                            }
                        }
                    }),
                }
                TextField { id: "af-total", label: "Toplam bölüm", value: total.to_string(), disabled: lock, on_input: move |v: String| draft.write().total_episodes = parse_i(&v) }
                div { class: "wide col gap-1",
                    div { class: "row",
                        span { class: "t-label faint grow", "PUANIN" }
                        span { class: "t-meta faint", if score > 0 { "{score} / 100" } else { "Puanlanmadı" } }
                    }
                    div { class: "row gap-4 aform-score",
                        div { class: "grow",
                            RatingControl { id: "af-score", value: score, disabled: read_only, show_value: false, on_change: move |v: u32| draft.write().score = v as f64, width: 500.0 }
                        }
                        div { class: "aform-score-num",
                            TextField { id: "af-score-num", label: "Puan", value: score.to_string(), disabled: read_only,
                                on_input: move |v: String| draft.write().score = (parse_i(&v).min(100)) as f64 }
                        }
                    }
                }
                div { class: "wide",
                    ComboBox {
                        id: "af-genres",
                        label: "Türler",
                        placeholder: "Tür seç…",
                        multiple: true,
                        genre_chips: true,
                        options: g_opts,
                        selected: selected_genres.clone(),
                        disabled: lock,
                        on_change: move |list: Vec<String>| draft.write().genre = list.join(", "),
                    }
                }
                ComboBox {
                    id: "af-series",
                    label: "Seri",
                    placeholder: "Seri yok",
                    options: s_opts,
                    selected: selected_series,
                    disabled: lock,
                    on_change: move |v: Vec<String>| {
                        let id = v.first().and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                        let name = series_for_change.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                        let mut w = draft.write();
                        w.series = id;
                        w.series_name = name;
                    },
                }
                TextField { id: "af-mal", label: "MAL puanı", value: if d.mal_score > 0.0 { format!("{}", d.mal_score) } else { "0".to_string() }, disabled: lock,
                    on_input: move |v: String| draft.write().mal_score = parse_f(&v) }
                div { class: "wide col gap-1",
                    span { class: "t-label faint", "WATCHLIST" }
                    Segmented {
                        id: "af-watchlist",
                        options: vec![
                            SegmentOption::new("no", "Listede değil", Some(IconName::Watchlist)),
                            SegmentOption::new("yes", "İzlenecekler listesinde", Some(IconName::Readlist)),
                        ],
                        value: if d.plan_to_watch { "yes" } else { "no" },
                        disabled: read_only,
                        on_change: move |v: String| draft.write().plan_to_watch = v == "yes",
                    }
                }
                div { class: "wide col gap-1",
                    div { class: "row",
                        span { class: "t-label faint grow", "WAITLIST" }
                        span { class: "t-meta faint", "Yayınlanmasını beklediklerin" }
                    }
                    Segmented {
                        id: "af-waitlist",
                        options: vec![SegmentOption::new("no", "Waitlist'te değil", None), SegmentOption::new("yes", "Waitlist'te", Some(IconName::Hourglass))],
                        value: if d.wait_list { "yes" } else { "no" },
                        disabled: read_only,
                        on_change: move |v: String| draft.write().wait_list = v == "yes",
                    }
                }
                // Tarihler kullanıcının kendi kaydına ait; yalnızca var olan animeyi düzenlerken
                if d.id > 0 {
                    DateField {
                        id: "af-started",
                        label: "Başladım",
                        value: if d.started_at == OLD_RECORD_DATE { String::new() } else { d.started_at.clone() },
                        hint: if d.started_at == OLD_RECORD_DATE { "Eski kayıt, tarih bilinmiyor" } else { "" },
                        disabled: read_only,
                        on_change: move |v: String| draft.write().started_at = v,
                    }
                    DateField {
                        id: "af-finished",
                        label: "Bitirdim",
                        value: if d.finished_at == OLD_RECORD_DATE { String::new() } else { d.finished_at.clone() },
                        hint: if d.finished_at == OLD_RECORD_DATE { "Eski kayıt, tarih bilinmiyor" } else { "" },
                        min: (!d.started_at.is_empty() && d.started_at != OLD_RECORD_DATE).then(|| d.started_at.clone()),
                        disabled: read_only,
                        on_change: move |v: String| draft.write().finished_at = v,
                    }
                }
                TextField { id: "af-link", label: "İzleme linki", placeholder: "https://…", value: d.anime_link.clone(), disabled: lock,
                    trailing: link_open(d.anime_link.clone()), on_input: move |v| draft.write().anime_link = v }
                TextField { id: "af-mal-link", label: "MAL sayfası", placeholder: "https://…", value: d.mal_anime_link.clone(), disabled: lock,
                    trailing: link_open(d.mal_anime_link.clone()), on_input: move |v| draft.write().mal_anime_link = v }
                div { class: "wide",
                    TextField { id: "af-notes", label: "Notlar", placeholder: "Kendine not…", multiline: true, value: d.notes.clone(), disabled: read_only,
                        on_input: move |v| draft.write().notes = v }
                }
            }
        }
    }
}

/// Web `AnimeEditorDialog` (düzenleme)
#[component]
pub fn AnimeEditorDialog(
    anime: Anime,
    admin: bool,
    busy: bool,
    genres: Vec<String>,
    series: Vec<Series>,
    cover_origin: String,
    on_close: EventHandler<()>,
    on_save: EventHandler<Anime>,
    /// Yönetici için "Sil" (silme onayı açar)
    #[props(default)]
    on_delete: Option<EventHandler<Anime>>,
) -> Element {
    let draft = use_signal(|| anime.clone());
    let name = draft.read().name.clone();
    rsx! {
        Modal { title: if name.is_empty() { "Anime düzenle".to_string() } else { name.clone() }, id: "anime-editor", size: ModalSize::Large, on_close: move |_| on_close.call(()),
            footer: rsx! {
                if let Some(del) = on_delete {
                    Button { id: "editor-delete", label: "Sil", icon: IconName::Trash, variant: ButtonVariant::Ghost, onclick: move |_| del.call(draft()) }
                }
                div { class: "grow" }
                Button { label: "İptal", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "editor-save", label: "Kaydet", variant: ButtonVariant::Primary, loading: busy, disabled: name.trim().is_empty(), onclick: move |_| on_save.call(draft()) }
            },
            div { class: "editor-sub muted", "Bilgileri güncelle" }
            AnimeForm { draft, genres, series, cover_origin, catalog_locked: !admin }
        }
    }
}

/// Web `AnimeCreateDialog`: AniList'te arayıp otomatik doldur ya da elle gir
#[component]
pub fn AnimeCreateDialog(
    busy: bool,
    genres: Vec<String>,
    series: Vec<Series>,
    cover_origin: String,
    on_close: EventHandler<()>,
    on_create: EventHandler<Anime>,
) -> Element {
    let ui = use_ui();
    let draft = use_signal(|| Anime { anime_status: "Finished".into(), ..Default::default() });
    let mut query = use_signal(String::new);
    let mut results = use_signal(Vec::<AniListHit>::new);
    let mut searching = use_signal(|| false);
    let mut focused = use_signal(|| false);
    let mut active = use_signal(|| None::<usize>);
    let mut seq = use_signal(|| 0u64);
    let mut search_error = use_signal(|| None::<String>);

    let q = query();
    use_effect(use_reactive!(|q| {
        let text = q.trim().to_string();
        let id = *seq.peek() + 1;
        seq.set(id);
        search_error.set(None);
        if text.chars().count() < 3 {
            results.set(Vec::new());
            searching.set(false);
            return;
        }
        searching.set(true);
        spawn(async move {
            sleep_ms(400).await;
            if *seq.peek() != id {
                return;
            }
            let res = search_anime(&text, 1).await;
            if *seq.peek() != id {
                return;
            }
            match res {
                Ok(list) => results.set(list),
                Err(e) => {
                    tracing::warn!(error = %e, "AniList araması başarısız");
                    results.set(Vec::new());
                    search_error.set(Some(e.to_string()));
                }
            }
            searching.set(false);
        });
    }));

    let mut draft_w = draft;
    let mut choose = move |hit: AniListHit| {
        hit.apply_to(&mut draft_w.write());
        query.set(hit.title.clone());
        focused.set(false);
        active.set(None);
        ui.focus_shell();
    };

    let list = results();
    let text = query();
    let open =
        focused() && (text.trim().chars().count() < 3 || searching() || !list.is_empty() || search_error().is_some() || !text.is_empty());
    let note = if text.trim().chars().count() < 3 {
        Some("En az 3 harf yaz".to_string())
    } else if searching() && list.is_empty() {
        Some("Aranıyor…".to_string())
    } else if let Some(err) = search_error() {
        Some(err)
    } else if list.is_empty() {
        Some("Sonuç yok".to_string())
    } else {
        None
    };
    let key_list = list.clone();
    let name_empty = draft.read().name.trim().is_empty();

    rsx! {
        Modal { title: "Yeni anime", id: "anime-create", size: ModalSize::Large, on_close: move |_| on_close.call(()),
            footer: rsx! {
                div { class: "grow" }
                Button { label: "İptal", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "create-save", label: "Ekle", icon: IconName::Plus, variant: ButtonVariant::Primary, loading: busy, disabled: name_empty, onclick: move |_| on_create.call(draft()) }
            },
            div { class: "editor-sub muted", "AniList'te arayıp otomatik doldur ya da elle gir" }
            div { class: "anilist-search",
                SearchInput {
                    id: "anilist-search",
                    value: text.clone(),
                    placeholder: "AniList'te ara… (örn. Frieren)",
                    on_input: move |v: String| { query.set(v); active.set(None); focused.set(true); },
                    on_focus_change: move |f: bool| {
                        if f {
                            focused.set(true);
                        } else {
                            spawn(async move {
                                sleep_ms(150).await;
                                if !*ui.text_input_focused.peek() {
                                    focused.set(false);
                                }
                            });
                        }
                    },
                    on_key: move |e: KeyboardEvent| {
                        let n = key_list.len();
                        match e.key() {
                            Key::Named(NamedKey::ArrowDown) if n > 0 => { e.prevent_default(); e.stop_propagation(); active.set(Some(active().map_or(0, |i| (i + 1) % n))); }
                            Key::Named(NamedKey::ArrowUp) if n > 0 => { e.prevent_default(); e.stop_propagation(); active.set(Some(match active() { None | Some(0) => n - 1, Some(i) => i - 1 })); }
                            Key::Named(NamedKey::Enter) => {
                                e.prevent_default();
                                e.stop_propagation();
                                if let Some(h) = active().and_then(|i| key_list.get(i)).cloned() { choose(h) }
                            }
                            Key::Named(NamedKey::Escape) if focused() => { e.stop_propagation(); focused.set(false); }
                            _ => {}
                        }
                    },
                }
                if searching() {
                    div { class: "anilist-spin", Icon { name: IconName::Sync, class: "icon-s spin".to_string() } }
                }
                if open {
                    div { class: "search-pop anilist-pop", id: "anilist-results", role: "listbox",
                        for (i, h) in list.iter().enumerate() {
                            div {
                                key: "{h.id}",
                                id: "anilist-hit-{i}",
                                role: "option",
                                class: if active() == Some(i) { "search-hit selected" } else { "search-hit" },
                                onmouseenter: move |_| active.set(Some(i)),
                                onclick: { let h = h.clone(); move |e: MouseEvent| { e.stop_propagation(); choose(h.clone()) } },
                                div { class: "anilist-cover",
                                    if !h.cover.is_empty() { img { src: "{h.cover}", alt: "" } }
                                }
                                div { class: "search-hit-text",
                                    span { class: "search-hit-name", "{h.title}" }
                                    span { class: "search-hit-meta", "{h.meta()}" }
                                }
                            }
                        }
                        if let Some(n) = note {
                            div { class: "search-wait t-meta faint", "{n}" }
                        }
                    }
                }
            }
            AnimeForm { draft, genres, series, cover_origin }
        }
    }
}

pub const CSS: &str = r#"
.aform { display: flex; gap: var(--space-5); align-items: flex-start; }
.aform-cover-col { width: 180px; flex-shrink: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.aform-cover { width: 180px; height: 270px; border-radius: 12px; overflow: hidden; border: 1px solid var(--hairline); background: var(--surface-2); display: flex; align-items: center; justify-content: center; }
.aform-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.aform-nocover { display: flex; flex-direction: column; align-items: center; gap: 6px; color: var(--text-faint); font-size: 12px; }
.aform-fields { flex: 1 1 0px; min-width: 0; display: flex; flex-wrap: wrap; gap: var(--space-4); align-content: flex-start; }
.aform-fields > * { width: calc(50% - 8px); }
.aform-fields > .wide { width: 100%; }
.aform-score { align-items: center; }
.aform-score-num { width: 84px; flex-shrink: 0; }
.aform-score-num .textfield-label { display: none; }
.date-toggle.done { color: var(--success); }
.anilist-search { position: relative; z-index: 35; margin-bottom: var(--space-4); }
.anilist-search .search { width: 100%; height: 42px; }
.anilist-spin { position: absolute; right: 12px; top: 12px; color: var(--text-muted); }
.anilist-pop { top: 48px; }
.anilist-cover { width: 34px; height: 48px; border-radius: 6px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); }
.anilist-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_options_keep_unknown_values() {
        assert_eq!(status_options("Finished").len(), 4);
        let extra = status_options("Hiatus");
        assert_eq!(extra.len(), 5);
        assert_eq!(extra[4].value, "Hiatus");
    }

    #[test]
    fn genre_options_include_selected_from_search() {
        let all = vec!["Action".to_string(), "Drama".to_string()];
        let opts = genre_options(&all, &["Macera".to_string(), "Action".to_string()]);
        assert_eq!(opts.len(), 3);
        assert_eq!(opts[0].label, "Aksiyon");
        assert_eq!(split_genres("Action, Drama,  ,Comedy"), vec!["Action", "Drama", "Comedy"]);
    }

    #[test]
    fn cover_file_becomes_data_url() {
        let url = image_data_url("kapak.PNG", &[1, 2, 3]).unwrap();
        assert_eq!(url, "data:image/png;base64,AQID");
        assert!(image_data_url("x.bmp", &[1]).is_err());
        assert!(image_data_url("x.png", &vec![0u8; MAX_COVER_BYTES + 1]).is_err());
    }
}
