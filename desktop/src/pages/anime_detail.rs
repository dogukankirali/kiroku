//! Anime ayrıntı sayfası (web `app/anime/detail/page.tsx`): Kiroku kaydı (puan, ilerleme, notlar)
//! ve AniList'ten ayrıntılar (açıklama, stüdyo, yayın tarihleri, karakterler, ilişkili animeler,
//! öneriler, fragman, bağlantılar).
//!
//! Masaüstü farkları:
//! - Fragman sayfaya gömülmez (WebView yok): YouTube küçük resmi gösterilir, tıklayınca
//!   tarayıcıda açılır.
//! - "Salon'da izle" düğmesi kütüphane kökünü okuyarak klasör eşleşmesini denetler; yerel klasör
//!   masaüstünde kalıcı olduğu için web'deki "her sekmede yeniden seç" durumu yok.
//! - İlişkili/önerilen animelerin arşivde olup olmadığını bulmak için katalog sayfa sayfa alınır
//!   (web tek istekte en fazla 1000 kayıt alabiliyor).

use std::collections::HashMap;

use dioxus::prelude::*;

use crate::anilist::mal_id_from_link;
use crate::anilist_detail::*;
use crate::api::anime::{AnimeFilters, AnimeQuery};
use crate::components::anime_panel::open_external;
use crate::components::*;
use crate::models::Anime;
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::use_nav;
use crate::utils::anime::{format_watch_date, is_web_link};

