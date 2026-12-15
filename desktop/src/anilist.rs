//! AniList GraphQL istemcisinin prototip parçası.
//!
//! Kiroku'da AniList istekleri Worker'dan değil istemciden yapılır (AniList Cloudflare Workers
//! çıkış IP'lerini engelliyor; frontend/src/Services/anilist.ts). Masaüstü uygulaması da aynı
//! şekilde doğrudan AniList'e gider. Prototipte yalnızca gerçek HTTPS kapak görsellerinin Blitz
//! tarafından yüklenip çizildiğini doğrulamak için "trend" listesi çekilir.

use serde::Deserialize;

use crate::models::{MediaItem, WatchState};

const ANILIST: &str = "https://graphql.anilist.co";

const TRENDING_QUERY: &str = r#"
query ($perPage: Int) {
  Page(page: 1, perPage: $perPage) {
    media(type: ANIME, sort: TRENDING_DESC) {
      id
      title { romaji english }
      format
      episodes
      seasonYear
      averageScore
      genres
      coverImage { large }
    }
  }
}"#;

#[derive(Debug, thiserror::Error)]
pub enum AniListError {
    #[error("AniList'e bağlanılamadı: {0}")]
    Network(String),
    #[error("AniList istek sınırı aşıldı, {0} sn sonra tekrar dene")]
    RateLimited(u64),
    #[error("AniList hatası ({0})")]
    Status(u16),
    #[error("AniList yanıtı okunamadı: {0}")]
    Decode(String),
}

#[derive(Deserialize)]
struct Envelope {
    data: Option<PageData>,
}
#[derive(Deserialize)]
struct PageData {
    #[serde(rename = "Page")]
    page: Page,
}
#[derive(Deserialize)]
struct Page {
    media: Vec<Media>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    id: i64,
    title: Title,
    format: Option<String>,
    episodes: Option<i64>,
    season_year: Option<i64>,
    average_score: Option<i64>,
    #[serde(default)]
    genres: Vec<String>,
    cover_image: Option<Cover>,
}
#[derive(Deserialize)]
struct Title {
    romaji: Option<String>,
    english: Option<String>,
}
#[derive(Deserialize)]
struct Cover {
    large: Option<String>,
}

/// AniList'in trend listesini prototip kartlarına çevirir.
pub async fn fetch_trending(per_page: u32) -> Result<Vec<MediaItem>, AniListError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AniListError::Network(e.to_string()))?;
    let res = client
        .post(ANILIST)
        .json(&serde_json::json!({ "query": TRENDING_QUERY, "variables": { "perPage": per_page } }))
        .send()
        .await
        .map_err(|e| AniListError::Network(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry = res
            .headers()
            .get("Retry-After")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(60);
        return Err(AniListError::RateLimited(retry));
    }
    if !status.is_success() {
        return Err(AniListError::Status(status.as_u16()));
    }
    let body: Envelope = res.json().await.map_err(|e| AniListError::Decode(e.to_string()))?;
    let media = body.data.ok_or_else(|| AniListError::Decode("data alanı yok".into()))?.page.media;
    Ok(media.into_iter().map(to_item).collect())
}

fn to_item(m: Media) -> MediaItem {
    let title = m.title.romaji.clone().or(m.title.english.clone()).unwrap_or_default();
    MediaItem {
        id: m.id,
        subtitle: m.title.english.filter(|e| *e != title).unwrap_or_default(),
        title,
        year: m.season_year.map(|y| y.to_string()).unwrap_or_default(),
        format: m.format.unwrap_or_default(),
        episodes: m.episodes.unwrap_or(0),
        watched: 0,
        score: m.average_score.map(|s| s as f64 / 10.0).unwrap_or(0.0),
        genres: m.genres,
        poster: m.cover_image.and_then(|c| c.large).unwrap_or_default(),
        status: WatchState::Planning,
    }
}
