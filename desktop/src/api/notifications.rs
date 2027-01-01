//! Kiroku içi bildirimler (web `lib/push.ts` → `GET /notifications`, `POST /notifications/read`).

use serde::Deserialize;

use super::ApiClient;
use crate::error::AppError;
use crate::router::Route;

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppNotification {
    pub id: i64,
    pub anime_id: Option<i64>,
    pub title: String,
    pub body: String,
    pub url: String,
    pub read: bool,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(default)]
pub struct NotificationList {
    pub unread: i64,
    pub items: Vec<AppNotification>,
}

/// Bildirimin web adresini uygulama içi sayfaya çevirir ("…/anime/detail?id=5" → anime ayrıntısı).
/// Tanınmayan adresler `None` döner (tıklanınca bir şey olmaz, web'deki gibi).
pub fn route_for_url(url: &str) -> Option<Route> {
    if url.trim().is_empty() {
        return None;
    }
    // Kök adresi at: yalnızca yol ve sorgu kalsın
    let rest = url.split_once("://").map(|(_, r)| r.find('/').map(|i| &r[i..]).unwrap_or("/")).unwrap_or(url);
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    let id = || query.split('&').find_map(|kv| kv.strip_prefix("id=")).and_then(|v| v.parse::<i64>().ok());
    Some(match path {
        "" => Route::Home,
        "/anime" => Route::Anime,
        "/anime/detail" => Route::AnimeDetail(id()?),
        "/watchlist" => Route::Watchlist,
        "/waitlist" => Route::Waitlist,
        "/readlist" => Route::Readlist,
        "/manga" => Route::Manga,
        "/manga/detail" => Route::MangaDetail(id()?),
        "/series" => Route::Series,
        "/series/detail" => Route::SeriesDetail(id()?),
        "/movies" => Route::Movies,
        "/movies/detail" => Route::MovieDetail(id()?),
        "/book" => Route::Books,
        "/book/detail" => Route::BookDetail(id()?),
        "/library" => Route::Library,
        "/profile" => Route::Account,
        _ => return None,
    })
}

/// Web `ago`: "N dk önce", "N sa önce", "N gün önce"
pub fn ago(created_at: &str, now: chrono::DateTime<chrono::Utc>) -> String {
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(created_at) else { return String::new() };
    let mins = ((now - t.with_timezone(&chrono::Utc)).num_seconds() as f64 / 60.0).round().max(0.0) as i64;
    if mins < 60 {
        return format!("{} dk önce", mins.max(1));
    }
    let hours = (mins as f64 / 60.0).round() as i64;
    if hours < 24 { format!("{hours} sa önce") } else { format!("{} gün önce", (hours as f64 / 24.0).round() as i64) }
}

impl ApiClient {
    pub async fn notifications(&self) -> Result<NotificationList, AppError> {
        self.get("/notifications", &[]).await
    }
    /// Hepsini okundu yapar
    pub async fn notifications_read(&self) -> Result<(), AppError> {
        let _: serde_json::Value = self.post("/notifications/read", &serde_json::json!({})).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_map_to_routes() {
        assert_eq!(route_for_url("https://kiroku.app/anime/detail?id=42"), Some(Route::AnimeDetail(42)));
        assert_eq!(route_for_url("https://kiroku.app/"), Some(Route::Home));
        assert_eq!(route_for_url("https://kiroku.app"), Some(Route::Home));
        assert_eq!(route_for_url("http://127.0.0.1:3000/profile"), Some(Route::Account));
        assert_eq!(route_for_url("/watchlist"), Some(Route::Watchlist));
        assert_eq!(route_for_url("/manga/detail?x=1&id=7"), Some(Route::MangaDetail(7)));
        assert_eq!(route_for_url("/anime/detail"), None);
        assert_eq!(route_for_url("https://elsewhere.example/salon"), None);
        assert_eq!(route_for_url(""), None);
    }

    #[test]
    fn ago_matches_web() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-16T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        assert_eq!(ago("2026-12-16T11:59:50.000Z", now), "1 dk önce");
        assert_eq!(ago("2026-12-16T11:15:00.000Z", now), "45 dk önce");
        assert_eq!(ago("2026-12-16T07:00:00.000Z", now), "5 sa önce");
        assert_eq!(ago("2026-12-13T12:00:00.000Z", now), "3 gün önce");
        assert_eq!(ago("bozuk", now), "");
    }

    #[test]
    fn list_parses_worker_shape() {
        let l: NotificationList = serde_json::from_str(
            r#"{"unread":1,"items":[{"id":3,"animeId":9,"title":"Frieren","body":"12. bölüm yayınlandı","url":"https://k/anime/detail?id=9","read":false,"createdAt":"2026-12-16T10:00:00.000Z"}]}"#,
        )
        .unwrap();
        assert_eq!(l.unread, 1);
        assert_eq!(l.items[0].anime_id, Some(9));
        assert!(!l.items[0].read);
    }
}