/// Ad karşılaştırması (web `norm`): küçük harf, harf/rakam dışı her şey boşluk
pub fn norm(s: &str) -> String {
    let lower = crate::utils::text::fold(s);
    lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Arşivdeki animeler: AniList kimliği, MAL kimliği ve adla (web `localIdOf`)
#[derive(Clone, Default, PartialEq)]
pub struct LocalIndex {
    by_anilist: HashMap<i64, i64>,
    by_mal: HashMap<i64, i64>,
    by_name: HashMap<String, i64>,
}

impl LocalIndex {
    pub fn new(catalog: &[Anime]) -> Self {
        let mut ix = Self::default();
        for a in catalog {
            if let Some(mal) = mal_id_from_link(&a.mal_anime_link) {
                ix.by_mal.insert(mal, a.id);
            }
            if a.anilist_id > 0 {
                ix.by_anilist.insert(a.anilist_id, a.id);
            }
            ix.by_name.insert(norm(&a.name), a.id);
        }
        ix
    }

    pub fn find(&self, m: &RelatedMedia) -> Option<i64> {
        self.by_anilist
            .get(&m.id)
            .or_else(|| m.id_mal.and_then(|id| self.by_mal.get(&id)))
            .or_else(|| m.title.romaji.as_deref().and_then(|t| self.by_name.get(&norm(t))))
            .or_else(|| m.title.english.as_deref().and_then(|t| self.by_name.get(&norm(t))))
            .copied()
    }
}

/// "Bağlantılar" bölümü: izleme linki, MAL, AniList, yayın siteleri ve resmi site
pub fn detail_links(anime: Option<&Anime>, media: Option<&MediaDetail>, mal_id: Option<i64>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(a) = anime
        && is_web_link(&a.anime_link)
    {
        out.push(("İzleme linki".to_string(), a.anime_link.clone()));
    }
    if let Some(id) = mal_id {
        out.push(("MyAnimeList".to_string(), format!("https://myanimelist.net/anime/{id}")));
    }
    if let Some(m) = media {
        if !m.site_url.is_empty() {
            out.push(("AniList".to_string(), m.site_url.clone()));
        }
        for l in &m.external_links {
            if l.kind == "STREAMING" || l.site == "Official Site" {
                out.push((l.site.clone(), l.url.clone()));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|(_, url)| seen.insert(url.clone()));
    out
}

/// AniList yanıtı: henüz gelmedi, bulunamadı/ulaşılamadı ya da bulundu (web `undefined/null/MediaDetail`)
#[derive(Clone, PartialEq)]
enum MediaState {
    Loading,
    Missing,
    Found(Box<MediaDetail>),
}

#[component]
pub fn AnimeDetailPage(id: i64) -> Element {
    let auth = use_auth();
    let mut nav = use_nav();
    let mut anime = use_signal(|| None::<Anime>);
    let mut media = use_signal(|| MediaState::Loading);
    let mut error = use_signal(|| None::<String>);
    let mut catalog = use_signal(LocalIndex::default);
    let mut show_spoilers = use_signal(|| false);
    let mut expanded = use_signal(|| false);
    let mut attempt = use_signal(|| 0u32);
    let cover_origin = auth.api.origin().to_string();

    let load_auth = auth.clone();
    let try_n = attempt();
    use_effect(use_reactive!(|id, try_n| {
        let _ = try_n;
        anime.set(None);
        media.set(MediaState::Loading);
        error.set(None);
        expanded.set(false);
        let auth = load_auth.clone();
        spawn(async move {
            let a = match auth.api.anime_by_id(id).await {
                Ok(a) => a,
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message()));
                    return;
                }
            };
            anime.set(Some(a.clone()));
            let mal = mal_id_from_link(&a.mal_anime_link);
            match fetch_media_detail(Some(a.anilist_id), mal, &a.name, "ANIME").await {
                Ok(Some(m)) => media.set(MediaState::Found(Box::new(m))),
                Ok(None) => media.set(MediaState::Missing),
                Err(e) => {
                    tracing::warn!(error = %e, "AniList ayrıntısı alınamadı");
                    media.set(MediaState::Missing);
                }
            }
        });
    }));

    // İlişkili/önerilen animeler arşivde mi: katalog bir kez, sayfa sayfa
    let cat_auth = auth.clone();
    use_hook(move || {
        let auth = cat_auth.clone();
        spawn(async move {
            let mut all = Vec::new();
            for page in 1..=50 {
                let q = AnimeQuery { page, count: 1000, order_by: "Name".into(), descending: false, filters: AnimeFilters::default() };
                match auth.api.anime_table(&q).await {
                    Ok(p) => {
                        let done = p.data.len() < 1000 || page >= p.pagination.total_page_count;
                        all.extend(p.data);
                        if done {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            catalog.set(LocalIndex::new(&all));
        });
    });

    if let Some(msg) = error() {
        return rsx! {
            div { class: "detail-page", id: "anime-detail",
                div { class: "detail-inner",
                    div { class: "anime-error", role: "alert", id: "detail-error",
                        Icon { name: IconName::Warning, class: "icon-s".to_string() }
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| attempt += 1 }
                    }
                }
            }
        };
    }

    let a = anime();
    let m_state = media();
    let m = match &m_state {
        MediaState::Found(m) => Some(m.as_ref().clone()),
        _ => None,
    };
    let m_ref = m.as_ref();
    let cover = m_ref
        .and_then(|m| m.cover_image.extra_large.clone())
        .or_else(|| a.as_ref().filter(|a| !a.cover.is_empty()).map(|a| a.cover_url(&cover_origin)))
        .or_else(|| m_ref.and_then(|m| m.cover_image.large.clone()))
        .unwrap_or_default();
    let description = plain_description(m_ref.and_then(|m| m.description.as_deref()));
    // Uzun açıklama 7 satırda kesilir (web line-clamp 7, "Devamını oku" 500+ karakterde)
    let long_desc = description.chars().count() > 500;
    let relations: Vec<RelationEdge> =
        m_ref.map(|m| m.relations.edges.iter().filter(|e| e.node.kind.as_deref() == Some("ANIME")).cloned().collect()).unwrap_or_default();
    let recs: Vec<RelatedMedia> =
        m_ref.map(|m| m.recommendations.nodes.iter().filter_map(|n| n.media_recommendation.clone()).collect()).unwrap_or_default();
    let spoilers = show_spoilers();
    let tags: Vec<Tag> =
        m_ref.map(|m| m.tags.iter().filter(|t| spoilers || !t.is_media_spoiler).take(18).cloned().collect()).unwrap_or_default();
    let spoiler_count = m_ref.map(|m| m.tags.iter().filter(|t| t.is_media_spoiler).count()).unwrap_or(0);
    let rankings: Vec<Ranking> =
        m_ref.map(|m| m.rankings.iter().filter(|r| r.all_time || r.year.is_some()).take(4).cloned().collect()).unwrap_or_default();
    let total = a.as_ref().map(|a| a.total_episodes).filter(|t| *t > 0).or_else(|| m_ref.and_then(|m| m.episodes)).unwrap_or(0);
    let watched = a.as_ref().map(|a| a.watch_status).unwrap_or(0);
    let percent = if total > 0 { (watched as f64 / total as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 };
    let mal_id = m_ref.and_then(|m| m.id_mal).or_else(|| a.as_ref().and_then(|a| mal_id_from_link(&a.mal_anime_link)));
    let accent = m_ref.and_then(|m| m.cover_image.color.clone()).unwrap_or_else(|| "#8B7CF6".to_string());
    let banner = m_ref.and_then(|m| m.banner_image.clone()).unwrap_or_default();
    let genres: Vec<String> = match m_ref {
        Some(m) if !m.genres.is_empty() => m.genres.clone(),
        _ => a.as_ref().map(|a| a.genre.split(',').map(|g| g.trim().to_string()).filter(|g| !g.is_empty()).collect()).unwrap_or_default(),
    };
    let subtitle = a
        .as_ref()
        .map(|a| {
            let english = m_ref.and_then(|m| m.title.english.clone()).filter(|e| *e != a.name).unwrap_or_else(|| a.english_name.clone());
            [english, m_ref.and_then(|m| m.title.native.clone()).unwrap_or_default()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    let links = detail_links(a.as_ref(), m_ref, mal_id);
    let ix = catalog();

    rsx! {
        div { class: "detail-page", id: "anime-detail",
            div { class: "detail-inner",
                div { class: "detail-back", id: "detail-back", role: "button", onclick: move |_| nav.go(Route::Anime),
                    Icon { name: IconName::Back, class: "icon-s".to_string() }
                    span { "Anime arşivi" }
                }

                // Üst bölüm: banner + kapak + başlık
                div { class: "detail-card detail-hero",
                    div { class: "detail-banner", background: "{accent}40",
                        if !banner.is_empty() {
                            img { class: "detail-banner-img", src: "{banner}", alt: "" }
                        } else {
                            div { class: "detail-banner-img", background: "linear-gradient(120deg, {accent}73, transparent)" }
                        }
                        div { class: "detail-banner-fade" }
                    }
                    div { class: "detail-head",
                        div { class: "detail-cover",
                            if !cover.is_empty() {
                                img { src: "{cover}", alt: "" }
                            } else {
                                div { class: "skeleton detail-cover-skeleton" }
                            }
                        }
                        div { class: "detail-titles",
                            if let Some(a) = &a {
                                span { class: "detail-name", id: "detail-name", "{a.name}" }
                                if !subtitle.is_empty() {
                                    span { class: "detail-sub muted", "{subtitle}" }
                                }
                            } else {
                                div { class: "skeleton detail-name-skeleton" }
                            }
                            div { class: "detail-genres",
                                for g in genres.iter() {
                                    span { key: "{g}", class: "detail-genre", "{g}" }
                                }
                            }
                            div { class: "detail-stats",
                                if let Some(a) = a.as_ref().filter(|a| a.score > 0.0) {
                                    DetailStat { label: "Senin puanın", value: format!("{}", a.score), icon: Some(IconName::StarFilled), tone: "warning" }
                                }
                                if let Some(s) = m_ref.and_then(|m| m.average_score).filter(|s| *s > 0) {
                                    DetailStat { label: "AniList", value: format!("{s}%") }
                                }
                                if let Some(a) = a.as_ref().filter(|a| a.mal_score > 0.0) {
                                    DetailStat { label: "MyAnimeList", value: format!("{:.2}", a.mal_score) }
                                }
                                if let Some(p) = m_ref.and_then(|m| m.popularity).filter(|p| *p > 0) {
                                    DetailStat { label: "Popülerlik", value: thousands(p) }
                                }
                                if let Some(f) = m_ref.and_then(|m| m.favourites).filter(|f| *f > 0) {
                                    DetailStat { label: "Favori", value: thousands(f), icon: Some(IconName::Heart), tone: "danger" }
                                }
                            }
                            if let Some(a) = a.clone() {
                                crate::pages::salon::SalonButton { anime: a }
                            }
                        }
                    }
                }

                if m_state == MediaState::Loading {
                    div { class: "detail-progress", id: "detail-loading", div { class: "detail-progress-bar" } }
                }
                if m_state == MediaState::Missing {
                    div { class: "detail-info", role: "status", id: "detail-missing",
                        Icon { name: IconName::Info, class: "icon-s".to_string() }
                        span { "Bu anime AniList'te bulunamadı ya da AniList'e şu an ulaşılamıyor; yalnızca arşivdeki bilgiler gösteriliyor." }
                    }
                }

                div { class: "detail-columns",
                    // Sol sütun
                    div { class: "detail-left",
                        if let Some(a) = &a {
                            DetailSection { title: "Senin kaydın",
                                div { class: "detail-progress-row",
                                    span { class: "t-meta muted", "İlerleme" }
                                    span { class: "detail-strong", if total > 0 { "{watched}/{total}" } else { "{watched}/?" } }
                                }
                                div { class: "detail-track", div { class: "detail-track-fill", width: "{percent}%" } }
                                InfoRow { label: "Puan",
                                    if a.score > 0.0 { "{a.score}" } else { span { class: "muted", "Puanlanmadı" } }
                                }
                                InfoRow { label: "Watchlist",
                                    if a.plan_to_watch {
                                        span { class: "detail-inlist", Icon { name: IconName::BookmarkFilled, class: "icon-s".to_string() } "Listede" }
                                    } else {
                                        "Hayır"
                                    }
                                }
                                InfoRow { label: "Başladım", "{format_watch_date(&a.started_at)}" }
                                InfoRow { label: "Bitirdim", "{format_watch_date(&a.finished_at)}" }
                                if !a.notes.is_empty() {
                                    div { class: "detail-notes muted", "{a.notes}" }
                                }
                            }
                        }
                        if let Some(m) = m_ref {
                            DetailSection { title: "Bilgiler",
                                for (label, value) in info_rows(m, &rankings) {
                                    InfoRow { key: "{label}{value}", label, "{value}" }
                                }
                            }
                        }
                        DetailSection { title: "Bağlantılar",
                            div { class: "detail-links",
                                for (site, url) in links {
                                    div { key: "{url}", class: "detail-link", role: "button", onclick: move |_| open_external(&url),
                                        "{site}"
                                        Icon { name: IconName::External, class: "icon-s".to_string() }
                                    }
                                }
                            }
                        }
                    }

                    // Sağ sütun
                    div { class: "detail-right",
                        if !description.is_empty() {
                            DetailSection { title: "Konu",
                                div { class: if !expanded() && long_desc { "detail-desc clamped" } else { "detail-desc" }, id: "detail-desc", "{description}" }
                                if long_desc {
                                    div { class: "detail-more", role: "button", id: "detail-more", onclick: move |_| expanded.toggle(),
                                        if expanded() { "Daha az" } else { "Devamını oku" }
                                    }
                                }
                                div { class: "detail-foot", "Açıklama AniList'ten (İngilizce)." }
                            }
                        }
                        if let Some(t) = m_ref.and_then(|m| m.trailer.clone()).filter(|t| t.site == "youtube") {
                            DetailSection { title: "Fragman",
                                div { class: "detail-trailer", id: "detail-trailer", role: "button",
                                    onclick: { let url = format!("https://www.youtube.com/watch?v={}", t.id); move |_| open_external(&url) },
                                    img { src: "https://img.youtube.com/vi/{t.id}/hqdefault.jpg", alt: "" }
                                    div { class: "detail-play", Icon { name: IconName::PlayCircle } span { "YouTube'da izle" } }
                                }
                            }
                        }
                        if !relations.is_empty() {
                            DetailSection { title: "İlişkili animeler",
                                div { class: "detail-cards",
                                    for e in relations.iter() {
                                        RelatedCard { key: "r{e.node.id}", m: e.node.clone(), caption: relation_tr(&e.relation_type).to_string(), local_id: ix.find(&e.node) }
                                    }
                                }
                            }
                        }
                        if let Some(m) = m_ref.filter(|m| !m.characters.edges.is_empty()) {
                            DetailSection { title: "Karakterler",
                                div { class: "detail-chars",
                                    for c in m.characters.edges.iter() {
                                        div { key: "{c.node.id}", class: "detail-char",
                                            div { class: "detail-char-img",
                                                if let Some(src) = c.node.image.as_ref().and_then(|i| i.medium.clone()) {
                                                    img { src: "{src}", alt: "" }
                                                }
                                            }
                                            div { class: "detail-char-text",
                                                span { class: "detail-char-name", "{c.node.name.full}" }
                                                span { class: "detail-char-role",
                                                    "{role_tr(&c.role)}"
                                                    if let Some(va) = c.voice_actors.first() { " · {va.name.full}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !tags.is_empty() {
                            DetailSection { title: "Etiketler",
                                extra: if spoiler_count > 0 {
                                    Some(rsx! {
                                        div { class: "detail-more muted", role: "button", id: "detail-spoilers", onclick: move |_| show_spoilers.toggle(),
                                            if spoilers { "Spoiler etiketleri gizle" } else { "{spoiler_count} spoiler etiketi göster" }
                                        }
                                    })
                                } else { None },
                                div { class: "detail-tags",
                                    for t in tags.iter() {
                                        Tooltip { key: "{t.name}", text: format!("Uygunluk %{}", t.rank), placement: TooltipPlacement::Top,
                                            span { class: if t.is_media_spoiler { "detail-tag spoiler" } else { "detail-tag" }, "{t.name}" }
                                        }
                                    }
                                }
                            }
                        }
                        if !recs.is_empty() {
                            DetailSection { title: "Bunu sevenler bunları da sevdi",
                                div { class: "detail-cards",
                                    for r in recs.iter() {
                                        RelatedCard { key: "c{r.id}", m: r.clone(), local_id: ix.find(r) }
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

/// "Bilgiler" satırları (web sırasıyla); boş değerler atlanır
pub fn info_rows(m: &MediaDetail, rankings: &[Ranking]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, Option<String>)> = vec![
        ("Format".into(), m.format.as_deref().map(|f| format_tr(f).to_string())),
        ("Durum".into(), m.status.as_deref().map(|s| status_tr(s).to_string())),
        (
            "Bölüm".into(),
            m.episodes.map(|e| e.to_string()).or_else(|| m.next_airing_episode.as_ref().map(|n| format!("{}+", n.episode - 1))),
        ),
        ("Bölüm süresi".into(), m.duration.filter(|d| *d > 0).map(|d| format!("{d} dk"))),
        ("Sıradaki bölüm".into(), m.next_airing_episode.as_ref().map(next_airing_text)),
        (
            "Sezon".into(),
            match (&m.season, m.season_year) {
                (Some(s), y) => Some(format!("{} {}", season_tr(s), y.map(|y| y.to_string()).unwrap_or_default()).trim().to_string()),
                (None, Some(y)) => Some(y.to_string()),
                _ => None,
            },
        ),
        ("Başlangıç".into(), format_fuzzy(m.start_date.as_ref())),
        ("Bitiş".into(), format_fuzzy(m.end_date.as_ref())),
        ("Stüdyo".into(), Some(m.studios.nodes.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", "))),
        ("Kaynak".into(), m.source.as_deref().map(|s| source_tr(s).to_string())),
    ];
    for r in rankings {
        let (l, v) = ranking_row(r);
        rows.push((l, Some(v)));
    }
    if !m.synonyms.is_empty() {
        rows.push(("Diğer adlar".into(), Some(m.synonyms.iter().take(3).cloned().collect::<Vec<_>>().join(", "))));
    }
    rows.into_iter().filter_map(|(l, v)| v.filter(|v| !v.is_empty()).map(|v| (l, v))).collect()
}

/// "6. bölüm · 13 Eki 17:00" (yerel saat; web `toLocaleString("tr", {day, month: "short", hour, minute})`)
fn next_airing_text(n: &NextAiring) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_opt(n.airing_at, 0).single() {
        Some(t) => crate::utils::anime::format_next_episode_at(n.episode, t.naive_local()),
        None => format!("{}. bölüm", n.episode),
    }
}

#[component]
fn DetailSection(#[props(into)] title: String, #[props(default)] extra: Option<Element>, children: Element) -> Element {
    rsx! {
        div { class: "detail-card detail-section",
            div { class: "detail-section-head",
                span { class: "detail-section-title", "{title}" }
                if let Some(x) = extra { {x} }
            }
            {children}
        }
    }
}

#[component]
fn InfoRow(#[props(into)] label: String, children: Element) -> Element {
    rsx! {
        div { class: "detail-row",
            span { class: "detail-row-label", "{label}" }
            span { class: "detail-row-value", {children} }
        }
    }
}

#[component]
fn DetailStat(
    #[props(into)] label: String,
    value: String,
    #[props(default)] icon: Option<IconName>,
    #[props(default, into)] tone: String,
) -> Element {
    rsx! {
        div { class: "detail-stat",
            div { class: "detail-stat-value",
                if let Some(i) = icon { span { class: "detail-stat-icon {tone}", Icon { name: i } } }
                "{value}"
            }
            span { class: "detail-stat-label", "{label}" }
        }
    }
}

/// İlişkili/önerilen anime kartı: arşivdeyse kendi ayrıntı sayfasına, değilse AniList'e gider
#[component]
fn RelatedCard(m: RelatedMedia, #[props(default)] caption: String, local_id: Option<i64>) -> Element {
    let mut nav = use_nav();
    let cover = m.cover();
    let title = m.display_title();
    let meta = m.meta();
    let anilist = format!("https://anilist.co/anime/{}", m.id);
    rsx! {
        div { class: "detail-media", role: "link",
            onclick: move |_| match local_id {
                Some(id) => nav.go(Route::AnimeDetail(id)),
                None => open_external(&anilist),
            },
            div { class: "detail-media-cover",
                if !cover.is_empty() {
                    img { src: "{cover}", alt: "" }
                }
                if local_id.is_some() {
                    span { class: "detail-media-local", "Arşivde" }
                }
            }
            if !caption.is_empty() {
                span { class: "detail-media-caption", "{caption}" }
            }
            span { class: "detail-media-title", "{title}" }
            span { class: "detail-media-meta", "{meta}" }
        }
    }
}

pub const CSS: &str = r#"
.detail-page { flex-grow: 1; min-height: 0; overflow-y: auto; }
.detail-inner { max-width: 1200px; margin: 0 auto; padding: var(--space-4) var(--space-6) 48px; display: flex; flex-direction: column; gap: 20px; }
.detail-back { align-self: flex-start; display: flex; align-items: center; gap: 6px; padding: 6px 10px; border-radius: var(--radius-m); color: var(--text-muted); cursor: pointer; font-size: 14px; font-weight: 600; }
.detail-back:hover { background: var(--surface-2); color: var(--text); }
.detail-card { border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); }
.detail-hero { overflow: hidden; }
.detail-banner { position: relative; height: 220px; overflow: hidden; }
.detail-banner-img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
.detail-banner-fade { position: absolute; left: 0; top: 0; width: 100%; height: 100%; background: linear-gradient(to bottom, rgba(0,0,0,0) 30%, var(--surface-1)); }
.detail-head { position: relative; display: flex; gap: 24px; padding: 0 24px 24px; margin-top: -96px; }
.detail-cover { width: 200px; height: 300px; flex-shrink: 0; border-radius: 12px; overflow: hidden; background: var(--surface-3); box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45); }
.detail-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.detail-cover-skeleton { width: 100%; height: 100%; }
.detail-titles { flex: 1 1 0px; min-width: 0; padding-top: 112px; display: flex; flex-direction: column; }
.detail-name { font-size: 32px; font-weight: 700; line-height: 1.15; color: var(--text); }
.detail-name-skeleton { width: 60%; height: 40px; }
.detail-sub { margin-top: 4px; font-size: 15px; }
.detail-genres { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 12px; }
.detail-genre { height: 24px; display: flex; align-items: center; padding: 0 10px; border-radius: 12px; font-size: 12px; font-weight: 600; background: var(--accent-wash); color: var(--accent-soft); }
.detail-stats { display: flex; gap: 28px; flex-wrap: wrap; margin-top: 20px; }
.detail-stat { min-width: 92px; display: flex; flex-direction: column; }
.detail-stat-value { display: flex; align-items: center; gap: 4px; font-size: 22px; font-weight: 800; color: var(--text); }
.detail-stat-icon { display: flex; }
.detail-stat-icon.warning { color: #F59E0B; }
.detail-stat-icon.danger { color: var(--danger); }
.detail-stat-label { font-size: 11.5px; color: var(--text-muted); }
.detail-progress { height: 4px; border-radius: 2px; background: var(--surface-2); overflow: hidden; }
.detail-progress-bar { width: 35%; height: 100%; background: var(--accent); border-radius: 2px; animation: k-shimmer 0.9s ease-in-out infinite alternate; }
.detail-info { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-radius: 12px; font-size: 13px; color: #60A5FA; background: rgba(96, 165, 250, 0.1); border: 1px solid rgba(96, 165, 250, 0.25); }
.detail-columns { display: flex; gap: 20px; align-items: flex-start; }
.detail-left { width: 320px; flex-shrink: 0; display: flex; flex-direction: column; gap: 20px; }
.detail-right { flex: 1 1 0px; min-width: 0; display: flex; flex-direction: column; gap: 20px; }
.detail-section { padding: 20px; display: flex; flex-direction: column; }
.detail-section-head { display: flex; align-items: center; margin-bottom: 12px; }
.detail-section-title { flex: 1 1 0px; font-weight: 700; font-size: 16px; color: var(--text); }
.detail-row { display: flex; justify-content: space-between; gap: 16px; padding: 6px 0; border-bottom: 1px solid var(--hairline); }
.detail-row-label { font-size: 13px; color: var(--text-muted); flex-shrink: 0; }
.detail-row-value { font-size: 13.5px; font-weight: 600; text-align: right; color: var(--text); min-width: 0; }
.detail-progress-row { display: flex; justify-content: space-between; margin-bottom: 4px; }
.detail-strong { font-size: 13.5px; font-weight: 700; color: var(--text); }
.detail-track { height: 6px; border-radius: 3px; background: var(--surface-3); overflow: hidden; margin-bottom: 12px; }
.detail-track-fill { height: 100%; background: var(--accent); border-radius: 3px; }
.detail-inlist { display: flex; align-items: center; gap: 4px; color: var(--accent-soft); }
.detail-notes { font-size: 13px; white-space: pre-wrap; margin-top: 10px; line-height: 1.5; }
.detail-links { display: flex; gap: 8px; flex-wrap: wrap; }
.detail-link { height: 30px; display: flex; align-items: center; gap: 4px; padding: 0 10px; border-radius: 8px; font-size: 13px; font-weight: 600; color: var(--text); background: var(--surface-2); border: 1px solid var(--hairline); cursor: pointer; }
.detail-link:hover { background: var(--surface-3); }
.detail-link .icon-s { color: var(--text-muted); }
.detail-desc { font-size: 14.5px; line-height: 1.7; color: var(--text); white-space: pre-wrap; }
.detail-desc.clamped { height: 172px; overflow: hidden; }
.detail-more { align-self: flex-start; margin-top: 4px; font-size: 13px; font-weight: 600; color: var(--accent-soft); cursor: pointer; padding: 4px 0; }
.detail-section-head .detail-more { margin-top: 0; }
.detail-foot { font-size: 11px; color: var(--text-faint); margin-top: 8px; }
.detail-trailer { position: relative; width: 100%; aspect-ratio: 16 / 9; border-radius: 12px; overflow: hidden; background: #000; cursor: pointer; }
.detail-trailer img { position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; }
.detail-play { position: absolute; left: 0; top: 0; width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; gap: 8px; color: #fff; font-weight: 700; font-size: 15px; background: rgba(0, 0, 0, 0.35); }
.detail-play .icon { width: 40px; height: 40px; }
.detail-trailer:hover .detail-play { background: rgba(0, 0, 0, 0.2); }
.detail-cards { display: flex; flex-wrap: wrap; gap: 12px; }
.detail-media { width: 124px; display: flex; flex-direction: column; cursor: pointer; }
.detail-media-cover { position: relative; width: 124px; height: 186px; border-radius: 10px; overflow: hidden; background: var(--surface-3); }
.detail-media-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.detail-media:hover .detail-media-cover { box-shadow: 0 0 0 2px var(--accent); }
.detail-media-local { position: absolute; top: 6px; left: 6px; height: 20px; display: flex; align-items: center; padding: 0 7px; border-radius: 10px; font-size: 10.5px; font-weight: 700; background: var(--accent); color: #fff; }
.detail-media-caption { font-size: 11px; color: var(--accent-soft); font-weight: 700; margin-top: 6px; }
.detail-media-title { font-size: 13px; font-weight: 600; line-height: 1.3; margin-top: 4px; color: var(--text); max-height: 34px; overflow: hidden; }
.detail-media-meta { font-size: 11.5px; color: var(--text-muted); }
.detail-chars { display: flex; flex-wrap: wrap; gap: 8px; }
.detail-char { width: 260px; flex-grow: 1; display: flex; align-items: center; gap: 10px; padding: 6px; border-radius: 10px; background: var(--surface-2); min-width: 0; }
.detail-char-img { width: 40px; height: 56px; border-radius: 6px; overflow: hidden; flex-shrink: 0; background: var(--surface-3); }
.detail-char-img img { width: 100%; height: 100%; object-fit: cover; display: block; }
.detail-char-text { display: flex; flex-direction: column; min-width: 0; flex: 1 1 0px; }
.detail-char-name { font-size: 13px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.detail-char-role { font-size: 11.5px; color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.detail-tags { display: flex; gap: 6px; flex-wrap: wrap; }
.detail-tag { height: 24px; display: flex; align-items: center; padding: 0 10px; border-radius: 12px; font-size: 12px; background: var(--surface-2); border: 1px solid var(--hairline); color: var(--text); }
.detail-tag.spoiler { color: var(--danger); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_index_matches_like_web() {
        let catalog = vec![
            Anime { id: 1, name: "Mushishi Zoku Shou".into(), anilist_id: 21939, ..Default::default() },
            Anime { id: 2, name: "Frieren".into(), mal_anime_link: "https://myanimelist.net/anime/52991/x".into(), ..Default::default() },
            Anime { id: 3, name: "Kino no Tabi: The Beautiful World".into(), ..Default::default() },
        ];
        let ix = LocalIndex::new(&catalog);
        let m = |id, mal, romaji: &str| RelatedMedia {
            id,
            id_mal: mal,
            title: crate::anilist_detail::Titles { romaji: Some(romaji.into()), ..Default::default() },
            ..Default::default()
        };
        assert_eq!(ix.find(&m(21939, None, "x")), Some(1));
        assert_eq!(ix.find(&m(5, Some(52991), "x")), Some(2));
        assert_eq!(ix.find(&m(6, None, "Kino no Tabi - The Beautiful World")), Some(3));
        assert_eq!(ix.find(&m(7, None, "Başka")), None);
    }

    #[test]
    fn links_skip_duplicates_and_non_web() {
        let a = Anime { anime_link: "javascript:alert(1)".into(), ..Default::default() };
        let media = MediaDetail {
            site_url: "https://anilist.co/anime/1".into(),
            external_links: vec![
                ExternalLink { site: "Netflix".into(), url: "https://netflix.com/x".into(), kind: "STREAMING".into() },
                ExternalLink { site: "Twitter".into(), url: "https://x.com/y".into(), kind: "SOCIAL".into() },
                ExternalLink { site: "Official Site".into(), url: "https://o".into(), kind: "INFO".into() },
            ],
            ..Default::default()
        };
        let l = detail_links(Some(&a), Some(&media), Some(9));
        assert_eq!(l.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(), vec!["MyAnimeList", "AniList", "Netflix", "Official Site"]);
    }

    #[test]
    fn info_rows_follow_web_order() {
        let m = MediaDetail {
            format: Some("TV".into()),
            status: Some("RELEASING".into()),
            next_airing_episode: Some(NextAiring { episode: 7, airing_at: 0 }),
            season: Some("FALL".into()),
            season_year: Some(2024),
            studios: Nodes { nodes: vec![Named { name: "Madhouse".into() }] },
            synonyms: vec!["A".into(), "B".into(), "C".into(), "D".into()],
            ..Default::default()
        };
        let rows = info_rows(&m, &[]);
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, vec!["Format", "Durum", "Bölüm", "Sıradaki bölüm", "Sezon", "Stüdyo", "Diğer adlar"]);
        assert_eq!(rows[2].1, "6+");
        assert_eq!(rows[4].1, "Sonbahar 2024");
        assert_eq!(rows[6].1, "A, B, C");
    }
}
