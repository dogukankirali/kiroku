//! Watchlist ve Waitlist uçları (web `app/watchlist/page.tsx`, `app/waitlist/page.tsx`).
//!
//! - Watchlist: `GET /watchlist` → `[{id, anime_id, order_rank, anime}]` (sıraya göre),
//!   `POST /watchlist {anime_id}`, `DELETE /watchlist?id=` (girdi kimliği),
//!   `PUT /watchlist/order [{id, order_rank}]` (yalnızca değişen girdiler).
//! - Waitlist: `GET /waitlist` → `[Anime]`, `DELETE /waitlist/{animeId}`.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ApiClient;
use crate::error::AppError;
use crate::models::Anime;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct WatchlistItem {
    pub id: i64,
    pub anime_id: i64,
    pub order_rank: i64,
    pub anime: Anime,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RankUpdate {
    pub id: i64,
    pub order_rank: i64,
}

/// Sürükle-bırak sonrası sıra 1..n yeniden verilir; sunucuya yalnızca sırası değişenler gider
/// (web `handleDragEnd`).
pub fn rerank(items: &mut [WatchlistItem]) -> Vec<RankUpdate> {
    let mut changed = Vec::new();
    for (i, it) in items.iter_mut().enumerate() {
        let rank = i as i64 + 1;
        if it.order_rank != rank {
            it.order_rank = rank;
            changed.push(RankUpdate { id: it.id, order_rank: rank });
        }
    }
    changed
}

impl ApiClient {
    pub async fn watchlist(&self) -> Result<Vec<WatchlistItem>, AppError> {
        self.get("/watchlist", &[]).await
    }

    pub async fn add_watchlist(&self, anime_id: i64) -> Result<(), AppError> {
        let _: Value = self.post("/watchlist", &json!({ "anime_id": anime_id })).await?;
        Ok(())
    }

    pub async fn remove_watchlist(&self, entry_id: i64) -> Result<(), AppError> {
        let _: Value = self.delete("/watchlist", &[("id", entry_id.to_string())]).await?;
        Ok(())
    }

    pub async fn reorder_watchlist(&self, changed: &[RankUpdate]) -> Result<(), AppError> {
        let _: Value = self.put("/watchlist/order", changed).await?;
        Ok(())
    }

    pub async fn waitlist(&self) -> Result<Vec<Anime>, AppError> {
        self.get("/waitlist", &[]).await
    }

    pub async fn remove_waitlist(&self, anime_id: i64) -> Result<(), AppError> {
        let _: Value = self.delete(&format!("/waitlist/{anime_id}"), &[]).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: i64, rank: i64) -> WatchlistItem {
        WatchlistItem { id, anime_id: id * 10, order_rank: rank, ..Default::default() }
    }

    #[test]
    fn rerank_sends_only_changed_entries() {
        // [1,2,3,4] → 3. öğe başa taşındı
        let mut list = vec![item(30, 3), item(10, 1), item(20, 2), item(40, 4)];
        let changed = rerank(&mut list);
        assert_eq!(
            changed,
            vec![RankUpdate { id: 30, order_rank: 1 }, RankUpdate { id: 10, order_rank: 2 }, RankUpdate { id: 20, order_rank: 3 }]
        );
        assert_eq!(list.iter().map(|i| i.order_rank).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert!(rerank(&mut list).is_empty());
        assert_eq!(serde_json::to_string(&changed[0]).unwrap(), r#"{"id":30,"order_rank":1}"#);
    }

    #[test]
    fn item_parses_worker_shape() {
        let body = r#"[{"id":7,"anime_id":3,"order_rank":1,"anime":{"ID":3,"Name":"Mushishi","WatchStatus":4,"TotalNumberOfEpisodes":26},"created_at":"x","updated_at":"y"}]"#;
        let v: Vec<WatchlistItem> = serde_json::from_str(body).unwrap();
        assert_eq!((v[0].id, v[0].anime.name.as_str(), v[0].anime.watch_status), (7, "Mushishi", 4));
    }
}
