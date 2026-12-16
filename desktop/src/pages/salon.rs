//! Salon (web `app/salon/page.tsx`): animenin kendi video kütüphanendeki klasöründen bölümleri
//! oynatır. Klasör adı animenin adıyla eşleşirse kendiliğinden bulunur, eşleşmezse bir kez seçilir
//! (bu bilgisayarda hatırlanır). Bölümün %90'ı izlenince Kiroku'daki ilerleme (izlenen bölüm)
//! güncellenir; kalınan saniye bölüm başına saklanır.

use dioxus::prelude::*;

use crate::components::button::{Button, ButtonVariant};
use crate::components::form::{SegmentOption, Segmented};
use crate::components::icon::{Icon, IconName};
use crate::components::input::TextField;
use crate::components::menu::{Dropdown, MenuOption};
use crate::components::overlay::Modal;
use crate::components::salon_player::SalonPlayer;
use crate::models::Anime;
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::salon_positions;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::video_library::{
    Episode, KEY_SECRET, SubtitleHit, SubtitleInfo, SubtitleQuery, VideoLibrary, VideoLibraryConfig, VideoLibraryError, VideoLibraryKind,
    current_episode, episode_key, fmt_number, match_folder, norm, position_key,
};

/// Bölümün bu oranı izlenince izlendi sayılır (web `WATCHED_AT`)
pub const WATCHED_AT: f64 = 0.9;
/// Kalınan saniye en sık bu aralıkla yazılır (web: 4 sn)
const SAVE_EVERY_MS: u128 = 4000;

/// İzlenen bölüm sayısının yeni değeri: bölüm numarası (toplamla sınırlı); ilerleme geri gitmez
pub fn watched_after(current: i64, total: i64, episode: f64) -> Option<i64> {
    let n = episode.floor() as i64;
    if episode <= 0.0 || n <= current {
        return None;
    }
    Some(if total > 0 { n.min(total) } else { n })
}

fn use_library(prefs: Signal<LocalPrefs>) -> Memo<VideoLibrary> {
    let auth = use_auth();
    let store = auth.store.clone();
    use_memo(move || {
        let config = prefs.read().video_library.clone();
        let key = if config.kind == VideoLibraryKind::Http { store.load_secret(KEY_SECRET).unwrap_or_default() } else { String::new() };
        VideoLibrary { config, key }
    })
}

