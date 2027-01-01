//! Diziler ve filmler (web `Services/ScreenService.ts`): `/series` ve `/movies` aynı biçimde,
//! IMDb araması ve ayrıntıları Worker üzerinden OMDb'den (`/imdb/search`, `/imdb/{tt…}`).
//!
//! - Liste: `q`, `status`, `watch-status` (`NONE` = durum yok), `genre` (tekrarlanır), `ptw=1`,
//!   `mine=1`, `sort`, `order`, `page`, `count` → `{data, pagination: {page, count, total, pages}}`.
//! - `PUT` kullanıcının kendi izleme verisini yazar; admin `name` gönderirse katalog da değişir.
//! - `DELETE /{id}/mine` listeden çıkarır, `DELETE /{id}` (admin) katalogdan siler.

use serde::{Deserialize, Serialize};

use super::ApiClient;
use crate::error::AppError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenKind {
    Series,
    Movie,
}

impl ScreenKind {
    pub fn path(self) -> &'static str {
        match self {
            Self::Series => "/series",
            Self::Movie => "/movies",
        }
    }
    pub fn is_series(self) -> bool {
        self == Self::Series
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Series => "series",
            Self::Movie => "movie",
        }
    }
}

/// Web `KIND_TEXT`
pub struct KindText {
    pub title: &'static str,
    pub one: &'static str,
    pub empty: &'static str,
    pub add: &'static str,
}

pub fn kind_text(kind: ScreenKind) -> KindText {
    match kind {
        ScreenKind::Series => KindText { title: "Diziler", one: "dizi", empty: "Burada henüz dizi yok", add: "Dizi ekle" },
        ScreenKind::Movie => KindText { title: "Filmler", one: "film", empty: "Burada henüz film yok", add: "Film ekle" },
    }
}

/// İzleme durumları (web `WATCH_STATUS_LABEL`, aynı sıra)
pub const WATCH_STATUSES: [(&str, &str); 5] =
    [("WATCHING", "İzliyorum"), ("COMPLETED", "Bitirdim"), ("PAUSED", "Ara verdim"), ("DROPPED", "Bıraktım"), ("PLANNING", "İzleyeceğim")];

pub const SERIES_STATUSES: [(&str, &str); 2] = [("RELEASING", "Devam ediyor"), ("FINISHED", "Bitti")];

pub fn watch_status_label(s: &str) -> Option<&'static str> {
    WATCH_STATUSES.iter().find(|(k, _)| *k == s).map(|(_, v)| *v)
}

/// Web `WATCH_STATUS_COLOR`
pub fn watch_status_color(s: &str) -> &'static str {
    match s {
        "WATCHING" => "var(--info)",
        "COMPLETED" => "var(--success)",
        "PAUSED" => "var(--warning)",
        "DROPPED" => "var(--danger)",
        _ => "var(--accent-soft)",
    }
}

pub fn series_status_label(s: &str) -> Option<&'static str> {
    SERIES_STATUSES.iter().find(|(k, _)| *k == s).map(|(_, v)| *v)
}

