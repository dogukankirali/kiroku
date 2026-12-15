//! AniList GraphQL istemcisi.
//!
//! Kiroku'da AniList istekleri Worker'dan değil istemciden yapılır (AniList Cloudflare Workers
//! çıkış IP'lerini engelliyor; frontend/src/Services/anilist.ts). Masaüstü uygulaması da aynı
//! şekilde doğrudan AniList'e gider.
//!
//! - `search_anime`: "Yeni anime" penceresindeki arama (web `searchAnime`, sayfa başına 10).
//! - `fetch_trending`: prototipten kalan trend listesi (Tasarım sistemi).
//!
//! Testler ve yerel denemeler için uç `KIROKU_ANILIST_URL` ile değiştirilebilir.

use serde::Deserialize;

use crate::models::{Anime, MediaItem, WatchState};

const ANILIST: &str = "https://graphql.anilist.co";

pub(crate) fn endpoint() -> String {
    std::env::var("KIROKU_ANILIST_URL").ok().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| ANILIST.to_string())
}

const SEARCH_QUERY: &str = r#"
  query ($search: String, $page: Int, $perPage: Int) {
    Page(page: $page, perPage: $perPage) {
      pageInfo { currentPage lastPage hasNextPage }
      media(search: $search, type: ANIME) {
        id idMal title { romaji english native } episodes status format averageScore genres
        coverImage { extraLarge large medium } siteUrl
      }
    }
  }"#;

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
struct Envelope<T> {
    data: Option<T>,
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

pub(crate) async fn query<T: serde::de::DeserializeOwned>(query: &str, variables: serde_json::Value) -> Result<T, AniListError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AniListError::Network(e.to_string()))?;
    let res = client
        .post(endpoint())
        .header("Accept", "application/json")
        .json(&serde_json::json!({ "query": query, "variables": variables }))
        .send()
        .await
        .map_err(|e| AniListError::Network(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry = res.headers().get("Retry-After").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(60);
        return Err(AniListError::RateLimited(retry));
    }
    if !status.is_success() {
        return Err(AniListError::Status(status.as_u16()));
    }
    let body: Envelope<T> = res.json().await.map_err(|e| AniListError::Decode(e.to_string()))?;
    body.data.ok_or_else(|| AniListError::Decode("data alanı yok".into()))
}

/// AniList'in trend listesini prototip kartlarına çevirir.
pub async fn fetch_trending(per_page: u32) -> Result<Vec<MediaItem>, AniListError> {
    let data: PageData = query(TRENDING_QUERY, serde_json::json!({ "perPage": per_page })).await?;
    Ok(data.page.media.into_iter().map(to_item).collect())
}

/// "Yeni anime" aramasının bir sonucu (web `searchAnime` eşlemesi: AniList → MAL biçimi)
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AniListHit {
    pub id: i64,
    pub mal_id: i64,
    pub title: String,
    pub title_english: String,
    pub cover: String,
    /// "Movie", "TV", "OVA" …
    pub kind: String,
    pub episodes: i64,
    pub status: String,
    pub airing: bool,
    pub genres: Vec<String>,
    /// 0–10 (AniList ortalaması / 10)
    pub score: f64,
    pub url: String,
}

impl AniListHit {
    /// Listede başlığın altındaki satır (web: tür · N bölüm · ★ puan)
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if !self.kind.is_empty() {
            parts.push(self.kind.clone());
        }
        if self.episodes > 0 {
            parts.push(format!("{} bölüm", self.episodes));
        }
        if self.score > 0.0 {
            parts.push(format!("★ {}", self.score));
        }
        parts.join(" · ")
    }

    /// Sonucu forma yazar (web `fromSearch`): ad, İngilizce ad, kapak, yayın durumu, bölüm
    /// sayısı, format, Türkçeye çevrilmiş türler, MAL puanı ve sayfası. Diğer alanlar korunur.
    pub fn apply_to(&self, a: &mut Anime) {
        a.name = if self.title.is_empty() { self.title_english.clone() } else { self.title.clone() };
        a.english_name = self.title_english.clone();
        a.cover = self.cover.clone();
        a.anime_status = if self.airing {
            "Currently Airing".into()
        } else if self.status == "NOT_YET_RELEASED" {
            "Not yet aired".into()
        } else {
            "Finished".into()
        };
        a.total_episodes = self.episodes;
        a.is_movie = self.kind == "Movie";
        a.genre = crate::utils::genres::translate_genres(&self.genres.join(", "));
        a.mal_score = self.score;
        a.mal_anime_link = self.url.clone();
    }
}

