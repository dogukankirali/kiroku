//! Backend ile paylaşılan veri modelleri.
//!
//! Faz 1'de yalnızca anime listesi yanıtının biçimi tanımlı: worker/src/anime.ts → `toAnime()`
//! alan adlarını Go backend'inden kalma PascalCase biçiminde döndürüyor. Bu tipler Faz 3'teki
//! API istemcisinin temelidir; uyumluluk kuralları docs/desktop/API_COMPATIBILITY.md'de.

use serde::{Deserialize, Serialize};

/// `POST /api/get-anime-table` ve `GET /api/get-anime-by-id` içindeki tek anime kaydı.
///
/// Worker boş değerleri `null` yerine `""`/`0`/`false` olarak gönderir; yine de eski istemciler
/// ve elle girilmiş satırlar için her alan `default` ile okunur.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Anime {
    #[serde(rename = "ID")]
    pub id: i64,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "EnglishName")]
    pub english_name: String,
    /// AniList/Kitsu durumu: "FINISHED", "RELEASING", "NOT_YET_RELEASED" … (serbest metin)
    #[serde(rename = "AnimeStatus")]
    pub anime_status: String,
    /// İzlenen bölüm sayısı. -1: "bitti ama bölüm sayısı bilinmiyor" (eski veri)
    #[serde(rename = "WatchStatus")]
    pub watch_status: i64,
    #[serde(rename = "TotalNumberOfEpisodes")]
    pub total_episodes: i64,
    #[serde(rename = "IsMovie")]
    pub is_movie: bool,
    /// Virgül + boşlukla ayrılmış türler: "Action, Drama"
    #[serde(rename = "Genre")]
    pub genre: String,
    /// Kullanıcının puanı, 0–100 (web tablosu ve ayrıntı paneli "/ 100" gösterir); -1 = "Unrated"
    #[serde(rename = "Score")]
    pub score: f64,
    #[serde(rename = "MALScore")]
    pub mal_score: f64,
    #[serde(rename = "Notes")]
    pub notes: String,
    #[serde(rename = "AnimeLink")]
    pub anime_link: String,
    #[serde(rename = "MALAnimeLink")]
    pub mal_anime_link: String,
    /// Tam URL ya da göreli `/api/anime-cover?id=…` (base64 saklanan kapaklar)
    #[serde(rename = "Cover")]
    pub cover: String,
    #[serde(rename = "Series")]
    pub series: i64,
    #[serde(rename = "SeriesName")]
    pub series_name: String,
    #[serde(rename = "PlanToWatch")]
    pub plan_to_watch: bool,
    #[serde(rename = "InMyList")]
    pub in_my_list: bool,
    #[serde(rename = "AnilistID")]
    pub anilist_id: i64,
    #[serde(rename = "NextEpisode")]
    pub next_episode: i64,
    /// ISO-8601 zaman damgası ya da ""
    #[serde(rename = "NextEpisodeAt")]
    pub next_episode_at: String,
    #[serde(rename = "AiredEpisodes")]
    pub aired_episodes: i64,
    /// "YYYY-MM-DD" ya da ""
    #[serde(rename = "StartedAt")]
    pub started_at: String,
    #[serde(rename = "FinishedAt")]
    pub finished_at: String,
    #[serde(rename = "WaitList")]
    pub wait_list: bool,
    /// "YYYY", "YYYY-MM" ya da "YYYY-MM-DD"
    #[serde(rename = "StartDate")]
    pub start_date: String,
}

impl Anime {
    pub fn genres(&self) -> Vec<&str> {
        self.genre.split(", ").map(str::trim).filter(|g| !g.is_empty()).collect()
    }

    /// Göreli kapak adresini (`/api/anime-cover?id=…`) verilen sunucuya göre tam adrese çevirir.
    pub fn cover_url(&self, api_origin: &str) -> String {
        if self.cover.starts_with('/') { format!("{}{}", api_origin.trim_end_matches('/'), self.cover) } else { self.cover.clone() }
    }
}

/// `get-anime-table` yanıtındaki sayfalama bilgisi (camelCase).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AnimePagination {
    pub item_count: i64,
    pub current_page: i64,
    pub total_item_count: i64,
    pub items_per_page: i64,
    pub total_page_count: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimeTablePage {
    pub data: Vec<Anime>,
    pub pagination: AnimePagination,
}

/// `GET /profile` ve giriş yanıtlarındaki kullanıcı (worker `toUserResponse`, camelCase)
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub is_active: bool,
    pub is_admin: bool,
    /// ISO zaman damgası; hiç giriş yapılmadıysa `null`
    pub last_login: Option<String>,
    pub avatar_url: String,
    pub bio: String,
    pub show_recommendations: bool,
    pub notify_new_episodes: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl User {
    /// Ad soyad varsa o, yoksa kullanıcı adı
    pub fn display_name(&self) -> String {
        let full = format!("{} {}", self.first_name.trim(), self.last_name.trim()).trim().to_string();
        if full.is_empty() { self.username.clone() } else { full }
    }
}

/// `POST /auth/extension-token` yanıtı. `token` yalnızca bu yanıtta bir kez görünür.
#[derive(Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IssuedToken {
    pub token: String,
    pub username: String,
    pub is_admin: bool,
}

