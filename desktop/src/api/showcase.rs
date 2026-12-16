//! Giriş ekranındaki kapak mozaiği (web `components/auth/AuthShell.tsx`).
//!
//! Herkese açık `GET /anime-showcase?count=` en yüksek MAL puanlı animelerin kapak adreslerini
//! döner. Web listeyi tarayıcıda bir hafta saklıyor; masaüstü aynı süreyle veri klasöründe
//! (`cache/showcase.json`) saklar, böylece giriş ekranı her açılışta istek atmaz. Alınamazsa
//! mozaik çizilmez, yalnızca renkli arka plan kalır (web ile aynı).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::ApiClient;
use crate::error::AppError;

pub const SHOWCASE_COUNT: usize = 24;
/// Web'deki `MOSAIC_TTL_MS` (7 gün)
pub const SHOWCASE_TTL_SECS: i64 = 7 * 24 * 60 * 60;
/// Mozaik bundan az kapakla çizilmez (web: `covers.length >= 8`)
pub const SHOWCASE_MIN: usize = 8;
pub const SHOWCASE_COLUMNS: usize = 4;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Cached {
    /// Unix saniyesi
    at: i64,
    origin: String,
    covers: Vec<String>,
}

impl ApiClient {
    pub async fn anime_showcase(&self, count: usize) -> Result<Vec<String>, AppError> {
        let list: Vec<String> = self.get("/anime-showcase", &[("count", count.to_string())]).await?;
        Ok(list.into_iter().filter(|c| !c.is_empty()).collect())
    }
}

pub fn cache_file(data_dir: &Path) -> PathBuf {
    data_dir.join("cache").join("showcase.json")
}

fn read_cache(path: &Path, origin: &str, count: usize, now: i64) -> Option<Vec<String>> {
    let cached: Cached = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    (cached.origin == origin && now - cached.at < SHOWCASE_TTL_SECS && cached.covers.len() >= count)
        .then(|| cached.covers.into_iter().take(count).collect())
}

fn write_cache(path: &Path, origin: &str, covers: &[String], now: i64) {
    let cached = Cached { at: now, origin: origin.to_string(), covers: covers.to_vec() };
    let result = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(path, serde_json::to_vec(&cached).expect("liste")));
    if let Err(err) = result {
        tracing::debug!(%err, "mozaik önbelleği yazılamadı");
    }
}

/// Önbellekte taze liste varsa onu, yoksa sunucudan alıp saklar. Hata olursa boş liste.
pub async fn load(api: &ApiClient, data_dir: Option<&Path>, count: usize) -> Vec<String> {
    let now = chrono::Utc::now().timestamp();
    let path = data_dir.map(cache_file);
    if let Some(covers) = path.as_deref().and_then(|p| read_cache(p, api.origin(), count, now)) {
        return covers;
    }
    match api.anime_showcase(count).await {
        Ok(covers) => {
            if let Some(p) = path.as_deref()
                && !covers.is_empty()
            {
                write_cache(p, api.origin(), &covers, now);
            }
            covers
        }
        Err(err) => {
            tracing::debug!(err = %err.user_message(), "mozaik kapakları alınamadı");
            Vec::new()
        }
    }
}

/// Kapakları sütunlara dağıtır (web: `covers.filter((_, i) => i % 4 === c)`)
pub fn columns(covers: &[String], n: usize) -> Vec<Vec<String>> {
    (0..n).map(|c| covers.iter().skip(c).step_by(n).cloned().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("https://img.example/{i}.jpg")).collect()
    }

    #[test]
    fn columns_match_web_distribution() {
        let cols = columns(&list(10), 4);
        assert_eq!(cols.len(), 4);
        assert_eq!(cols[0], vec!["https://img.example/0.jpg", "https://img.example/4.jpg", "https://img.example/8.jpg"]);
        assert_eq!(cols[3].len(), 2);
        assert!(columns(&[], 4).iter().all(Vec::is_empty));
    }

    #[test]
    fn cache_respects_ttl_origin_and_count() {
        let dir = std::env::temp_dir().join(format!("kiroku-showcase-{}", std::process::id()));
        let path = cache_file(&dir);
        write_cache(&path, "https://a", &list(24), 1_000);
        assert_eq!(read_cache(&path, "https://a", 24, 1_000 + 60).map(|c| c.len()), Some(24));
        assert_eq!(read_cache(&path, "https://a", 12, 1_000).map(|c| c.len()), Some(12));
        assert!(read_cache(&path, "https://b", 24, 1_000).is_none(), "başka sunucunun listesi kullanılmaz");
        assert!(read_cache(&path, "https://a", 30, 1_000).is_none(), "eksik liste yeniden istenir");
        assert!(read_cache(&path, "https://a", 24, 1_000 + SHOWCASE_TTL_SECS).is_none(), "bir haftadan eski");
        let _ = std::fs::remove_dir_all(dir);
    }
}
