//! Komut paleti (web `components/CommandPalette.tsx`): Ctrl+K ile her sayfadan açılır, yeniden
//! Ctrl+K ya da Esc kapatır. Üst çubuktaki "Ctrl K" ipucuna tıklamak da açar.
//!
//! Gruplar web ile aynı sırada: **Animeler** (en az 2 harf, 200 ms bekleme, adla ilk 8 kayıt;
//! seçilen anime adıyla Anime sayfasında aranır), **İşlemler** (yalnızca yönetici: "Yeni anime
//! ekle"), **Sayfalar** (kenar çubuğundaki sayfalar ve Profil), **Hesap** ("Çıkış yap").
//! Animeler dışındaki öğeler yazılan metne göre bulanık süzülür (cmdk gibi: harfler sırayla
//! geçmeli; kelime başı ve bitişik eşleşme önce gelir). ↑/↓ döngülü gezer, Enter çalıştırır.
//!
//! Web'deki "CSV ile toplu içe aktar" masaüstünde içe aktarma gelene kadar listede yok.

use dioxus::prelude::*;

use super::search::{DEBOUNCE_MS, MIN_CHARS, search_query};
use crate::components::*;
use crate::models::Anime;
use crate::router::{NAV, Route};
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::text::fold;
use crate::utils::time::sleep_ms;

#[derive(Clone, Debug, PartialEq)]
pub enum PaletteAction {
    /// Anime sayfasında bu adla ara (web `/anime?q=`)
    Anime(String),
    NewAnime,
    Go(Route),
    Logout,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaletteItem {
    pub group: &'static str,
    pub label: String,
    pub sub: String,
    pub icon: Option<IconName>,
    pub cover: String,
    /// Süzmede kullanılan metin (web `value`)
    pub value: String,
    pub action: PaletteAction,
}

/// Web'deki sayfa açıklamaları (`config/navigation.tsx`)
pub fn route_description(r: Route) -> &'static str {
    match r {
        Route::Anime => "İzlediğin ve izleyeceğin animeler",
        Route::Manga => "Okuma listen",
        Route::Books => "Kitap arşivin",
        Route::Series => "Dizi takibi",
        Route::Movies => "Film arşivin",
        Route::Library => "Fiziksel ciltlerin",
        Route::Watchlist => "Sıradaki izlemeler",
        Route::Waitlist => "Yayınlanmasını beklediklerin",
        Route::Readlist => "Sıradaki okumalar",
        _ => "",
    }
}

/// Anime satırının alt yazısı (web: "Film"/"TV" · "N bölüm" · yayın durumu)
pub fn anime_meta(a: &Anime) -> String {
    let mut parts = vec![if a.is_movie { "Film".to_string() } else { "TV".to_string() }];
    if a.total_episodes > 0 {
        parts.push(format!("{} bölüm", a.total_episodes));
    }
    if !a.anime_status.is_empty() {
        parts.push(a.anime_status.clone());
    }
    parts.join(" · ")
}

/// Bulanık eşleşme puanı (0 = eşleşmez). Sorgunun harfleri sırayla geçmeli; bitişik eşleşme ve
/// kelime başında başlayan eşleşme daha yüksek puan alır. Boşluklar yok sayılır.
pub fn fuzzy_score(query: &str, value: &str) -> u32 {
    let q: Vec<char> = fold(query).chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return 1;
    }
    let v = fold(value);
    let qs: String = q.iter().collect();
    if v.split_whitespace().any(|w| w.starts_with(&qs)) {
        return 4;
    }
    if v.contains(&qs) {
        return 3;
    }
    let mut it = q.iter().peekable();
    for c in v.chars() {
        if it.peek() == Some(&&c) {
            it.next();
        }
    }
    if it.peek().is_none() { 1 } else { 0 }
}

