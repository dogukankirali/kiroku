//! Yönetici senkron uçları (web `AnimeServices.syncAnimeDataStream` ve `syncSingleAnime`).
//!
//! Worker AniList'e kendisi gidemediği için (Cloudflare çıkış IP'leri engelli) istemci
//! AniList'ten alır, Worker yalnızca yazar: `/sync/pending` → AniList → `/sync/batch`,
//! `/covers/pending` → `/covers/batch`, `/titles/english/pending` → `/titles/english/batch`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ApiClient;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pending<T> {
    pub items: Vec<T>,
    pub batch_size: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct PendingAnime {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PendingMal {
    pub id: i64,
    pub id_mal: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct BatchResult {
    pub updated: i64,
    pub failed: i64,
    pub errors: Vec<String>,
    pub messages: Vec<String>,
}

#[derive(Serialize)]
pub struct SyncItem {
    pub id: i64,
    pub media: Vec<Value>,
}

#[derive(Serialize)]
pub struct CoverItem {
    pub id: i64,
    /// AniList'te bulunamadıysa `None`: Worker MAL'ın büyük görseline geçer
    pub url: Option<String>,
}

#[derive(Serialize)]
pub struct EnglishItem {
    pub id: i64,
    /// AniList'te İngilizce ad yoksa "" (bir daha sorulmaz)
    pub english: String,
}

impl ApiClient {
    pub async fn sync_pending(&self) -> Result<Pending<PendingAnime>, AppError> {
        self.get("/sync/pending", &[]).await
    }

    pub async fn covers_pending(&self) -> Result<Pending<PendingMal>, AppError> {
        self.get("/covers/pending", &[]).await
    }

    pub async fn english_pending(&self) -> Result<Pending<PendingMal>, AppError> {
        self.get("/titles/english/pending", &[]).await
    }

    /// `force`: tek anime senkronu, dolu alanlar da AniList'teki değerle yenilenir
    pub async fn sync_batch(&self, items: Vec<SyncItem>, force: bool) -> Result<BatchResult, AppError> {
        self.post("/sync/batch", &serde_json::json!({ "items": items, "force": force })).await
    }

    pub async fn covers_batch(&self, items: Vec<CoverItem>) -> Result<BatchResult, AppError> {
        self.post("/covers/batch", &serde_json::json!({ "items": items })).await
    }

    pub async fn english_batch(&self, items: Vec<EnglishItem>) -> Result<BatchResult, AppError> {
        self.post("/titles/english/batch", &serde_json::json!({ "items": items })).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_and_results_parse() {
        let p: Pending<PendingAnime> = serde_json::from_str(r#"{"items":[{"id":3,"name":"X"}],"batchSize":8}"#).unwrap();
        assert_eq!((p.items[0].id, p.batch_size), (3, 8));
        let c: Pending<PendingMal> =
            serde_json::from_str(r#"{"items":[{"id":3,"idMal":null},{"id":4,"idMal":9}],"batchSize":50}"#).unwrap();
        assert_eq!(c.items[1].id_mal, Some(9));
        let r: BatchResult = serde_json::from_str(r#"{"updated":2}"#).unwrap();
        assert_eq!((r.updated, r.failed), (2, 0));
        let body = serde_json::to_string(&CoverItem { id: 1, url: None }).unwrap();
        assert_eq!(body, r#"{"id":1,"url":null}"#);
    }
}