#[derive(Deserialize)]
struct SearchData {
    #[serde(rename = "Page")]
    page: SearchPage,
}
#[derive(Deserialize)]
struct SearchPage {
    media: Vec<SearchMedia>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchMedia {
    id: i64,
    id_mal: Option<i64>,
    title: SearchTitle,
    episodes: Option<i64>,
    status: Option<String>,
    format: Option<String>,
    average_score: Option<i64>,
    #[serde(default)]
    genres: Vec<String>,
    cover_image: Option<SearchCover>,
    #[serde(default)]
    site_url: String,
}
#[derive(Deserialize)]
struct SearchTitle {
    romaji: Option<String>,
    english: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchCover {
    extra_large: Option<String>,
    large: Option<String>,
    medium: Option<String>,
}

fn to_hit(m: SearchMedia) -> AniListHit {
    let cover = m.cover_image.and_then(|c| c.extra_large.or(c.large).or(c.medium)).unwrap_or_default();
    AniListHit {
        id: m.id,
        mal_id: m.id_mal.unwrap_or(m.id),
        title: m.title.romaji.clone().or(m.title.english.clone()).unwrap_or_default(),
        title_english: m.title.english.unwrap_or_default(),
        cover,
        kind: match m.format.as_deref() {
            Some("MOVIE") => "Movie".into(),
            Some(f) => f.to_string(),
            None => String::new(),
        },
        episodes: m.episodes.unwrap_or(0),
        airing: m.status.as_deref() == Some("RELEASING"),
        status: m.status.unwrap_or_default(),
        genres: m.genres,
        score: m.average_score.map(|s| s as f64 / 10.0).unwrap_or(0.0),
        url: match m.id_mal {
            Some(mal) => format!("https://myanimelist.net/anime/{mal}"),
            None => m.site_url,
        },
    }
}

// ---- Senkron (yönetici) ----
//
// Web `Services/anilist.ts` ile aynı sorgular. Medya nesneleri işlenmeden Worker'ın
// `/sync/batch` ucuna gider (Worker en iyi eşleşmeyi kendisi seçer).

const SYNC_FIELDS: &str = "id idMal title { romaji english } episodes status format averageScore genres coverImage { extraLarge large }
  relations { edges { relationType node { type title { romaji english } } } }";

/// MAL sayfa adresinden MAL id'si: "https://myanimelist.net/anime/52991/..." → 52991
pub fn mal_id_from_link(link: &str) -> Option<i64> {
    let rest = link.split("myanimelist.net/anime/").nth(1)?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok().filter(|n| *n > 0)
}

/// Her ad tek GraphQL isteğinde takma adla aranır (web `searchForSync`), adlar sırasıyla 5'er sonuç
pub async fn search_for_sync(names: &[String]) -> Result<Vec<Vec<serde_json::Value>>, AniListError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let vars: Vec<String> = (0..names.len()).map(|i| format!("$s{i}: String")).collect();
    let parts: Vec<String> =
        (0..names.len()).map(|i| format!("a{i}: Page(perPage: 5) {{ media(search: $s{i}, type: ANIME) {{ {SYNC_FIELDS} }} }}")).collect();
    let q = format!("query ({}) {{ {} }}", vars.join(", "), parts.join("\n"));
    let variables: serde_json::Map<String, serde_json::Value> =
        names.iter().enumerate().map(|(i, n)| (format!("s{i}"), serde_json::Value::String(n.clone()))).collect();
    let data: serde_json::Value = query(&q, serde_json::Value::Object(variables)).await?;
    Ok((0..names.len())
        .map(|i| data.get(format!("a{i}")).and_then(|p| p.get("media")).and_then(|m| m.as_array()).cloned().unwrap_or_default())
        .collect())
}

/// Tek anime senkronu (web `mediaForSingleSync`): MAL id varsa birebir, yoksa adla arama
pub async fn media_for_single_sync(name: &str, id_mal: Option<i64>) -> Result<Vec<serde_json::Value>, AniListError> {
    if let Some(id) = id_mal {
        let q = format!("query ($idMal: Int) {{ Media(idMal: $idMal, type: ANIME) {{ {SYNC_FIELDS} }} }}");
        if let Ok(data) = query::<serde_json::Value>(&q, serde_json::json!({ "idMal": id })).await
            && let Some(m) = data.get("Media").filter(|m| !m.is_null())
        {
            return Ok(vec![m.clone()]);
        }
    }
    Ok(search_for_sync(&[name.to_string()]).await?.into_iter().next().unwrap_or_default())
}

/// MAL id'lerinden AniList'in en büyük kapağı (web `coversByMalIds`)
pub async fn covers_by_mal_ids(ids: &[i64]) -> Result<std::collections::HashMap<i64, String>, AniListError> {
    let data: serde_json::Value = query(
        "query ($ids: [Int]) { Page(perPage: 50) { media(idMal_in: $ids, type: ANIME) { idMal coverImage { extraLarge } } } }",
        serde_json::json!({ "ids": ids }),
    )
    .await?;
    let mut out = std::collections::HashMap::new();
    for m in data.pointer("/Page/media").and_then(|m| m.as_array()).cloned().unwrap_or_default() {
        if let (Some(id), Some(url)) =
            (m.get("idMal").and_then(|v| v.as_i64()), m.pointer("/coverImage/extraLarge").and_then(|v| v.as_str()))
        {
            out.insert(id, url.to_string());
        }
    }
    Ok(out)
}

/// MAL id'lerinden İngilizce adlar (web `englishTitlesByMalIds`); AniList'te yoksa `None`
pub async fn english_titles_by_mal_ids(ids: &[i64]) -> Result<std::collections::HashMap<i64, Option<String>>, AniListError> {
    let data: serde_json::Value = query(
        "query ($ids: [Int]) { Page(perPage: 50) { media(idMal_in: $ids, type: ANIME) { idMal title { english } } } }",
        serde_json::json!({ "ids": ids }),
    )
    .await?;
    let mut out = std::collections::HashMap::new();
    for m in data.pointer("/Page/media").and_then(|m| m.as_array()).cloned().unwrap_or_default() {
        if let Some(id) = m.get("idMal").and_then(|v| v.as_i64()) {
            out.insert(id, m.pointer("/title/english").and_then(|v| v.as_str()).map(String::from));
        }
    }
    Ok(out)
}

/// AniList'te adla arama (web `searchAnime`: sayfa başına 10 sonuç)
pub async fn search_anime(search: &str, page: u32) -> Result<Vec<AniListHit>, AniListError> {
    let data: SearchData = query(SEARCH_QUERY, serde_json::json!({ "search": search, "page": page, "perPage": 10 })).await?;
    Ok(data.page.media.into_iter().map(to_hit).collect())
}

const UPCOMING_QUERY: &str = r#"
  query ($search: String) {
    Page(perPage: 20) {
      media(type: ANIME, status: NOT_YET_RELEASED, search: $search, sort: [POPULARITY_DESC]) {
        id idMal title { romaji english } format episodes status genres coverImage { extraLarge large } startDate { year month day }
      }
    }
  }"#;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct FuzzyDate {
    pub year: Option<i32>,
    pub month: Option<u32>,
    pub day: Option<u32>,
}