/// Görünen öğeler: animeler her zaman (sunucu zaten süzdü), diğerleri süzülüp puana göre sıralanır
pub fn visible_items(query: &str, hits: &[Anime], admin: bool, signed_in: bool, cover_origin: &str) -> Vec<PaletteItem> {
    let mut out: Vec<PaletteItem> = hits
        .iter()
        .map(|a| PaletteItem {
            group: "Animeler",
            label: a.name.clone(),
            sub: anime_meta(a),
            icon: None,
            cover: if a.cover.is_empty() { String::new() } else { a.cover_url(cover_origin) },
            value: a.name.clone(),
            action: PaletteAction::Anime(a.name.clone()),
        })
        .collect();

    let mut rest = Vec::new();
    if admin {
        rest.push(PaletteItem {
            group: "İşlemler",
            label: "Yeni anime ekle".into(),
            sub: String::new(),
            icon: Some(IconName::Plus),
            cover: String::new(),
            value: "yeni anime ekle create".into(),
            action: PaletteAction::NewAnime,
        });
    }
    for r in NAV.iter().flat_map(|s| s.routes.iter().copied()) {
        rest.push(PaletteItem {
            group: "Sayfalar",
            label: r.label().into(),
            sub: String::new(),
            icon: Some(r.icon()),
            cover: String::new(),
            value: format!("sayfa {} {}", r.label(), route_description(r)),
            action: PaletteAction::Go(r),
        });
    }
    if signed_in {
        rest.push(PaletteItem {
            group: "Sayfalar",
            label: "Profil".into(),
            sub: String::new(),
            icon: Some(IconName::User),
            cover: String::new(),
            value: "sayfa profil hesap".into(),
            action: PaletteAction::Go(Route::Account),
        });
        rest.push(PaletteItem {
            group: "Hesap",
            label: "Çıkış yap".into(),
            sub: String::new(),
            icon: Some(IconName::Logout),
            cover: String::new(),
            value: "çıkış yap logout".into(),
            action: PaletteAction::Logout,
        });
    }

    let q = query.trim();
    for group in ["İşlemler", "Sayfalar", "Hesap"] {
        let mut scored: Vec<(u32, usize, PaletteItem)> = rest
            .iter()
            .enumerate()
            .filter(|(_, it)| it.group == group)
            .map(|(i, it)| (if q.is_empty() { 1 } else { fuzzy_score(q, &it.value) }, i, it.clone()))
            .filter(|(s, _, _)| *s > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        out.extend(scored.into_iter().map(|(_, _, it)| it));
    }
    out
}

#[component]
pub fn CommandPalette() -> Element {
    let mut ui = use_ui();
    let mut nav = use_nav();
    let auth = use_auth();
    let mut query = use_signal(String::new);
    let mut hits = use_signal(Vec::<Anime>::new);
    let mut loading = use_signal(|| false);
    let mut active = use_signal(|| 0usize);
    let mut generation = use_signal(|| 0u64);
    let cover_origin = auth.api.origin().to_string();
    let admin = auth.is_admin();
    let signed_in = auth.is_signed_in();

    use_drop(move || {
        let mut flag = ui.text_input_focused;
        flag.set(false);
        ui.focus_shell();
    });

    let q = query();
    let api_auth = auth.clone();
    use_effect(use_reactive!(|q| {
        let text = q.trim().to_string();
        let g = *generation.peek() + 1;
        generation.set(g);
        active.set(0);
        if text.chars().count() < MIN_CHARS {
            hits.set(Vec::new());
            loading.set(false);
            return;
        }
        loading.set(true);
        let auth = api_auth.clone();
        spawn(async move {
            sleep_ms(DEBOUNCE_MS).await;
            if *generation.peek() != g {
                return;
            }
            let res = auth.api.anime_table(&search_query(&text)).await;
            if *generation.peek() != g {
                return;
            }
            match res {
                Ok(page) => hits.set(page.data),
                Err(e) => {
                    auth.handle_error(&e);
                    hits.set(Vec::new());
                }
            }
            loading.set(false);
        });
    }));

    let items = visible_items(&q, &hits(), admin, signed_in, &cover_origin);
    let n = items.len();
    let current = if n == 0 { 0 } else { active().min(n - 1) };

    let logout_auth = auth.clone();
    let run = move |action: PaletteAction| {
        ui.palette_open.set(false);
        match action {
            PaletteAction::Anime(name) => {
                ui.anime_query.set(name.clone());
                ui.search_query.set(name);
                nav.go(Route::Anime);
            }
            PaletteAction::NewAnime => {
                ui.create_anime.set(true);
                nav.go(Route::Anime);
            }
            PaletteAction::Go(r) => nav.go(r),
            PaletteAction::Logout => {
                let auth = logout_auth.clone();
                spawn(async move {
                    auth.logout().await;
                    ui.info("Çıkış yapıldı");
                });
            }
        }
    };

    let key_items = items.clone();
    let mut key_run = run.clone();
    let on_key = move |e: KeyboardEvent| match e.key() {
        Key::Named(NamedKey::ArrowDown) if n > 0 => {
            e.prevent_default();
            e.stop_propagation();
            active.set((current + 1) % n);
        }
        Key::Named(NamedKey::ArrowUp) if n > 0 => {
            e.prevent_default();
            e.stop_propagation();
            active.set(if current == 0 { n - 1 } else { current - 1 });
        }
        Key::Named(NamedKey::Enter) => {
            e.prevent_default();
            e.stop_propagation();
            if let Some(it) = key_items.get(current) {
                key_run(it.action.clone());
            }
        }
        Key::Named(NamedKey::Escape) => {
            e.stop_propagation();
            ui.palette_open.set(false);
        }
        _ => {}
    };

    let empty_text =
        if loading() && hits.read().is_empty() && q.trim().chars().count() >= MIN_CHARS { "Aranıyor…" } else { "Sonuç yok" };

    rsx! {
        div { class: "overlay palette-overlay", id: "palette", onclick: move |_| ui.palette_open.set(false),
            div { class: "palette", role: "dialog", aria_label: "Komut paleti", onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "palette-input",
                    SearchInput {
                        id: "palette-input",
                        value: q.clone(),
                        placeholder: "Anime ara ya da bir komut yaz…",
                        on_input: move |v: String| query.set(v),
                        on_mounted: move |el: std::rc::Rc<MountedData>| {
                            // Blitz programla verilen odakta focus olayı üretmiyor: bayrak elle
                            let mut flag = ui.text_input_focused;
                            flag.set(true);
                            spawn(async move { let _ = el.set_focus(true).await; });
                        },
                        on_key,
                    }
                    span { class: "kbd", "Esc" }
                }
                div { class: "palette-list", id: "palette-list",
                    if n == 0 {
                        div { class: "palette-empty", id: "palette-empty", "{empty_text}" }
                    }
                    for (i, it) in items.iter().enumerate() {
                        if i == 0 || items[i - 1].group != it.group {
                            div { key: "h-{it.group}", class: "palette-heading", "{it.group}" }
                        }
                        {
                            let action = it.action.clone();
                            let mut run = run.clone();
                            rsx! {
                                div {
                                    key: "{it.group}-{it.value}",
                                    id: "palette-item-{i}",
                                    role: "option",
                                    class: if i == current { "palette-item selected" } else { "palette-item" },
                                    onmouseenter: move |_| active.set(i),
                                    onclick: move |e: MouseEvent| { e.stop_propagation(); run(action.clone()) },
                                    if it.group == "Animeler" {
                                        div { class: "palette-cover",
                                            if !it.cover.is_empty() {
                                                img { src: "{it.cover}", alt: "" }
                                            }
                                        }
                                        div { class: "palette-text",
                                            span { class: "palette-label", "{it.label}" }
                                            span { class: "palette-sub", "{it.sub}" }
                                        }
                                    } else {
                                        if let Some(icon) = it.icon {
                                            Icon { name: icon }
                                        }
                                        span { class: "palette-label", "{it.label}" }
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
.palette-overlay { align-items: flex-start; padding-top: 12vh; }
.palette {
  width: 640px; max-width: calc(100vw - 32px); display: flex; flex-direction: column; overflow: hidden;
  background: var(--surface-1); border: 1px solid var(--hairline); border-radius: 14px;
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6); animation: k-rise-in var(--motion-base) ease-out;
}
.palette-input { display: flex; align-items: center; gap: 10px; padding: 0 16px 0 6px; border-bottom: 1px solid var(--hairline); }
.palette-input .search { flex: 1 1 0px; height: 52px; background: transparent; border: none; box-shadow: none; }
.palette-input .search .kbd { display: none; }
.palette-list { max-height: 60vh; overflow-y: auto; padding: 8px; display: flex; flex-direction: column; }
.palette-heading { padding: 10px 10px 6px; font-size: 11px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--text-faint); }
.palette-item { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 8px; cursor: pointer; color: var(--text); font-size: 14.5px; flex-shrink: 0; }
.palette-item .icon { width: 20px; height: 20px; color: var(--text-muted); }
.palette-item.selected { background: var(--accent-wash); }
.palette-item.selected .icon { color: var(--accent-soft); }
.palette-cover { width: 30px; height: 42px; border-radius: 4px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); }
.palette-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.palette-text { display: flex; flex-direction: column; min-width: 0; flex: 1 1 0px; }
.palette-label { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.palette-sub { font-size: 12px; color: var(--text-muted); }
.palette-empty { padding: 32px 0; text-align: center; font-size: 13.5px; color: var(--text-muted); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_like_cmdk() {
        assert_eq!(fuzzy_score("ayar", "sayfa Ayarlar"), 4);
        assert_eq!(fuzzy_score("ayf", "sayfa Ayarlar"), 3);
        assert_eq!(fuzzy_score("wtl", "sayfa Watchlist Sıradaki izlemeler"), 1);
        assert_eq!(fuzzy_score("çıkış", "çıkış yap logout"), 4);
        assert_eq!(fuzzy_score("ÇIKIŞ", "çıkış yap logout"), 4, "Türkçe büyük/küçük harf katlanır");
        assert_eq!(fuzzy_score("zzz", "sayfa Anime"), 0);
    }

    #[test]
    fn groups_and_filtering() {
        let all = visible_items("", &[], false, true, "");
        assert_eq!(all.first().map(|i| i.group), Some("Sayfalar"));
        assert!(all.iter().any(|i| i.label == "Profil"));
        assert_eq!(all.last().map(|i| i.label.as_str()), Some("Çıkış yap"));
        assert!(!all.iter().any(|i| i.group == "İşlemler"), "yönetici değilse işlem yok");

        let admin = visible_items("yeni", &[], true, true, "");
        assert_eq!(admin[0].action, PaletteAction::NewAnime);

        let hits = vec![Anime { name: "Mushishi".into(), total_episodes: 26, anime_status: "Finished".into(), ..Default::default() }];
        let v = visible_items("mush", &hits, false, true, "");
        assert_eq!(v[0].group, "Animeler");
        assert_eq!(v[0].sub, "TV · 26 bölüm · Finished");
        assert_eq!(v[0].action, PaletteAction::Anime("Mushishi".into()));

        let w = visible_items("sıradaki", &[], false, true, "");
        assert_eq!(w.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["Watchlist", "Readlist"]);
    }
}
