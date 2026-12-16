//! Tabloda satır açılınca görünen özet paneli: web `AnimeDetailPanel.tsx` ile aynı içerik.
//! İngilizce ad, durum/format/yayın çipleri, Puanım · MAL · Seri · Bölüm · Sıradaki bölüm ·
//! Başladım · Bitirdim, ilerleme çubuğu, tüm türler, notlar, "Detay sayfası" ve dış bağlantılar.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use super::table::GenreChips;
use crate::models::Anime;
use crate::utils::anime::{alpha, anime_status_tr, format_next_episode, format_watch_date, is_web_link, status_info};
use crate::utils::text::tr_upper;

#[component]
fn Pill(color: String, children: Element) -> Element {
    let style = format!("color: {color}; background: {}; border-color: {};", alpha(&color, 0.12), alpha(&color, 0.25));
    rsx! { span { class: "pill", style: "{style}", {children} } }
}

#[component]
fn Stat(#[props(into)] label: String, children: Element) -> Element {
    rsx! {
        div { class: "panel-stat",
            span { class: "panel-stat-label", "{tr_upper(&label)}" }
            div { class: "panel-stat-value", {children} }
        }
    }
}

/// Dış bağlantıyı sistem tarayıcısında açar (yalnızca http/https)
pub fn open_external(url: &str) {
    if !is_web_link(url) {
        return;
    }
    if let Err(err) = webbrowser::open(url) {
        tracing::warn!(%err, "bağlantı tarayıcıda açılamadı");
    }
}