#[component]
pub fn SalonPage(id: i64) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut nav = use_nav();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mut key_gen = use_signal(|| 0u64);
    let library_memo = use_library(prefs);
    let library = use_memo(move || {
        let _ = key_gen();
        library_memo()
    });

    let mut anime = use_signal(|| None::<Anime>);
    let mut error = use_signal(String::new);
    let mut folders = use_signal(|| None::<Vec<String>>);
    let mut folder = use_signal(|| None::<String>);
    let mut episodes = use_signal(|| None::<Vec<Episode>>);
    let mut lib_error = use_signal(|| None::<VideoLibraryError>);
    let mut reload = use_signal(|| 0u64);
    let mut ep_reload = use_signal(|| 0u64);
    let mut ep_key = use_signal(|| None::<String>);
    let mut theater = use_signal(|| false);
    let mut folder_query = use_signal(String::new);
    let mut sub_dirs = use_signal(Vec::<String>::new);
    let mut sub_info = use_signal(|| None::<SubtitleInfo>);
    let mut finder_open = use_signal(|| false);
    let mut browse_path = use_signal(String::new);
    let mut browse_dirs = use_signal(|| None::<Vec<String>>);
    let mut marked = use_signal(String::new);
    let mut last_save = use_signal(|| std::time::Instant::now() - std::time::Duration::from_secs(10));

    // Anime
    let load_auth = auth.clone();
    use_effect(use_reactive!(|id| {
        let auth = load_auth.clone();
        if id <= 0 {
            error.set("Geçersiz anime".into());
            return;
        }
        spawn(async move {
            match auth.api.anime_by_id(id).await {
                Ok(a) => anime.set(Some(a)),
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(match &e {
                        crate::error::AppError::Api(m) if m.to_lowercase().contains("bulunamad") => "Anime bulunamadı".into(),
                        _ => "Anime yüklenemedi".into(),
                    });
                }
            }
        });
    }));

    // Kütüphanedeki klasörler ve bu animenin klasörü. Yalnızca kimlik ve adlara bağlı: izlenen bölüm
    // güncellenince klasörler yeniden okunup oynatıcı baştan kurulmasın.
    let anime_names = use_memo(move || anime.read().as_ref().map(|a| (a.id, a.name.clone(), a.english_name.clone())));
    use_effect(move || {
        let _ = reload();
        let Some((aid, name, english)) = anime_names() else { return };
        let lib = library();
        lib_error.set(None);
        if !lib.is_configured() {
            lib_error.set(Some(match lib.config.kind {
                VideoLibraryKind::Http => VideoLibraryError::Config(String::new()),
                VideoLibraryKind::Local => VideoLibraryError::Pick("Video klasörü henüz seçilmedi".into()),
            }));
            return;
        }
        spawn(async move {
            match lib.list_dirs("").await {
                Ok(dirs) => {
                    let saved = prefs.peek().salon_folders.clone();
                    let found = match_folder(aid, &[&name, &english], &dirs, &saved);
                    if *folder.peek() != found {
                        folder.set(found);
                    }
                    folders.set(Some(dirs));
                }
                Err(e) => lib_error.set(Some(e)),
            }
        });
    });

    let mut save_folder = move |anime_id: i64, path: Option<String>| {
        let mut p = prefs.write();
        match path {
            Some(f) => p.salon_folders.insert(anime_id, f),
            None => p.salon_folders.remove(&anime_id),
        };
    };

    // Klasördeki bölümler. Videolar alt klasördeyse adı animeye uyan ya da tek olan alt klasöre inilir,
    // olmazsa alt klasörler listelenip seçtirilir; seçilen yol hatırlanır.
    use_effect(move || {
        let _ = ep_reload();
        let f = folder();
        let lib = library.peek().clone();
        sub_dirs.set(Vec::new());
        let Some(f) = f else {
            episodes.set(None);
            return;
        };
        episodes.set(None);
        spawn(async move {
            let eps = match lib.episodes(&f).await {
                Ok(e) => e,
                Err(e) => {
                    lib_error.set(Some(e));
                    return;
                }
            };
            if !eps.is_empty() {
                episodes.set(Some(eps));
                return;
            }
            let dirs = lib.list_dirs(&f).await.unwrap_or_default();
            let a = anime.peek().clone();
            let names: Vec<String> = a
                .as_ref()
                .map(|a| [a.name.as_str(), a.english_name.as_str()].iter().filter(|n| !n.is_empty()).map(|n| norm(n)).collect())
                .unwrap_or_default();
            let pick = dirs.iter().find(|d| names.contains(&norm(d))).cloned().or_else(|| (dirs.len() == 1).then(|| dirs[0].clone()));
            if let (Some(pick), Some(a)) = (pick, a) {
                let path = format!("{f}/{pick}");
                save_folder(a.id, Some(path.clone()));
                folder.set(Some(path));
                return;
            }
            sub_dirs.set(dirs);
            episodes.set(Some(Vec::new()));
        });
    });

    // Kütüphane sunucusu altyazı arayıp kaydedebiliyor mu
    use_effect(move || {
        let _ = reload();
        let lib = library();
        spawn(async move { sub_info.set(lib.subtitle_info().await) });
    });

    // Klasör seçici: kütüphanede iç içe klasörlere inilebilir
    let choosing = anime().is_some() && lib_error().is_none() && folders().is_some() && folder().is_none();
    use_effect(use_reactive!(|choosing| {
        if !choosing {
            return;
        }
        let path = browse_path();
        let lib = library.peek().clone();
        browse_dirs.set(None);
        spawn(async move { browse_dirs.set(Some(lib.list_dirs(&path).await.unwrap_or_default())) });
    }));

    let a = anime();
    let watched = a.as_ref().map(|a| a.watch_status).unwrap_or(0);
    let eps = episodes().unwrap_or_default();
    let current = current_episode(&eps, ep_key().as_deref(), watched as f64).cloned();
    let idx = current.as_ref().and_then(|c| eps.iter().position(|e| e == c));
    let prev = idx.filter(|i| *i > 0).map(|i| eps[i - 1].clone());
    let next = idx.filter(|i| i + 1 < eps.len()).map(|i| eps[i + 1].clone());

    let mark_auth = auth.clone();
    let mark_watched = use_callback(move |ep: Episode| {
        let Some(a) = anime.peek().clone() else { return };
        if ep.number <= 0.0 || *marked.peek() == ep.file {
            return;
        }
        marked.set(ep.file.clone());
        let Some(value) = watched_after(a.watch_status, a.total_episodes, ep.number) else { return };
        let mut updated = a.clone();
        updated.watch_status = value;
        let auth = mark_auth.clone();
        spawn(async move {
            match auth.api.update_anime(&updated).await {
                Ok(()) => {
                    anime.set(Some(updated));
                    ui.success(format!("{}. bölüm izlendi olarak kaydedildi", fmt_number(ep.number)));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    marked.set(String::new());
                    ui.error("İlerleme kaydedilemedi");
                }
            }
        });
    });

    let progress_ep = current.clone();
    let on_progress = use_callback(move |(t, d): (f64, f64)| {
        let Some(ep) = progress_ep.clone() else { return };
        if d <= 0.0 {
            return;
        }
        let key = position_key(id, &ep.file);
        if t / d >= WATCHED_AT {
            salon_positions::set(&key, None);
            mark_watched.call(ep);
        } else if last_save.peek().elapsed().as_millis() > SAVE_EVERY_MS {
            last_save.set(std::time::Instant::now());
            salon_positions::set(&key, Some(t.floor() as u32));
        }
    });

    if !error().is_empty() {
        return rsx! {
            div { class: "salon-page", id: "salon-page",
                div { class: "anime-error", role: "alert", id: "salon-error",
                    Icon { name: IconName::Warning, class: "icon-s".to_string() }
                    span { class: "grow", "{error}" }
                }
            }
        };
    }

    let back_label = a.as_ref().map(|a| a.name.clone()).unwrap_or_else(|| "Anime".into());
    let lib = library();
    let media = current.as_ref().map(|c| (lib.media_url(&c.file), c.subtitle.as_ref().and_then(|s| lib.media_url(s).ok())));
    let query = crate::utils::text::fold(&folder_query());
    let shown_dirs: Vec<String> =
        browse_dirs().unwrap_or_default().into_iter().filter(|f| crate::utils::text::fold(f).contains(&query)).take(80).collect();
    let is_theater = theater();
    let total = a.as_ref().map(|a| a.total_episodes).unwrap_or(0);

    rsx! {
        div { class: if is_theater { "salon-page theater" } else { "salon-page" }, id: "salon-page",
            div { class: "row gap-2 sl-head",
                Button { id: "salon-back", label: back_label, icon: IconName::Back, variant: ButtonVariant::Ghost, onclick: move |_| nav.go(Route::AnimeDetail(id)) }
            }
            if a.is_none() {
                div { class: "sl-loading", span { class: "spinner" } }
            }
            if let (Some(_), Some(err)) = (a.clone(), lib_error()) {
                VideoLibrarySettings {
                    error: err.to_string(),
                    on_saved: move |_| {
                        key_gen += 1;
                        lib_error.set(None);
                        reload += 1;
                    },
                }
            }
            if choosing {
                div { class: "sl-card col gap-3", id: "salon-folder-picker",
                    span { class: "sl-card-title", "Bu animenin klasörünü seç" }
                    span { class: "t-meta muted",
                        "Kütüphanende \"{back_label_text(&a)}\" adlı bir klasör bulunamadı. Seri başka bir klasörün içindeyse \"Aç\" ile içine gir, doğru klasörde \"Seç\"e bas. Seçimin bu bilgisayarda hatırlanır."
                    }
                    if !browse_path().is_empty() {
                        div { class: "row gap-2 sl-browse-bar",
                            Button { id: "salon-up", label: "Üst klasör", icon: IconName::ArrowUp, variant: ButtonVariant::Ghost, onclick: move |_| {
                                let p = browse_path.peek().clone();
                                let up = p.rsplit_once('/').map(|(a, _)| a.to_string()).unwrap_or_default();
                                browse_path.set(up);
                            } }
                            span { class: "t-meta muted ellipsis pf-fill", "{browse_path}" }
                            Button { id: "salon-pick-here", label: "Bu klasörü seç", variant: ButtonVariant::Primary, onclick: move |_| {
                                let p = browse_path.peek().clone();
                                save_folder(id, Some(p.clone()));
                                folder.set(Some(p));
                            } }
                        }
                    }
                    TextField { id: "salon-folder-search", label: "Klasör ara", placeholder: "Klasör ara…", value: folder_query(), on_input: move |v: String| folder_query.set(v) }
                    div { class: "sl-folder-list", id: "salon-folders",
                        for f in shown_dirs {
                            div { key: "{f}", class: "sl-folder-row",
                                onclick: {
                                    let f = f.clone();
                                    move |_| {
                                        let bp = browse_path.peek().clone();
                                        let path = if bp.is_empty() { f.clone() } else { format!("{bp}/{f}") };
                                        save_folder(id, Some(path.clone()));
                                        folder.set(Some(path));
                                    }
                                },
                                Icon { name: IconName::Folder, class: "icon-s".to_string() }
                                span { class: "pf-fill ellipsis", "{f}" }
                                button { class: "sl-open", onclick: {
                                    let f = f.clone();
                                    move |e: MouseEvent| {
                                        e.stop_propagation();
                                        let bp = browse_path.peek().clone();
                                        browse_path.set(if bp.is_empty() { f.clone() } else { format!("{bp}/{f}") });
                                        folder_query.set(String::new());
                                    }
                                }, "Aç" }
                            }
                        }
                        if browse_dirs().is_none() {
                            span { class: "spinner" }
                        } else if browse_dirs().is_some_and(|d| d.is_empty()) {
                            span { class: "t-meta muted", "Klasör yok" }
                        }
                    }
                    div { class: "row",
                        Button { id: "salon-lib-settings", label: "Kütüphane ayarı", variant: ButtonVariant::Ghost, onclick: move |_| lib_error.set(Some(VideoLibraryError::Config(String::new()))) }
                    }
                }
            }
            if let (Some(_), Some(f), Some(list)) = (a.clone(), folder(), episodes()) {
                if list.is_empty() {
                    div { class: "sl-info col gap-2", id: "salon-empty",
                        div { class: "row gap-2",
                            Icon { name: IconName::Info, class: "icon-s".to_string() }
                            span { class: "pf-fill",
                                "\"{f}\" klasöründe video dosyası yok."
                                if !sub_dirs().is_empty() { " Videolar alt klasörlerden birinde olabilir:" }
                            }
                            Button { id: "salon-other-folder", label: "Başka klasör", variant: ButtonVariant::Ghost, onclick: move |_| {
                                save_folder(id, None);
                                folder.set(None);
                                browse_path.set(String::new());
                            } }
                        }
                        if !sub_dirs().is_empty() {
                            div { class: "row gap-2 wrap",
                                for d in sub_dirs().into_iter().take(30) {
                                    Button { key: "{d}", label: d.clone(), variant: ButtonVariant::Secondary, onclick: {
                                        let path = format!("{f}/{d}");
                                        move |_| {
                                            save_folder(id, Some(path.clone()));
                                            folder.set(Some(path.clone()));
                                        }
                                    } }
                                }
                            }
                        }
                    }
                }
            }
            if let (Some(a), Some(cur)) = (a.clone(), current.clone()) {
                div { class: "sl-layout",
                    div { class: "sl-main",
                        match media.clone() {
                            Some((Ok(src), sub)) => {
                                let title = format!("{} · {}", a.name, cur.label);
                                let start_at = salon_positions::get(&position_key(id, &cur.file)) as f64;
                                let on_prev = Some(prev.clone().map(|p| EventHandler::new(move |_: ()| ep_key.set(Some(episode_key(&p))))));
                                let on_next = Some(next.clone().map(|n| EventHandler::new(move |_: ()| ep_key.set(Some(episode_key(&n))))));
                                let ended_ep = cur.clone();
                                let ended_next = next.clone();
                                let find = sub_info().map(|_| EventHandler::new(move |_: ()| finder_open.set(true)));
                                let player = rsx! {
                                    SalonPlayer {
                                        src,
                                        subtitle: sub,
                                        title,
                                        start_at,
                                        theater: is_theater,
                                        on_theater: move |v| theater.set(v),
                                        on_progress: move |v| on_progress.call(v),
                                        on_ended: move |_| {
                                            mark_watched.call(ended_ep.clone());
                                            if let Some(n) = &ended_next {
                                                ep_key.set(Some(episode_key(n)));
                                            }
                                        },
                                        on_prev,
                                        on_next,
                                        on_find_subtitles: find,
                                    }
                                };
                                // Bölüm değişince oynatıcı baştan kurulur (web `key={current.file}`)
                                rsx! {
                                    for k in [cur.file.clone()] {
                                        div { key: "{k}", class: "sl-player-host", {player.clone()} }
                                    }
                                }
                            }
                            Some((Err(e), _)) => rsx! {
                                div { class: "anime-error", role: "alert", id: "salon-media-error",
                                    Icon { name: IconName::Warning, class: "icon-s".to_string() }
                                    span { class: "grow", "{e}" }
                                }
                            },
                            None => rsx! {},
                        }
                        div { class: "sl-now",
                            span { class: "sl-now-title", "{cur.label}" }
                            span { class: "t-meta muted ellipsis", "{cur.file_name()}" }
                            div { class: "pf-fill" }
                            if sub_info().is_some() {
                                Button { id: "salon-find-subs-button", label: "Altyazı bul", icon: IconName::Captions, variant: ButtonVariant::Ghost,
                                    onclick: move |_| finder_open.set(true) }
                            }
                        }
                    }
                    if !is_theater {
                        div { class: "sl-card sl-episodes", id: "salon-episodes",
                            div { class: "row sl-ep-head",
                                span { class: "sl-card-title pf-fill", "Bölümler" }
                                span { class: "t-meta muted", id: "salon-watched", if total > 0 { "{watched}/{total} izlendi" } else { "{watched}/? izlendi" } }
                            }
                            for ep in eps.clone() {
                                {
                                    let active = ep == cur;
                                    let seen = ep.number > 0.0 && ep.number <= watched as f64;
                                    let class = match (active, seen) {
                                        (true, _) => "sl-ep active",
                                        (false, true) => "sl-ep seen",
                                        _ => "sl-ep",
                                    };
                                    let key = episode_key(&ep);
                                    rsx! {
                                        div { key: "{ep.file}", class, id: "salon-ep-{key}",
                                            onclick: {
                                                let key = key.clone();
                                                move |_| ep_key.set(Some(key.clone()))
                                            },
                                            if active {
                                                Icon { name: IconName::Play, class: "icon-s sl-ep-icon accent".to_string() }
                                            } else if seen {
                                                Icon { name: IconName::CheckCircle, class: "icon-s sl-ep-icon success".to_string() }
                                            } else {
                                                span { class: "sl-ep-icon" }
                                            }
                                            div { class: "col sl-ep-text",
                                                span { class: "sl-ep-label", "{ep.label}" }
                                                span { class: "t-meta muted ellipsis", "{ep.file_name()}" }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "row",
                                Button { id: "salon-change-folder", label: "Klasörü değiştir", variant: ButtonVariant::Ghost, onclick: move |_| {
                                    save_folder(id, None);
                                    folder.set(None);
                                    browse_path.set(String::new());
                                } }
                            }
                        }
                    }
                }
                if finder_open() {
                    if let Some(info) = sub_info() {
                        SubtitleFinder {
                            info,
                            library: lib.clone(),
                            file: cur.file.clone(),
                            names: [a.english_name.clone(), a.name.clone()].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>(),
                            episode: cur.number,
                            on_close: move |_| finder_open.set(false),
                            on_saved: move |name: String| {
                                finder_open.set(false);
                                ui.success(format!("Altyazı kaydedildi: {name}"));
                                ep_reload += 1;
                            },
                        }
                    }
                }
            }
        }
    }
}

/// Anime ayrıntı sayfasındaki Salon düğmesi (web `salon` durumu): kütüphanede klasörü varsa
/// "Salon'da izle", kütüphane var ama klasör eşleşmediyse "Salon'da klasör seç", ayar yoksa
/// "Salon'u ayarla". Kütüphaneye ulaşılamazsa düğme gösterilmez.
#[component]
pub fn SalonButton(anime: Anime) -> Element {
    let mut nav = use_nav();
    let prefs: Signal<LocalPrefs> = use_context();
    let library = use_library(prefs);
    let mut state = use_signal(|| None::<&'static str>);
    let (id, name, english) = (anime.id, anime.name.clone(), anime.english_name.clone());
    use_effect(use_reactive!(|id, name, english| {
        let lib = library();
        state.set(None);
        if !lib.is_configured() {
            state.set(Some("setup"));
            return;
        }
        let (name, english) = (name.clone(), english.clone());
        spawn(async move {
            match lib.list_dirs("").await {
                Ok(dirs) => {
                    let saved = prefs.peek().salon_folders.clone();
                    state.set(Some(if match_folder(id, &[&name, &english], &dirs, &saved).is_some() { "match" } else { "pick" }));
                }
                Err(_) => state.set(None),
            }
        });
    }));
    let Some(s) = state() else { return rsx! {} };
    rsx! {
        div { class: "sl-detail-btn",
            if s == "match" {
                Button { id: "salon-open", label: "Salon'da izle", icon: IconName::Tv, variant: ButtonVariant::Primary, onclick: move |_| nav.go(Route::Salon(id)) }
            } else {
                Button { id: "salon-open", label: if s == "setup" { "Salon'u ayarla" } else { "Salon'da klasör seç" }, icon: IconName::Tv, variant: ButtonVariant::Ghost,
                    onclick: move |_| nav.go(Route::Salon(id)) }
            }
        }
    }
}

fn back_label_text(a: &Option<Anime>) -> String {
    a.as_ref().map(|a| a.name.clone()).unwrap_or_default()
}

/// Web `LibrarySettings`: HTTP sunucu (adres + isteğe bağlı erişim anahtarı) ya da bu bilgisayardaki
/// bir klasör. Anahtar kimlik deposunda tutulur.
#[component]
pub fn VideoLibrarySettings(#[props(default, into)] error: String, on_saved: EventHandler<()>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let store = auth.store.clone();
    let mut cfg = use_signal(|| prefs.peek().video_library.clone());
    let load_store = store.clone();
    let mut key = use_signal(move || load_store.load_secret(KEY_SECRET).unwrap_or_default());
    let c = cfg();
    let save_store = store.clone();
    let mut save = move |next: VideoLibraryConfig| {
        let k = if next.kind == VideoLibraryKind::Http { key.peek().clone() } else { String::new() };
        match save_store.save_secret(KEY_SECRET, &k) {
            Ok(()) => {
                prefs.write().video_library = next;
                on_saved.call(());
            }
            Err(e) => ui.error(e.user_message()),
        }
    };
    let mut save_http = save.clone();
    let mut save_local = save.clone();
    rsx! {
        div { class: "sl-card col gap-3", id: "salon-library-settings",
            span { class: "sl-card-title", "Video kütüphanesi" }
            span { class: "t-meta muted",
                "Salon bölümleri kendi kütüphanenden açar; Kiroku yalnızca ilerlemeyi tutar. Her anime için bir klasör, içinde bölüm dosyaları (MKV, MP4, WebM; isteğe bağlı aynı adlı .srt, .vtt ya da .ass altyazı) olmalı. Dosyanın içindeki ses ve altyazı dilleri oynatıcıdaki ayar menüsünden seçilir. Bu ayar yalnızca bu bilgisayarda saklanır (erişim anahtarı Windows Kimlik Bilgileri Yöneticisi'nde)."
            }
            if !error.is_empty() {
                div { class: "sl-warning", role: "alert", id: "salon-library-error",
                    Icon { name: IconName::Warning, class: "icon-s".to_string() }
                    span { "{error}" }
                }
            }
            Segmented {
                id: "salon-kind",
                options: vec![SegmentOption::new("http", "Sunucu (HTTP)", None), SegmentOption::new("local", "Bilgisayardaki klasör", None)],
                value: (if c.kind == VideoLibraryKind::Http { "http" } else { "local" }).to_string(),
                on_change: move |v: String| cfg.write().kind = if v == "local" { VideoLibraryKind::Local } else { VideoLibraryKind::Http },
            }
            if c.kind == VideoLibraryKind::Http {
                TextField { id: "salon-url", label: "Adres", placeholder: "http://localhost:8789", value: c.url.clone(),
                    hint: "Yerelde: node scripts/manga-library.mjs <anime klasörü> --port 8789",
                    on_input: move |v: String| cfg.write().url = v.trim().to_string() }
                TextField { id: "salon-key", label: "Erişim anahtarı (isteğe bağlı)", password: true, value: key(), on_input: move |v: String| key.set(v) }
                div { class: "row",
                    Button { id: "salon-save", label: "Kaydet", variant: ButtonVariant::Primary, disabled: c.url.is_empty(), onclick: move |_| save_http(cfg.peek().clone()) }
                }
            } else {
                div { class: "row gap-2",
                    Button { id: "salon-pick", label: "Klasör seç", icon: IconName::Folder, variant: ButtonVariant::Primary, onclick: move |_| {
                        if let Some(p) = rfd::FileDialog::new().set_title("Anime video klasörü").pick_folder() {
                            let mut next = cfg.peek().clone();
                            next.kind = VideoLibraryKind::Local;
                            next.local_path = p.display().to_string();
                            cfg.set(next.clone());
                            save(next);
                        }
                    } }
                    span { class: "t-meta muted ellipsis pf-fill", id: "salon-folder",
                        if c.local_path.is_empty() { "Klasör seçilmedi" } else { "{c.local_path}" }
                    }
                    if !c.local_path.is_empty() {
                        Button { id: "salon-save-local", label: "Kaydet", variant: ButtonVariant::Secondary, onclick: move |_| save_local(cfg.peek().clone()) }
                    }
                }
            }
        }
    }
}

const LANGS: [(&str, &str); 8] = [
    ("tr", "Türkçe"),
    ("en", "İngilizce"),
    ("ja", "Japonca"),
    ("de", "Almanca"),
    ("fr", "Fransızca"),
    ("es", "İspanyolca"),
    ("pt", "Portekizce"),
    ("ru", "Rusça"),
];

fn provider_label(p: &str) -> String {
    match p {
        "anisub" => "AniSub (Türkçe öncelikli)".into(),
        "podnapisi" => "Podnapisi (anahtarsız)".into(),
        "opensubtitles" => "OpenSubtitles".into(),
        other => other.to_string(),
    }
}

/// Web `SubtitleFinder`: altyazı sağlayıcılarında arar ve seçileni bölümün videosunun yanına
/// kaydeder. HTTP kütüphanesinde sunucu (--writable, anahtarlar sunucuda), yerel klasörde
/// uygulamanın kendisi (Podnapisi).
#[component]
fn SubtitleFinder(
    info: SubtitleInfo,
    library: VideoLibrary,
    file: String,
    names: Vec<String>,
    episode: f64,
    on_close: EventHandler<()>,
    on_saved: EventHandler<String>,
) -> Element {
    let mut lang = use_signal(|| "tr".to_string());
    let first_provider = info.providers.first().cloned().unwrap_or_else(|| "podnapisi".into());
    let mut provider = use_signal(move || first_provider);
    let first_name = names.first().cloned().unwrap_or_default();
    let mut query = use_signal(move || first_name);
    let mut ep = use_signal(move || if episode > 0.0 { fmt_number(episode.floor()) } else { String::new() });
    let mut season = use_signal(String::new);
    let mut hits = use_signal(|| None::<Vec<SubtitleHit>>);
    let mut busy = use_signal(String::new);
    let mut error = use_signal(String::new);

    let search_lib = library.clone();
    let search = use_callback(move |_: ()| {
        let q = SubtitleQuery {
            provider: provider.peek().clone(),
            query: query.peek().trim().to_string(),
            lang: lang.peek().clone(),
            season: season.peek().trim().to_string(),
            episode: ep.peek().trim().to_string(),
        };
        if q.query.is_empty() {
            return;
        }
        busy.set("search".into());
        error.set(String::new());
        let lib = search_lib.clone();
        spawn(async move {
            match lib.search_subtitles(&q).await {
                Ok(h) => hits.set(Some(h)),
                Err(e) => {
                    hits.set(None);
                    error.set(e.to_string());
                }
            }
            busy.set(String::new());
        });
    });
    let save_lib = library.clone();
    let save_file = file.clone();
    let save = use_callback(move |hit: SubtitleHit| {
        if !busy.peek().is_empty() {
            return;
        }
        busy.set(hit.id.clone());
        error.set(String::new());
        let lib = save_lib.clone();
        let file = save_file.clone();
        let l = lang.peek().clone();
        let e = ep.peek().trim().to_string();
        spawn(async move {
            match lib.save_subtitle(&hit.provider, &hit.id, &l, &file, &e).await {
                Ok(name) => on_saved.call(name),
                Err(err) => error.set(err.to_string()),
            }
            busy.set(String::new());
        });
    });

    let lang_options: Vec<MenuOption> = LANGS.iter().map(|(c, l)| MenuOption::new(*c, *l)).collect();
    let provider_options: Vec<MenuOption> = info.providers.iter().map(|p| MenuOption::new(p.clone(), provider_label(p))).collect();
    let writable = info.writable;
    rsx! {
        Modal { title: "Altyazı bul", id: "subtitle-finder", on_close: move |_| on_close.call(()),
            div { class: "col gap-3",
                if !writable {
                    div { class: "sl-warning", role: "alert",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { "Sunucu --writable ile başlatılmadığı için altyazı videonun yanına kaydedilemez." }
                    }
                }
                div { class: "se-grid",
                    crate::pages::screen::LabeledDropdown { label: "Dil",
                        Dropdown { id: "subs-lang", label: "Dil", value: lang(), options: lang_options, on_change: move |v: String| lang.set(v) }
                    }
                    if info.providers.len() > 1 {
                        crate::pages::screen::LabeledDropdown { label: "Kaynak",
                            Dropdown { id: "subs-provider", label: "Kaynak", value: provider(), options: provider_options, on_change: move |v: String| provider.set(v) }
                        }
                    } else {
                        span { class: "t-meta muted", "Kaynak: {provider_label(&provider())}" }
                    }
                }
                TextField { id: "subs-query", label: "Ad", value: query(), on_input: move |v: String| query.set(v) }
                div { class: "row gap-2 sl-finder-row",
                    div { class: "pf-fill", TextField { id: "subs-season", label: "Sezon (isteğe bağlı)", value: season(), on_input: move |v: String| season.set(v.chars().filter(char::is_ascii_digit).collect()) } }
                    div { class: "pf-fill", TextField { id: "subs-episode", label: "Bölüm", value: ep(), on_input: move |v: String| ep.set(v.chars().filter(char::is_ascii_digit).collect()) } }
                    Button { id: "subs-search", label: "Ara", variant: ButtonVariant::Primary, loading: busy() == "search", disabled: query().trim().is_empty() || busy() == "search", onclick: move |_| search.call(()) }
                }
                if !error().is_empty() {
                    div { class: "sl-warning danger", role: "alert", id: "subs-error",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { "{error}" }
                    }
                }
                if hits().is_some_and(|h| h.is_empty()) {
                    span { class: "t-meta muted", "Sonuç yok. Adı kısaltmayı ya da bölüm alanını boşaltmayı dene." }
                }
                div { class: "sl-hits", id: "subs-hits",
                    for h in hits().unwrap_or_default() {
                        div {
                            key: "{h.provider}:{h.id}",
                            class: if writable && busy().is_empty() { "sl-hit" } else { "sl-hit disabled" },
                            onclick: {
                                let h = h.clone();
                                move |_| if writable { save.call(h.clone()) }
                            },
                            div { class: "col pf-fill",
                                span { class: "sl-hit-name", if h.name.is_empty() { "{h.id}" } else { "{h.name}" } }
                                span { class: "t-meta muted", "{h.downloads} indirme" }
                            }
                            if busy() == h.id { span { class: "spinner" } } else { span { class: "sl-hit-get", "İndir" } }
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.salon-page { width: 100%; box-sizing: border-box; max-width: 1400px; margin: 0 auto; padding: var(--space-4) var(--space-6) var(--space-6); display: flex; flex-direction: column; gap: var(--space-4); }
.salon-page.theater { max-width: none; padding-left: 0; padding-right: 0; }
.salon-page.theater .sl-head, .salon-page.theater .sl-now { padding-left: var(--space-6); padding-right: var(--space-6); }
.sl-detail-btn { margin-top: 20px; display: flex; }
.sl-loading { display: flex; justify-content: center; padding: 40px; }
.sl-card { padding: 20px; border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); max-width: 640px; }
.sl-card-title { font-weight: 700; font-size: 15px; }
.sl-warning { display: flex; align-items: center; gap: var(--space-2); padding: 10px 12px; border-radius: var(--radius-m); color: var(--warning); background: rgba(240, 180, 80, 0.1); border: 1px solid rgba(240, 180, 80, 0.3); font-size: 13px; }
.sl-warning.danger { color: var(--danger); background: rgba(239, 107, 115, 0.1); border-color: rgba(239, 107, 115, 0.3); }
.sl-info { padding: 12px 14px; border-radius: var(--radius-m); background: var(--accent-wash); border: 1px solid var(--hairline); font-size: 13px; }
.sl-folder-list { display: flex; flex-direction: column; max-height: 360px; overflow-y: auto; }
.sl-folder-row { display: flex; align-items: center; gap: var(--space-2); padding: 8px 10px; border-radius: var(--radius-m); cursor: pointer; font-size: 13px; }
.sl-folder-row:hover { background: var(--surface-2); }
.sl-open { border: none; background: transparent; color: var(--accent); font-weight: 600; cursor: pointer; padding: 4px 8px; border-radius: var(--radius-s); font-family: var(--font-ui); }
.sl-open:hover { background: var(--accent-wash); }
.sl-layout { display: flex; gap: var(--space-4); align-items: flex-start; }
.sl-player-host { width: 100%; }
.sl-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--space-3); }
.sl-now { display: flex; align-items: center; gap: var(--space-2); min-height: 36px; }
.sl-now-title { font-weight: 700; }
.sl-episodes { width: 320px; flex-shrink: 0; padding: 12px; max-height: 720px; overflow-y: auto; gap: 2px; }
.sl-ep-head { padding: 0 8px 8px; align-items: center; }
.sl-ep { display: flex; align-items: center; gap: var(--space-2); padding: 7px 8px; border-radius: 10px; cursor: pointer; }
.sl-ep:hover { background: var(--surface-2); }
.sl-ep.active { background: var(--accent-wash); }
.sl-ep.seen .sl-ep-label { color: var(--text-muted); }
.sl-ep-icon { width: 18px; height: 18px; flex-shrink: 0; }
.sl-ep-icon.accent { color: var(--accent); }
.sl-ep-icon.success { color: var(--success); }
.sl-ep-text { min-width: 0; flex: 1; }
.sl-ep-label { font-size: 14px; font-weight: 500; }
.sl-ep.active .sl-ep-label { font-weight: 700; }
@media (max-width: 1199px) {
  .sl-layout { flex-direction: column; align-items: stretch; }
  .sl-episodes { width: auto; max-width: none; max-height: none; }
}
.sl-finder-row { align-items: flex-end; }
.sl-hits { display: flex; flex-direction: column; max-height: 340px; overflow-y: auto; }
.sl-hit { display: flex; align-items: flex-start; gap: var(--space-2); padding: 8px 10px; border-radius: var(--radius-m); cursor: pointer; }
.sl-hit:hover { background: var(--surface-2); }
.sl-hit.disabled { opacity: 0.5; cursor: default; }
.sl-hit-name { font-size: 13px; }
.sl-hit-get { color: var(--accent); font-weight: 600; font-size: 13px; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watched_progress_rules() {
        assert_eq!(watched_after(2, 12, 3.0), Some(3));
        assert_eq!(watched_after(3, 12, 3.0), None);
        assert_eq!(watched_after(5, 12, 3.0), None);
        assert_eq!(watched_after(11, 12, 14.0), Some(12));
        assert_eq!(watched_after(0, 0, 7.0), Some(7));
        assert_eq!(watched_after(0, 12, 0.0), None);
        assert_eq!(watched_after(3, 12, 3.5), None);
    }
}
