//! Anime kayıtlarının ekranda nasıl gösterileceği. Web'deki karşılıklarıyla birebir aynı kurallar:
//! - `CustomTableRowV2.tsx` (tablo hücreleri: puan halkası rengi, ilerleme, durum, format)
//! - `AnimeDetailModal.tsx` (`getStatusInfo`, `ANIME_STATUS_TR`, `formatNextEpisode`)
//! - `WatchDates.tsx` (`formatWatchDate`), `GenreChip.tsx` (tür rengi ve tekilleştirme)
//!
//! Kurallar burada saf fonksiyon olarak durur ki testlerle web'e karşı korunabilsin.

use chrono::{DateTime, Local, NaiveDate};

use super::genres::genre_label;
use crate::models::Anime;

/// Puan halkası ve sayısının rengi (web `colorSetter`, 0–100)
pub fn score_color(score: f64) -> &'static str {
    match score {
        s if s < 10.0 => "#FF0000",
        s if s < 20.0 => "#FF1900",
        s if s < 30.0 => "#FF3200",
        s if s < 40.0 => "#FF4C00",
        s if s < 50.0 => "#FF6500",
        s if s < 60.0 => "#FF7F00",
        s if s < 70.0 => "#FF9800",
        s if s < 80.0 => "#FFB200",
        s if s < 90.0 => "#FFDF00",
        s if s < 100.0 => "#00FF00",
        _ => "#00B0F0",
    }
}

/// Tablodaki "İlerleme" hücresi (web `episode` sütunu)
#[derive(Debug, Clone, PartialEq)]
pub enum EpisodeCell {
    /// İzlenecekler listesinde ve hiç bölüm izlenmemiş: "Plan To Watch"
    PlanToWatch,
    /// Bölüm sayısı biliniyor ve hepsi izlenmiş: "Completed"
    Completed,
    /// "izlenen / toplam" ve (toplam biliniyorsa) ilerleme çubuğu, yüzde 0–100
    Progress { watched: i64, total: i64, percent: f64 },
}

pub fn episode_cell(a: &Anime) -> EpisodeCell {
    let watched = a.watch_status;
    let total = a.total_episodes.max(0);
    if a.plan_to_watch && watched == 0 {
        EpisodeCell::PlanToWatch
    } else if total > 0 && watched == total {
        EpisodeCell::Completed
    } else {
        let percent = if total > 0 { watched as f64 / total as f64 * 100.0 } else { 0.0 };
        EpisodeCell::Progress { watched, total, percent: percent.clamp(0.0, 100.0) }
    }
}

/// "İzleme durumu" etiketi ve rengi (web `getStatusInfo`)
pub fn status_info(a: &Anime) -> (String, &'static str) {
    let w = a.watch_status;
    let total = a.total_episodes;
    if a.plan_to_watch {
        ("İzlenecek".into(), "#F59E0B")
    } else if w > 0 && total > 0 && w >= total {
        ("Tamamlandı".into(), "#22C55E")
    } else if w > 0 {
        (format!("{w}. bölümde"), "#60A5FA")
    } else {
        ("Başlanmadı".into(), "#8A93A6")
    }
}

/// Yayın durumunun Türkçesi (web `ANIME_STATUS_TR`); bilinmeyen değer olduğu gibi döner
pub fn anime_status_tr(status: &str) -> &str {
    match status {
        "Finished" => "Bitti",
        "Currently Airing" => "Yayında",
        "Not yet aired" => "Yayınlanmadı",
        "Unknown" => "Bilinmiyor",
        other => other,
    }
}

/// Eski kayıtlarda "ne zaman izlendiği bilinmiyor" anlamına gelen tarih (web `OLD_RECORD_DATE`)
pub const OLD_RECORD_DATE: &str = "2000-01-01";

/// "Başladım/Bitirdim" tarihi: "DD.MM.YYYY", eski kayıt "Bilinmiyor", boş ya da geçersizse "—"
pub fn format_watch_date(v: &str) -> String {
    if v.is_empty() {
        return "—".into();
    }
    if v == OLD_RECORD_DATE {
        return "Bilinmiyor".into();
    }
    let day = v.get(..10).unwrap_or(v);
    match NaiveDate::parse_from_str(day, "%Y-%m-%d") {
        Ok(d) => d.format("%d.%m.%Y").to_string(),
        Err(_) => "—".into(),
    }
}

const MONTHS_TR: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];

