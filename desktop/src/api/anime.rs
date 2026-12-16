//! Anime uçları (web `Services/AnimeServices.ts`). Sözleşme: API_COMPATIBILITY §3.
//!
//! - Liste: `POST /get-anime-table?page&count&orderBy&order` + `{filterArray}`; katalog herkes için
//!   ortak, kullanıcı alanları (puan, ilerleme, watchlist) oturumdaki kullanıcınındır.
//! - Güncelleme her zaman **tam kayıtla** yapılır: eksik kullanıcı alanları sunucuda sıfırlanır.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ApiClient;
use crate::error::AppError;
use crate::models::Anime;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pagination {
    pub item_count: usize,
    pub current_page: usize,
    pub total_item_count: usize,
    pub items_per_page: usize,
    pub total_page_count: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct AnimePage {
    pub data: Vec<Anime>,
    pub pagination: Pagination,
}

/// Web `SORT_OPTIONS` ve tablo başlıkları ile aynı `orderBy` değerleri
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimeQuery {
    pub page: usize,
    pub count: usize,
    pub order_by: String,
    pub descending: bool,
    pub filters: AnimeFilters,
}

/// Web `Constants({type: "tableFilters"})` ile aynı filtreler. Boş alanlar gönderilmez
/// (web `getFilledFilters`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimeFilters {
    pub name: String,
    /// "Finished" | "Currently" | "Not yet" (sunucu yalnızca tek değer seçiliyse uygular)
    pub status: Vec<String>,
    /// "false" (TV) | "true" (Film)
    pub format: Vec<String>,
    /// "true" (Listede) | "false" (Listede değil)
    pub watchlist: Vec<String>,
    pub score: Option<(String, f64)>,
    pub episodes: Option<(String, f64)>,
    pub genres: Vec<String>,
    pub series: Vec<String>,
}

impl AnimeFilters {
    pub fn to_filter_array(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let name = self.name.trim();
        if !name.is_empty() {
            out.push(json!({"key": "Name", "value": name}));
        }
        for (key, values) in [
            ("AnimeStatus", &self.status),
            ("IsMovie", &self.format),
            ("PlanToWatch", &self.watchlist),
            ("Genre", &self.genres),
            ("Series", &self.series),
        ] {
            if !values.is_empty() {
                out.push(json!({"key": key, "value": values}));
            }
        }
        for (key, cond) in [("Score", &self.score), ("TotalNumberOfEpisodes", &self.episodes)] {
            if let Some((op, v)) = cond
                && *v != 0.0
            {
                out.push(json!({"key": key, "value": v, "operand": op}));
            }
        }
        out
    }

    /// Filtre panelindeki "N" rozeti (web: dolu filtre sayısı)
    pub fn active_count(&self) -> usize {
        self.to_filter_array().len()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Genre {
    #[serde(rename = "ID")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Series {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize)]
struct ById {
    data: Anime,
}

#[derive(Serialize)]
struct FilterBody {
    #[serde(rename = "filterArray")]
    filter_array: Vec<Value>,
}

impl ApiClient {
    pub async fn anime_table(&self, q: &AnimeQuery) -> Result<AnimePage, AppError> {
        let path = format!(
            "/get-anime-table?page={}&count={}&orderBy={}&order={}",
            q.page.max(1),
            q.count.clamp(1, 1000),
            if q.order_by.is_empty() { "Name" } else { &q.order_by },
            if q.descending { "desc" } else { "asc" }
        );
        self.post(&path, &FilterBody { filter_array: q.filters.to_filter_array() }).await
    }

    pub async fn anime_by_id(&self, id: i64) -> Result<Anime, AppError> {
        let r: ById = self.get("/get-anime-by-id", &[("id", id.to_string())]).await?;
        Ok(r.data)
    }

    /// Tam kaydı yazar (kısmi gövde kullanıcı alanlarını sıfırlar, bkz. modül notu)
    pub async fn update_anime(&self, anime: &Anime) -> Result<(), AppError> {
        let _: Value = self.post("/update-anime-table", anime).await?;
        Ok(())
    }

    /// Yeni anime (web `createAnime`): aynı adda kayıt varsa sunucu onu kullanıcının listesine ekler
    pub async fn create_anime(&self, anime: &Anime) -> Result<(), AppError> {
        let _: Value = self.post("/create-anime", anime).await?;
        Ok(())
    }

    pub async fn delete_anime(&self, id: i64) -> Result<(), AppError> {
        let _: Value = self.delete("/delete-anime", &[("id", id.to_string())]).await?;
        Ok(())
    }

    pub async fn genres(&self) -> Result<Vec<Genre>, AppError> {
        self.post("/get-genres", &FilterBody { filter_array: Vec::new() }).await
    }

    pub async fn series(&self) -> Result<Vec<Series>, AppError> {
        self.get("/get-series", &[]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_filters_send_nothing() {
        assert!(AnimeFilters::default().to_filter_array().is_empty());
        let f = AnimeFilters { name: "  ".into(), score: Some((">=".into(), 0.0)), ..Default::default() };
        assert!(f.to_filter_array().is_empty(), "boş ad ve 0 puan gönderilmez (web getFilledFilters, sunucu 0'ı yok sayar)");
    }

    #[test]
    fn filter_array_matches_web_shape() {
        let f = AnimeFilters {
            name: "naruto".into(),
            status: vec!["Finished".into()],
            format: vec!["true".into()],
            score: Some((">=".into(), 80.0)),
            genres: vec!["Action".into(), "Drama".into()],
            ..Default::default()
        };
        let v = serde_json::to_string(&f.to_filter_array()).unwrap();
        assert_eq!(
            v,
            r#"[{"key":"Name","value":"naruto"},{"key":"AnimeStatus","value":["Finished"]},{"key":"IsMovie","value":["true"]},{"key":"Genre","value":["Action","Drama"]},{"key":"Score","operand":">=","value":80.0}]"#
        );
        assert_eq!(f.active_count(), 5);
    }

    #[test]
    fn page_parses_worker_response() {
        let body = r#"{"data":[{"ID":3,"Name":"Mushishi","Score":90}],"pagination":{"itemCount":1,"currentPage":2,"totalItemCount":11,"itemsPerPage":10,"totalPageCount":2}}"#;
        let p: AnimePage = serde_json::from_str(body).unwrap();
        assert_eq!(p.data[0].name, "Mushishi");
        assert_eq!((p.pagination.current_page, p.pagination.total_item_count, p.pagination.total_page_count), (2, 11, 2));
    }
}