impl FuzzyDate {
    /// "2027", "2027-01" ya da "2027-01-10"; yıl yoksa "" (web `fuzzyDate`)
    pub fn to_iso(&self) -> String {
        let Some(y) = self.year else { return String::new() };
        let mut out = format!("{y:04}");
        if let Some(m) = self.month.filter(|m| *m > 0) {
            out.push_str(&format!("-{m:02}"));
            if let Some(d) = self.day.filter(|d| *d > 0) {
                out.push_str(&format!("-{d:02}"));
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct UpcomingTitle {
    pub romaji: Option<String>,
    pub english: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct UpcomingCover {
    #[serde(rename = "extraLarge")]
    pub extra_large: Option<String>,
    pub large: Option<String>,
}

/// AniList'te henüz yayınlanmamış anime (web waitlist `UpcomingMedia`)
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpcomingMedia {
    pub id: i64,
    pub id_mal: Option<i64>,
    pub title: UpcomingTitle,
    pub format: Option<String>,
    pub episodes: Option<i64>,
    pub status: Option<String>,
    pub genres: Vec<String>,
    pub cover_image: Option<UpcomingCover>,
    pub start_date: Option<FuzzyDate>,
}

impl UpcomingMedia {
    pub fn name(&self) -> String {
        self.title.romaji.clone().filter(|t| !t.is_empty()).or(self.title.english.clone()).unwrap_or_default()
    }

    pub fn start_iso(&self) -> String {
        self.start_date.as_ref().map(FuzzyDate::to_iso).unwrap_or_default()
    }

    pub fn thumb(&self) -> String {
        self.cover_image.as_ref().and_then(|c| c.large.clone()).unwrap_or_default()
    }

    /// Waitlist'e ekleme kaydı (web `AddDialog.add`): durum "Not yet aired", WaitList açık
    pub fn to_anime(&self) -> Anime {
        Anime {
            name: self.name(),
            english_name: self.title.english.clone().unwrap_or_default(),
            anime_status: "Not yet aired".into(),
            total_episodes: self.episodes.unwrap_or(0),
            is_movie: self.format.as_deref() == Some("MOVIE"),
            genre: self.genres.join(", "),
            cover: self.cover_image.as_ref().and_then(|c| c.extra_large.clone().or(c.large.clone())).unwrap_or_default(),
            mal_anime_link: self.id_mal.map(|id| format!("https://myanimelist.net/anime/{id}")).unwrap_or_default(),
            start_date: self.start_iso(),
            wait_list: true,
            ..Default::default()
        }
    }
}

#[derive(Deserialize)]
struct UpcomingData {
    #[serde(rename = "Page")]
    page: UpcomingPage,
}
#[derive(Deserialize)]
struct UpcomingPage {
    media: Vec<UpcomingMedia>,
}

/// Yayınlanmamış animeler; arama boşsa en çok beklenenler (popülerliğe göre 20)
pub async fn upcoming_anime(search: &str) -> Result<Vec<UpcomingMedia>, AniListError> {
    let search = search.trim();
    let vars = if search.is_empty() { serde_json::json!({}) } else { serde_json::json!({ "search": search }) };
    let data: UpcomingData = query(UPCOMING_QUERY, vars).await?;
    Ok(data.page.media)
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
        score: m.average_score.map(|s| s as f64).unwrap_or(0.0),
        genres: m.genres,
        poster: m.cover_image.and_then(|c| c.large).unwrap_or_default(),
        status: WatchState::Planning,
    }
}

#[cfg(test)]
mod upcoming_tests {
    use super::*;

    #[test]
    fn upcoming_maps_to_waitlist_record_like_web() {
        let m: UpcomingMedia = serde_json::from_str(
            r#"{"id":1,"idMal":59,"title":{"romaji":"Kaiju","english":"Kaiju EN"},"format":"MOVIE","episodes":null,
               "status":"NOT_YET_RELEASED","genres":["Action","Drama"],"coverImage":{"extraLarge":"https://x/xl.jpg","large":"https://x/l.jpg"},
               "startDate":{"year":2027,"month":1,"day":null}}"#,
        )
        .unwrap();
        let a = m.to_anime();
        assert_eq!((a.name.as_str(), a.english_name.as_str(), a.anime_status.as_str()), ("Kaiju", "Kaiju EN", "Not yet aired"));
        assert!(a.is_movie && a.wait_list);
        assert_eq!(a.genre, "Action, Drama");
        assert_eq!(a.cover, "https://x/xl.jpg");
        assert_eq!(a.mal_anime_link, "https://myanimelist.net/anime/59");
        assert_eq!(a.start_date, "2027-01");
        assert_eq!(m.thumb(), "https://x/l.jpg");
        assert_eq!(FuzzyDate { year: Some(2027), month: Some(3), day: Some(9) }.to_iso(), "2027-03-09");
        assert_eq!(FuzzyDate::default().to_iso(), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"Page":{"pageInfo":{"currentPage":1,"lastPage":1,"hasNextPage":false},"media":[
      {"id":154587,"idMal":52991,"title":{"romaji":"Sousou no Frieren","english":"Frieren: Beyond Journey's End","native":"葬送のフリーレン"},
       "episodes":28,"status":"FINISHED","format":"TV","averageScore":90,"genres":["Adventure","Drama","Fantasy"],
       "coverImage":{"extraLarge":"https://img/x.jpg","large":null,"medium":null},"siteUrl":"https://anilist.co/anime/154587"},
      {"id":1,"idMal":null,"title":{"romaji":null,"english":"Film X","native":null},"episodes":null,"status":"RELEASING",
       "format":"MOVIE","averageScore":null,"genres":[],"coverImage":null,"siteUrl":"https://anilist.co/anime/1"}]}}"#;

    #[test]
    fn mal_id_comes_from_link() {
        assert_eq!(mal_id_from_link("https://myanimelist.net/anime/52991/Sousou_no_Frieren"), Some(52991));
        assert_eq!(mal_id_from_link("https://myanimelist.net/anime/5114"), Some(5114));
        assert_eq!(mal_id_from_link("https://anilist.co/anime/1"), None);
        assert_eq!(mal_id_from_link(""), None);
    }

    #[test]
    fn search_results_map_like_web() {
        let data: SearchData = serde_json::from_str(SAMPLE).unwrap();
        let hits: Vec<AniListHit> = data.page.media.into_iter().map(to_hit).collect();
        assert_eq!(hits[0].title, "Sousou no Frieren");
        assert_eq!(hits[0].mal_id, 52991);
        assert_eq!(hits[0].url, "https://myanimelist.net/anime/52991");
        assert_eq!(hits[0].score, 9.0);
        assert_eq!(hits[0].meta(), "TV · 28 bölüm · ★ 9");
        assert_eq!(hits[1].title, "Film X");
        assert_eq!(hits[1].kind, "Movie");
        assert!(hits[1].airing);
        assert_eq!(hits[1].url, "https://anilist.co/anime/1");

        let mut a = Anime { notes: "kalsın".into(), ..Default::default() };
        hits[0].apply_to(&mut a);
        assert_eq!(a.name, "Sousou no Frieren");
        assert_eq!(a.english_name, "Frieren: Beyond Journey's End");
        assert_eq!(a.anime_status, "Finished");
        assert_eq!(a.total_episodes, 28);
        assert!(!a.is_movie);
        assert_eq!(a.genre, "Macera, Dram, Fantezi");
        assert_eq!(a.notes, "kalsın");
        hits[1].apply_to(&mut a);
        assert_eq!(a.anime_status, "Currently Airing");
        assert!(a.is_movie);
    }
}