/// "6. bölüm · 13 Eki 17:00" (kullanıcının yerel saatiyle); bilinmiyorsa `None` (web `formatNextEpisode`)
pub fn format_next_episode(a: &Anime) -> Option<String> {
    if a.next_episode == 0 || a.next_episode_at.is_empty() {
        return None;
    }
    let at = DateTime::parse_from_rfc3339(&a.next_episode_at).ok()?.with_timezone(&Local);
    Some(format_next_episode_at(a.next_episode, at.naive_local()))
}

pub fn format_next_episode_at(episode: i64, at: chrono::NaiveDateTime) -> String {
    use chrono::{Datelike, Timelike};
    let month = MONTHS_TR[at.month0() as usize];
    format!("{episode}. bölüm · {} {month} {:02}:{:02}", at.day(), at.hour(), at.minute())
}

const MONTHS_LONG_TR: [&str; 12] =
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/// "2027" → "2027", "2027-01" → "Ocak 2027", "2027-01-10…" → "10 Ocak 2027" (web waitlist `formatDate`)
pub fn format_fuzzy_date(value: &str) -> String {
    let day = value.get(..10).unwrap_or(value);
    let mut parts = day.split('-').map(|p| p.parse::<u32>().unwrap_or(0));
    let y = parts.next().unwrap_or(0);
    let m = parts.next().unwrap_or(0);
    let d = parts.next().unwrap_or(0);
    if value.is_empty() || y == 0 {
        return String::new();
    }
    match (m, d) {
        (1..=12, 0) => format!("{} {y}", MONTHS_LONG_TR[m as usize - 1]),
        (1..=12, d) => format!("{d} {} {y}", MONTHS_LONG_TR[m as usize - 1]),
        _ => y.to_string(),
    }
}

/// Waitlist satırındaki zaman bilgisi (web `whenText`)
pub fn wait_when_text(a: &Anime) -> String {
    if !a.next_episode_at.is_empty() {
        let ep = if a.next_episode > 0 { format!("{}. bölüm · ", a.next_episode) } else { String::new() };
        return format!("{ep}{}", format_fuzzy_date(&a.next_episode_at));
    }
    if !a.start_date.is_empty() {
        return format!("Başlangıç: {}", format_fuzzy_date(&a.start_date));
    }
    "Tarih belli değil".into()
}

/// Tür çiplerinin renkleri (web `GenreChip` HUES)
const HUES: [&str; 10] = ["#A78BFA", "#60A5FA", "#34D399", "#FBBF24", "#F472B6", "#F87171", "#22D3EE", "#FB923C", "#A3E635", "#C084FC"];

/// Türkçe etiketten sabit renk: web'deki `hash * 31 + charCode` (UTF-16, 32 bit) ile aynı sonuç
pub fn genre_hue(label: &str) -> &'static str {
    let hash = label.encode_utf16().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32));
    HUES[(hash % HUES.len() as u32) as usize]
}

/// Virgülle ayrılmış türler: Türkçe etikete göre tekilleştirilmiş (ham ad, Türkçe ad) listesi
pub fn genre_list(genres: &str) -> Vec<(String, String)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for g in genres.split(',').map(str::trim).filter(|g| !g.is_empty()) {
        let label = genre_label(g).to_string();
        if seen.contains(&label) {
            continue;
        }
        seen.push(label.clone());
        out.push((g.to_string(), label));
    }
    out
}

/// `#RRGGBB` rengini verilen opaklıkla `rgba(...)` yapar (web'deki MUI `alpha`)
pub fn alpha(hex: &str, a: f64) -> String {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    format!("rgba({}, {}, {}, {a})", p(0), p(2), p(4))
}