impl std::fmt::Debug for IssuedToken {
    // Anahtar asla loglara düşmesin
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssuedToken")
            .field("token", &"<gizli>")
            .field("username", &self.username)
            .field("is_admin", &self.is_admin)
            .finish()
    }
}

/// `GET /profile/tokens` satırı
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApiTokenInfo {
    pub id: i64,
    pub name: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

/// Prototipte ızgaranın gösterdiği, kaynaktan bağımsız medya kartı.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub id: i64,
    pub title: String,
    pub subtitle: String,
    pub year: String,
    pub format: String,
    pub episodes: i64,
    pub watched: i64,
    /// 0–100 (web uygulamasındaki anime puanı gibi); 0 = puanlanmadı
    pub score: f64,
    pub genres: Vec<String>,
    pub poster: String,
    pub status: WatchState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatchState {
    Watching,
    Completed,
    Planning,
    Paused,
    Dropped,
}

impl WatchState {
    pub const ALL: [WatchState; 5] = [Self::Watching, Self::Completed, Self::Planning, Self::Paused, Self::Dropped];

    pub fn label(self) -> &'static str {
        match self {
            Self::Watching => "İzleniyor",
            Self::Completed => "Tamamlandı",
            Self::Planning => "Plan",
            Self::Paused => "Ara verildi",
            Self::Dropped => "Bırakıldı",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Watching => "status-watching",
            Self::Completed => "status-completed",
            Self::Planning => "status-planning",
            Self::Paused => "status-paused",
            Self::Dropped => "status-dropped",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// worker/src/anime.ts → toAnime() çıktısıyla birebir aynı biçimde bir kayıt
    const WORKER_ROW: &str = r#"{
        "ID": 42, "Name": "Mushishi", "EnglishName": "Mushi-Shi", "AnimeStatus": "FINISHED",
        "WatchStatus": 12, "TotalNumberOfEpisodes": 26, "IsMovie": false, "Genre": "Adventure, Mystery, Slice of Life",
        "Score": 9.5, "MALScore": 8.66, "Notes": "", "AnimeLink": "", "MALAnimeLink": "https://myanimelist.net/anime/457",
        "Cover": "/api/anime-cover?id=42", "Series": 0, "SeriesName": "", "PlanToWatch": false, "InMyList": true,
        "AnilistID": 457, "NextEpisode": 0, "NextEpisodeAt": "", "AiredEpisodes": 0, "StartedAt": "2024-01-03",
        "FinishedAt": "", "WaitList": false, "StartDate": "2005-10"
    }"#;

    #[test]
    fn decodes_worker_anime_row() {
        let a: Anime = serde_json::from_str(WORKER_ROW).unwrap();
        assert_eq!(a.id, 42);
        assert_eq!(a.mal_score, 8.66);
        assert_eq!(a.genres(), vec!["Adventure", "Mystery", "Slice of Life"]);
        assert!(a.in_my_list && !a.plan_to_watch);
        assert_eq!(a.cover_url("https://kiroku.example/"), "https://kiroku.example/api/anime-cover?id=42");
    }

    #[test]
    fn tolerates_missing_and_integer_scores() {
        // Eski istemcilerin/elle girilmiş satırların eksik alanları ve tam sayı puanlar
        let a: Anime = serde_json::from_str(r#"{"ID": 1, "Name": "X", "Score": 8}"#).unwrap();
        assert_eq!(a.score, 8.0);
        assert_eq!(a.cover, "");
        assert_eq!(a.watch_status, 0);
    }

    #[test]
    fn round_trips_field_names() {
        // update-anime-table tüm kaydı geri bekliyor (eksik kullanıcı alanları sıfırlanır), bu yüzden
        // serileştirme aynı PascalCase adları üretmeli.
        let a: Anime = serde_json::from_str(WORKER_ROW).unwrap();
        let v = serde_json::to_value(&a).unwrap();
        for key in ["ID", "Name", "MALScore", "PlanToWatch", "WatchStatus", "Notes", "StartedAt", "WaitList"] {
            assert!(v.get(key).is_some(), "{key} eksik");
        }
    }

    #[test]
    fn decodes_user_and_hides_token_in_debug() {
        let u: User = serde_json::from_str(
            r#"{"id":1,"username":"dogu","email":"a@b.c","firstName":"","lastName":"","isActive":true,"isAdmin":true,
                "lastLogin":null,"avatarUrl":"","bio":"","showRecommendations":true,"notifyNewEpisodes":false,
                "createdAt":"2024-01-01T00:00:00.000Z","updatedAt":"2024-01-01T00:00:00.000Z"}"#,
        )
        .unwrap();
        assert!(u.is_admin);
        assert_eq!(u.last_login, None);
        assert_eq!(u.display_name(), "dogu");
        let t: IssuedToken = serde_json::from_str(r#"{"token":"kk_abc123","username":"dogu","isAdmin":false}"#).unwrap();
        assert!(!format!("{t:?}").contains("kk_abc123"));
    }

    #[test]
    fn decodes_table_page() {
        let json = format!(
            r#"{{"data": [{WORKER_ROW}], "pagination": {{"itemCount": 1, "currentPage": 1, "totalItemCount": 311, "itemsPerPage": 1, "totalPageCount": 311}}}}"#
        );
        let page: AnimeTablePage = serde_json::from_str(&json).unwrap();
        assert_eq!(page.data.len(), 1);
        assert_eq!(page.pagination.total_item_count, 311);
    }
}