/// "3/10", toplam bilinmiyorsa "3/?"
pub fn progress_text(watched: i64, total: i64) -> String {
    if total > 0 { format!("{watched}/{total}") } else { format!("{watched}/?") }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScreenTitle {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub original_name: String,
    pub year: String,
    pub status: String,
    pub total_seasons: i64,
    pub total_episodes: i64,
    pub runtime: String,
    pub genres: Vec<String>,
    pub director: String,
    pub actors: String,
    pub plot: String,
    pub cover: String,
    pub imdb_id: String,
    pub imdb_rating: f64,
    pub imdb_link: String,
    pub synced_at: String,
    pub score: f64,
    pub watch_status: String,
    pub episodes_watched: i64,
    pub plan_to_watch: bool,
    pub notes: String,
    pub started_at: String,
    pub finished_at: String,
    pub in_my_list: bool,
}

impl ScreenTitle {
    /// Kartın alt satırı: dizide bölüm ilerlemesi, filmde yıl ve süre (web `subline`)
    pub fn subline(&self, kind: ScreenKind) -> String {
        let parts: Vec<String> = if kind.is_series() {
            vec![format!("{} bölüm", progress_text(self.episodes_watched, self.total_episodes)), self.year.clone()]
        } else {
            vec![self.year.clone(), self.runtime.clone()]
        };
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    pub fn progress(&self) -> f64 {
        if self.total_episodes > 0 { (self.episodes_watched as f64 / self.total_episodes as f64).min(1.0) } else { 0.0 }
    }
}

/// Kaydetme gövdesi. `catalog` yoksa yalnızca kullanıcı alanları gönderilir (web: yönetici olmayan
/// düzenlemede katalog anahtarları silinir).
pub fn save_body(t: &ScreenTitle, include_catalog: bool) -> serde_json::Value {
    let mut v = serde_json::json!({
        "score": t.score,
        "watchStatus": t.watch_status,
        "episodesWatched": t.episodes_watched,
        "planToWatch": t.plan_to_watch,
        "notes": t.notes,
        "startedAt": t.started_at,
        "finishedAt": t.finished_at,
    });
    if include_catalog {
        let m = v.as_object_mut().expect("nesne");
        for (k, val) in [
            ("name", serde_json::json!(t.name)),
            ("originalName", serde_json::json!(t.original_name)),
            ("year", serde_json::json!(t.year)),
            ("status", serde_json::json!(t.status)),
            ("totalSeasons", serde_json::json!(t.total_seasons)),
            ("totalEpisodes", serde_json::json!(t.total_episodes)),
            ("runtime", serde_json::json!(t.runtime)),
            ("genres", serde_json::json!(t.genres)),
            ("director", serde_json::json!(t.director)),
            ("actors", serde_json::json!(t.actors)),
            ("plot", serde_json::json!(t.plot)),
            ("cover", serde_json::json!(t.cover)),
            ("imdbId", serde_json::json!(t.imdb_id)),
            ("imdbRating", serde_json::json!(t.imdb_rating)),
        ] {
            m.insert(k.into(), val);
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenQuery {
    pub q: String,
    pub status: String,
    pub watch_status: String,
    pub genres: Vec<String>,
    pub ptw: bool,
    pub mine: bool,
    pub sort: String,
    pub desc: bool,
    pub page: usize,
    pub count: usize,
}

impl Default for ScreenQuery {
    fn default() -> Self {
        Self {
            q: String::new(),
            status: String::new(),
            watch_status: String::new(),
            genres: Vec::new(),
            ptw: false,
            mine: false,
            sort: "name".into(),
            desc: false,
            page: 1,
            count: 48,
        }
    }
}

impl ScreenQuery {
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut p = Vec::new();
        if !self.q.trim().is_empty() {
            p.push(("q", self.q.trim().to_string()));
        }
        if !self.status.is_empty() {
            p.push(("status", self.status.clone()));
        }
        if !self.watch_status.is_empty() {
            p.push(("watch-status", self.watch_status.clone()));
        }
        for g in &self.genres {
            p.push(("genre", g.clone()));
        }
        if self.ptw {
            p.push(("ptw", "1".into()));
        }
        if self.mine {
            p.push(("mine", "1".into()));
        }
        p.push(("sort", self.sort.clone()));
        p.push(("order", if self.desc { "desc" } else { "asc" }.into()));
        p.push(("page", self.page.to_string()));
        p.push(("count", self.count.to_string()));
        p
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ScreenPagination {
    pub page: usize,
    pub count: usize,
    pub total: usize,
    pub pages: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ScreenPage {
    pub data: Vec<ScreenTitle>,
    pub pagination: ScreenPagination,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ImdbHit {
    pub imdb_id: String,
    pub name: String,
    pub year: String,
    pub cover: String,
    pub kind: String,
}

impl ApiClient {
    pub async fn screen_list(&self, kind: ScreenKind, q: &ScreenQuery) -> Result<ScreenPage, AppError> {
        self.get(kind.path(), &q.params()).await
    }
    pub async fn screen_get(&self, kind: ScreenKind, id: i64) -> Result<ScreenTitle, AppError> {
        self.get(&format!("{}/{id}", kind.path()), &[]).await
    }
    pub async fn screen_genres(&self, kind: ScreenKind) -> Result<Vec<String>, AppError> {
        self.get(&format!("{}/genres", kind.path()), &[]).await
    }
    pub async fn screen_create(&self, kind: ScreenKind, body: &serde_json::Value) -> Result<ScreenTitle, AppError> {
        self.post(kind.path(), body).await
    }
    pub async fn screen_update(&self, kind: ScreenKind, id: i64, body: &serde_json::Value) -> Result<ScreenTitle, AppError> {
        self.put(&format!("{}/{id}", kind.path()), body).await
    }
    pub async fn screen_remove_mine(&self, kind: ScreenKind, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("{}/{id}/mine", kind.path()), &[]).await?;
        Ok(())
    }
    pub async fn screen_remove(&self, kind: ScreenKind, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("{}/{id}", kind.path()), &[]).await?;
        Ok(())
    }
    pub async fn imdb_search(&self, kind: ScreenKind, q: &str) -> Result<Vec<ImdbHit>, AppError> {
        self.get("/imdb/search", &[("q", q.to_string()), ("type", kind.as_str().to_string())]).await
    }
    /// IMDb ayrıntıları katalog alanlarına çevrilmiş olarak
    pub async fn imdb_details(&self, imdb_id: &str) -> Result<ScreenTitle, AppError> {
        self.get(&format!("/imdb/{imdb_id}"), &[]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_params_match_web() {
        let q = ScreenQuery {
            q: " lost ".into(),
            watch_status: "NONE".into(),
            genres: vec!["Drama".into(), "Crime".into()],
            ptw: true,
            ..Default::default()
        };
        let p = q.params();
        assert!(p.contains(&("q", "lost".into())));
        assert!(p.contains(&("watch-status", "NONE".into())));
        assert_eq!(p.iter().filter(|(k, _)| *k == "genre").count(), 2);
        assert!(p.contains(&("ptw", "1".into())));
        assert!(!p.iter().any(|(k, _)| *k == "mine"));
        assert!(p.contains(&("count", "48".into())));
    }

    #[test]
    fn sublines_and_progress() {
        let t = ScreenTitle {
            episodes_watched: 3,
            total_episodes: 0,
            year: "2008–2013".into(),
            runtime: "45 min".into(),
            ..Default::default()
        };
        assert_eq!(t.subline(ScreenKind::Series), "3/? bölüm · 2008–2013");
        assert_eq!(t.subline(ScreenKind::Movie), "2008–2013 · 45 min");
        assert_eq!(t.progress(), 0.0);
        assert_eq!(progress_text(5, 10), "5/10");
    }

    #[test]
    fn save_body_omits_catalog_for_users() {
        let t = ScreenTitle { name: "X".into(), score: 8.5, genres: vec!["Drama".into()], ..Default::default() };
        let user = save_body(&t, false);
        assert!(user.get("name").is_none());
        assert_eq!(user["score"], 8.5);
        let admin = save_body(&t, true);
        assert_eq!(admin["name"], "X");
        assert_eq!(admin["genres"][0], "Drama");
    }
}