/// http(s) olmayan bağlantılar (boş, `javascript:` vb.) gösterilmez (web'deki `/^https?:\/\//`)
pub fn is_web_link(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anime(watched: i64, total: i64, plan: bool) -> Anime {
        Anime { watch_status: watched, total_episodes: total, plan_to_watch: plan, ..Default::default() }
    }

    #[test]
    fn score_colors_match_web_scale() {
        assert_eq!(score_color(0.0), "#FF0000");
        assert_eq!(score_color(9.0), "#FF0000");
        assert_eq!(score_color(10.0), "#FF1900");
        assert_eq!(score_color(75.0), "#FFB200");
        assert_eq!(score_color(99.0), "#00FF00");
        assert_eq!(score_color(100.0), "#00B0F0");
    }

    #[test]
    fn episode_cells() {
        assert_eq!(episode_cell(&anime(0, 12, true)), EpisodeCell::PlanToWatch);
        assert_eq!(episode_cell(&anime(12, 12, false)), EpisodeCell::Completed);
        // İzlenecekte ama izlemeye başlanmış: ilerleme gösterilir
        assert_eq!(episode_cell(&anime(3, 12, true)), EpisodeCell::Progress { watched: 3, total: 12, percent: 25.0 });
        // Bölüm sayısı bilinmiyor: çubuk yok
        assert_eq!(episode_cell(&anime(5, 0, false)), EpisodeCell::Progress { watched: 5, total: 0, percent: 0.0 });
    }

    #[test]
    fn waitlist_dates_like_web() {
        assert_eq!(format_fuzzy_date("2027"), "2027");
        assert_eq!(format_fuzzy_date("2027-01"), "Ocak 2027");
        assert_eq!(format_fuzzy_date("2027-01-10"), "10 Ocak 2027");
        assert_eq!(format_fuzzy_date("2026-12-20T15:00:00.000Z"), "20 Aralık 2026");
        let mut a = Anime::default();
        assert_eq!(wait_when_text(&a), "Tarih belli değil");
        a.start_date = "2027-04".into();
        assert_eq!(wait_when_text(&a), "Başlangıç: Nisan 2027");
        a.next_episode_at = "2027-04-05T10:00:00Z".into();
        a.next_episode = 1;
        assert_eq!(wait_when_text(&a), "1. bölüm · 5 Nisan 2027");
    }

    #[test]
    fn status_labels() {
        assert_eq!(status_info(&anime(0, 12, true)).0, "İzlenecek");
        assert_eq!(status_info(&anime(12, 12, false)).0, "Tamamlandı");
        assert_eq!(status_info(&anime(4, 12, false)).0, "4. bölümde");
        assert_eq!(status_info(&anime(0, 12, false)).0, "Başlanmadı");
        assert_eq!(anime_status_tr("Currently Airing"), "Yayında");
        assert_eq!(anime_status_tr("Hiatus"), "Hiatus");
    }

    #[test]
    fn watch_dates() {
        assert_eq!(format_watch_date(""), "—");
        assert_eq!(format_watch_date("2000-01-01"), "Bilinmiyor");
        assert_eq!(format_watch_date("2024-01-03"), "03.01.2024");
        assert_eq!(format_watch_date("2024-01-03T10:00:00Z"), "03.01.2024");
        assert_eq!(format_watch_date("bozuk"), "—");
    }

    #[test]
    fn next_episode_text() {
        let at = NaiveDate::from_ymd_opt(2026, 10, 13).unwrap().and_hms_opt(17, 0, 0).unwrap();
        assert_eq!(format_next_episode_at(6, at), "6. bölüm · 13 Eki 17:00");
        assert_eq!(format_next_episode(&Anime::default()), None);
        let a = Anime { next_episode: 3, next_episode_at: "bozuk".into(), ..Default::default() };
        assert_eq!(format_next_episode(&a), None);
    }

    #[test]
    fn genre_hue_matches_web_hash() {
        // Web'de: "Aksiyon" → hash % 10; aynı formül JS'te elle hesaplandı
        let js = |s: &str| s.encode_utf16().fold(0u64, |h, c| (h * 31 + c as u64) % (1 << 32));
        for label in ["Aksiyon", "Günlük Yaşam", "Doğaüstü", "Bilim Kurgu"] {
            assert_eq!(genre_hue(label), HUES[(js(label) % 10) as usize]);
        }
    }

    #[test]
    fn genres_are_translated_and_deduplicated() {
        // "Slice of Life" ve "Iyashikei" ikisi de "Günlük Yaşam": tek çip
        let g = genre_list("Action, Slice of Life, Iyashikei, , Bilinmeyen");
        let labels: Vec<&str> = g.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(labels, ["Aksiyon", "Günlük Yaşam", "Bilinmeyen"]);
    }

    #[test]
    fn helpers() {
        assert_eq!(alpha("#22D3EE", 0.12), "rgba(34, 211, 238, 0.12)");
        assert!(is_web_link("https://myanimelist.net/anime/1"));
        assert!(!is_web_link("javascript:alert(1)"));
        assert!(!is_web_link(""));
    }
}