#[component]
pub fn AnimeDetailPanel(
    anime: Anime,
    cover_origin: String,
    /// "Detay sayfası"; verilmezse düğme gösterilmez (ör. zaten ayrıntı modalındayken)
    #[props(default)]
    on_open: Option<EventHandler<i64>>,
    on_genre: EventHandler<String>,
) -> Element {
    let a = anime;
    let cover = if a.cover.is_empty() { String::new() } else { a.cover_url(&cover_origin) };
    let (status_label, status_color) = status_info(&a);
    let watched = a.watch_status;
    let total = a.total_episodes;
    let progress = if total > 0 { (watched as f64 / total as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 };
    let links: Vec<(&'static str, String)> = [("İzleme linki", a.anime_link.clone()), ("MyAnimeList", a.mal_anime_link.clone())]
        .into_iter()
        .filter(|(_, u)| is_web_link(u))
        .collect();
    let next = format_next_episode(&a);
    let id = a.id;
    let score_text = if a.score > 0.0 { format!("{} / 100", a.score) } else { "Puanlanmadı".to_string() };
    let mal_text = if a.mal_score > 0.0 { format!("{:.2}", a.mal_score) } else { "—".to_string() };

    rsx! {
        div { class: "anime-panel", id: "panel-{id}",
            div { class: "panel-cover",
                if !cover.is_empty() { img { src: "{cover}", alt: "", width: "110px", height: "165px" } }
            }
            div { class: "panel-body",
                if !a.english_name.is_empty() && a.english_name != a.name {
                    div { class: "panel-english",
                        span { class: "panel-english-tag", "İNGİLİZCE" }
                        span { "{a.english_name}" }
                    }
                }
                div { class: "row gap-2 wrap",
                    Pill { color: status_color, "{status_label}" }
                    Pill { color: if a.is_movie { "#34D399" } else { "#F472B6" }, if a.is_movie { "Film" } else { "TV" } }
                    if !a.anime_status.is_empty() {
                        Pill { color: "#8A93A6", "{anime_status_tr(&a.anime_status)}" }
                    }
                }
                div { class: "panel-stats",
                    Stat { label: "Puanım",
                        span { class: "row gap-1 panel-score", Icon { name: IconName::StarFilled, class: "icon-s star".to_string() } "{score_text}" }
                    }
                    Stat { label: "MAL", "{mal_text}" }
                    Stat { label: "Seri", if a.series_name.is_empty() { "—" } else { "{a.series_name}" } }
                    Stat { label: "Bölüm", if total > 0 { "{total}" } else { "?" } }
                    if let Some(n) = next { Stat { label: "Sıradaki bölüm", "{n}" } }
                    Stat { label: "Başladım", "{format_watch_date(&a.started_at)}" }
                    Stat { label: "Bitirdim", "{format_watch_date(&a.finished_at)}" }
                }
                if total > 0 {
                    div { class: "panel-progress",
                        div { class: "row panel-progress-head",
                            span { class: "panel-progress-label", "İlerleme" }
                            span { class: "panel-progress-value", "{watched} / {total} bölüm" }
                        }
                        div { class: "panel-bar",
                            div { class: if progress >= 100.0 { "panel-bar-fill done" } else { "panel-bar-fill" }, width: "{progress}%" }
                        }
                    }
                }
                if !a.genre.trim().is_empty() {
                    GenreChips { genres: a.genre.clone(), max: 12, align_start: true, on_genre }
                }
                if !a.notes.is_empty() {
                    div { class: "panel-notes", "{a.notes}" }
                }
                div { class: "row gap-2 wrap",
                    if let Some(on_open) = on_open {
                        div { class: "panel-link primary", role: "button", id: "panel-open-{id}", onclick: move |e: MouseEvent| { e.stop_propagation(); on_open.call(id) }, "Detay sayfası" }
                    }
                    for (label, url) in links {
                        div {
                            key: "{label}",
                            class: "panel-link",
                            role: "link",
                            title: "{url}",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); open_external(&url) },
                            "{label}"
                            Icon { name: IconName::External, class: "icon-xs muted".to_string() }
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.anime-panel {
  display: flex; gap: 20px; padding: 16px; border-radius: 10px; text-align: left;
  border: 1px solid rgba(255, 255, 255, 0.06); background: rgba(255, 255, 255, 0.02);
  background-image: radial-gradient(80% 120% at 0% 0%, rgba(139, 124, 246, 0.16) 0%, transparent 60%);
}
.panel-cover { flex-shrink: 0; width: 110px; height: 165px; border-radius: 8px; overflow: hidden; background: var(--surface-2); box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45); }
.panel-cover img { display: block; width: 110px; height: 165px; object-fit: cover; }
.panel-body { flex-grow: 1; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
.panel-english { display: flex; align-items: baseline; gap: 8px; font-size: 13.5px; color: var(--text-muted); margin-bottom: -6px; }
.panel-english-tag { font-size: 10.5px; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.6px; }
.pill { display: inline-flex; align-items: center; gap: 4px; height: 24px; padding: 0 8px; border-radius: 6px; border: 1px solid transparent; font-size: 11.5px; font-weight: 600; white-space: nowrap; }
.panel-stats { display: flex; flex-wrap: wrap; gap: 16px; }
.panel-stat { flex: 1 1 0px; min-width: 140px; max-width: 25%; }
.panel-stat-label { display: block; font-size: 10.5px; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.6px; margin-bottom: 2px; }
.panel-stat-value { font-size: 14px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.panel-score { align-items: center; }
.star { color: #FBBF24; }
.panel-progress { max-width: 520px; }
.panel-progress-head { justify-content: space-between; margin-bottom: 4px; }
.panel-progress-label { font-size: 11.5px; color: var(--text-muted); }
.panel-progress-value { font-size: 11.5px; color: var(--text); font-weight: 600; }
.panel-bar { height: 5px; border-radius: 3px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
.panel-bar-fill { height: 5px; border-radius: 3px; background: linear-gradient(90deg, var(--accent), #60A5FA); transition: width 400ms ease-out; }
.panel-bar-fill.done { background: #22C55E; }
.panel-notes { font-size: 13px; color: var(--text-muted); line-height: 1.55; white-space: pre-wrap; max-width: 760px; }
.panel-link { display: inline-flex; align-items: center; gap: 4px; height: 28px; padding: 0 10px; border-radius: 7px; font-size: 12.5px; font-weight: 600; color: var(--text); background: rgba(255, 255, 255, 0.05); border: 1px solid rgba(255, 255, 255, 0.08); cursor: pointer; }
.panel-link:hover { background: rgba(255, 255, 255, 0.09); }
.panel-link.primary { height: 30px; color: var(--on-accent); background: var(--accent); border-color: var(--accent); }
.panel-link.primary:hover { background: var(--accent-soft); }
"#;
