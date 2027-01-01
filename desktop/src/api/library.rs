//! Kitaplığım (`/api/library`, web `Services/LibraryService.ts`): kullanıcının elindeki fiziksel
//! kitap ve manga ciltleri, seri bazında. Sahip olunmayan ama `wanted` işaretli cilt istek
//! listesindedir.

use serde::{Deserialize, Serialize};

use super::ApiClient;
use crate::error::AppError;

/// Web `KIND_LABEL`
pub const KINDS: [(&str, &str); 2] = [("manga", "Manga"), ("book", "Kitap")];

pub fn kind_label(kind: &str) -> &'static str {
    KINDS.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v).unwrap_or("Manga")
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ShelfSeries {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub manga_id: Option<i64>,
    pub book_id: Option<i64>,
    pub total_volumes: i64,
    pub cover: String,
    pub notes: String,
    pub owned_count: i64,
    pub wanted_count: i64,
    pub max_volume: i64,
    /// Yalnızca tek seri isteklerinde dolu (`ShelfSeriesDetail`)
    pub volumes: Vec<ShelfVolume>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ShelfVolume {
    pub id: i64,
    pub series_id: i64,
    pub number: i64,
    pub edition: String,
    pub owned: bool,
    pub wanted: bool,
    pub isbn: String,
    pub title: String,
}

/// Bir cildin kutusundaki durum: boş → sende var → istiyorum → boş
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeState {
    None,
    Owned,
    Wanted,
}

impl ShelfSeries {
    /// Kartta gösterilen toplam (bilinmiyorsa en büyük cilt numarası)
    pub fn total(&self) -> i64 {
        if self.total_volumes > 0 { self.total_volumes } else { self.max_volume }
    }

    /// Sahip olunanların toplama oranı, 0–1
    pub fn owned_ratio(&self) -> f64 {
        let total = self.total();
        if total <= 0 { 0.0 } else { (self.owned_count as f64 / total as f64).min(1.0) }
    }

    /// Cilt ızgarasındaki kutu sayısı
    pub fn slots(&self) -> i64 {
        self.total_volumes.max(self.max_volume)
    }

    pub fn state_of(&self, n: i64) -> VolumeState {
        let vols = self.volumes.iter().filter(|v| v.number == n);
        let mut wanted = false;
        for v in vols {
            if v.owned {
                return VolumeState::Owned;
            }
            wanted |= v.wanted;
        }
        if wanted { VolumeState::Wanted } else { VolumeState::None }
    }

    /// Bir cilt numarasının tüm baskıları (döngü sonunda hepsi silinir)
    pub fn volume_ids(&self, n: i64) -> Vec<i64> {
        self.volumes.iter().filter(|v| v.number == n).map(|v| v.id).collect()
    }
}

/// Seri oluşturma/güncelleme gövdesi (web `ShelfSeriesInput`)
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShelfSeriesInput {
    pub title: String,
    pub kind: String,
    pub total_volumes: i64,
    pub cover: String,
    pub notes: String,
}

/// Web `parseVolumeRange`: "1-12, 14" → [1..12, 14]; tanınmayan parçalar atılır, 500'den uzun
/// aralıklar yok sayılır, sonuç sıralı ve tekrarsızdır.
pub fn parse_volume_range(text: &str) -> Vec<i64> {
    let mut out = std::collections::BTreeSet::new();
    for part in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (a, b) = match part.split_once(['-', '–']) {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        if !digits(a) || !digits(b) {
            continue;
        }
        let (Ok(a), Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) else { continue };
        if b < a || b - a > 500 {
            continue;
        }
        out.extend(a..=b);
    }
    out.into_iter().collect()
}

impl ApiClient {
    pub async fn library_list(&self, kind: &str, q: &str) -> Result<Vec<ShelfSeries>, AppError> {
        let mut params = Vec::new();
        if !kind.is_empty() {
            params.push(("kind", kind.to_string()));
        }
        if !q.trim().is_empty() {
            params.push(("q", q.trim().to_string()));
        }
        self.get("/library/series", &params).await
    }
    pub async fn library_get(&self, id: i64) -> Result<ShelfSeries, AppError> {
        self.get(&format!("/library/series/{id}"), &[]).await
    }
    pub async fn library_create(&self, body: &ShelfSeriesInput) -> Result<ShelfSeries, AppError> {
        self.post("/library/series", body).await
    }
    pub async fn library_update(&self, id: i64, body: &ShelfSeriesInput) -> Result<ShelfSeries, AppError> {
        self.put(&format!("/library/series/{id}"), body).await
    }
    pub async fn library_remove(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/library/series/{id}"), &[]).await?;
        Ok(())
    }
    /// Ciltleri toplu ekler/günceller: sahip (`wanted = false`) ya da istek listesi
    pub async fn library_set_volumes(&self, id: i64, numbers: &[i64], wanted: bool) -> Result<ShelfSeries, AppError> {
        let body = serde_json::json!({ "numbers": numbers, "owned": !wanted, "wanted": wanted });
        self.post(&format!("/library/series/{id}/volumes"), &body).await
    }
    pub async fn library_remove_volume(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/library/volumes/{id}"), &[]).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_range_matches_web() {
        assert_eq!(parse_volume_range("1-3, 5"), vec![1, 2, 3, 5]);
        assert_eq!(parse_volume_range("3;1 2 2"), vec![1, 2, 3]);
        assert_eq!(parse_volume_range("7–9"), vec![7, 8, 9]);
        assert_eq!(parse_volume_range("5-2, x, 1-9999, 4a"), Vec::<i64>::new());
        assert_eq!(parse_volume_range(""), Vec::<i64>::new());
    }

    #[test]
    fn series_state_and_totals() {
        let v = |id, number, owned, wanted| ShelfVolume { id, number, owned, wanted, ..Default::default() };
        let s = ShelfSeries {
            total_volumes: 0,
            max_volume: 4,
            owned_count: 2,
            volumes: vec![v(1, 1, true, false), v(2, 2, false, true), v(3, 2, true, false), v(4, 3, false, true)],
            ..Default::default()
        };
        assert_eq!(s.total(), 4);
        assert_eq!(s.slots(), 4);
        assert!((s.owned_ratio() - 0.5).abs() < 1e-9);
        assert_eq!(s.state_of(1), VolumeState::Owned);
        assert_eq!(s.state_of(2), VolumeState::Owned);
        assert_eq!(s.state_of(3), VolumeState::Wanted);
        assert_eq!(s.state_of(4), VolumeState::None);
        assert_eq!(s.volume_ids(2), vec![2, 3]);
        let detail: ShelfSeries = serde_json::from_str(r#"{"id":1,"kind":"book","title":"A","mangaId":null,"bookId":null,"totalVolumes":3,"cover":"","notes":"","ownedCount":0,"wantedCount":0,"maxVolume":0}"#).unwrap();
        assert_eq!(detail.total(), 3);
        assert_eq!(detail.owned_ratio(), 0.0);
    }
}
