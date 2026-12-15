//! Manga (web `Services/MangaService.ts`, `lib/mangadex.ts`): `/manga` listesi ve kaydı, bölümler,
//! okuma listesi (Readlist) ve Worker üzerinden MangaDex.
//!
//! - Liste: `q`, `status` (yayın), `format`, `read-status` (`NONE` = durum yok), `genre`
//!   (tekrarlanır), `ptr=1`, `mine=1`, `sort`, `order`, `page`, `count`.
//! - `PUT /manga/{id}` kullanıcının okuma verisini yazar; admin katalog alanlarını da değiştirir.
//! - `PUT /manga/{id}/progress` okuyucu bir bölümü bitirince çağrılır (ilerleme asla geri gitmez).
//! - Bölümler yalnızca bilgi kaydıdır: kütüphane bölümleri kullanıcının kendi kütüphanesindeki CBZ
//!   dosyasının yolunu, MangaDex bölümleri MangaDex kimliğini taşır. Dosyalar Kiroku'ya gitmez.
//! - MangaDex API'si Worker'dan geçer (`/mangadex/*`): MangaDex belirli bir User-Agent istiyor.

use serde::{Deserialize, Serialize};

use super::ApiClient;
use super::screen::ScreenPagination;
use crate::error::AppError;

/// Okuma durumları (web `READ_STATUS_LABEL`, aynı sıra)
pub const READ_STATUSES: [(&str, &str); 5] =
    [("READING", "Okuyorum"), ("COMPLETED", "Bitirdim"), ("PAUSED", "Ara verdim"), ("DROPPED", "Bıraktım"), ("PLANNING", "Okuyacağım")];

/// Yayın durumları (web `PUB_STATUS_LABEL`)
pub const PUB_STATUSES: [(&str, &str); 5] = [
    ("RELEASING", "Devam ediyor"),
    ("FINISHED", "Tamamlandı"),
    ("HIATUS", "Ara verildi"),
    ("CANCELLED", "İptal"),
    ("NOT_YET_RELEASED", "Yayınlanmadı"),
];

/// Biçimler (web `FORMAT_LABEL`)
pub const FORMATS: [(&str, &str); 3] = [("MANGA", "Manga"), ("NOVEL", "Light novel"), ("ONE_SHOT", "One-shot")];

/// Okuma biçimi (web `READ_FORMAT_LABEL`)
pub const READ_FORMATS: [(&str, &str); 2] = [("DIGITAL", "Dijital"), ("PHYSICAL", "Fiziksel")];

fn label_of(table: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

pub fn read_status_label(s: &str) -> Option<&'static str> {
    label_of(&READ_STATUSES, s)
}

/// Bilinmeyen değer olduğu gibi gösterilir (web `PUB_STATUS_LABEL[x] ?? x`)
pub fn pub_status_label(s: &str) -> String {
    label_of(&PUB_STATUSES, s).map(str::to_string).unwrap_or_else(|| s.to_string())
}

pub fn format_label(s: &str) -> String {
    label_of(&FORMATS, s).map(str::to_string).unwrap_or_else(|| s.to_string())
}

pub fn read_format_label(s: &str) -> Option<&'static str> {
    label_of(&READ_FORMATS, s)
}

/// "12/40", toplam bilinmiyorsa "12/?" (web `progressText`)
pub fn progress_text(read: i64, total: i64) -> String {
    if total > 0 { format!("{read}/{total}") } else { format!("{read}/?") }
}

/// 12 → "12", 12.5 → "12.5"
pub fn chapter_number_text(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Manga {
    pub id: i64,
    pub name: String,
    pub english_name: String,
    pub status: String,
    pub format: String,
    pub total_chapters: i64,
    pub total_volumes: i64,
    pub mal_score: f64,
    pub genres: Vec<String>,
    pub cover: String,
    pub anilist_id: i64,
    pub mal_id: i64,
    pub mal_link: String,
    pub anilist_link: String,
    pub synced_at: String,
    pub mangadex_id: String,
    pub series_name: String,
    pub score: f64,
    pub read_status: String,
    pub chapters_read: i64,
    pub volumes_read: i64,
    pub plan_to_read: bool,
    pub notes: String,
    pub started_at: String,
    pub finished_at: String,
    /// "DIGITAL", "PHYSICAL" ya da "" (bilinmiyor)
    pub read_format: String,
    /// Dijital okumada kalınan bölüm (eklenti yazar); `None` = yok
    pub digital_chapter: Option<f64>,
    pub digital_site: String,
    pub digital_url: String,
    pub digital_read_at: String,
    pub in_my_list: bool,
}

impl Manga {
    /// Yeni kayıt formunun başlangıcı (web `EMPTY`: biçim Manga)
    pub fn empty() -> Self {
        Self { format: "MANGA".into(), ..Default::default() }
    }

    pub fn progress(&self) -> f64 {
        if self.total_chapters > 0 { (self.chapters_read as f64 / self.total_chapters as f64).min(1.0) } else { 0.0 }
    }

    /// Kartın alt satırı: "12/40 bölüm · Devam ediyor"
    pub fn subline(&self) -> String {
        let mut s = format!("{} bölüm", progress_text(self.chapters_read, self.total_chapters));
        if !self.status.is_empty() {
            s.push_str(" · ");
            s.push_str(&pub_status_label(&self.status));
        }
        s
    }

    /// Editör özeti: İngilizce ad · N bölüm · yayın durumu
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if !self.english_name.is_empty() {
            parts.push(self.english_name.clone());
        }
        if self.total_chapters > 0 {
            parts.push(format!("{} bölüm", self.total_chapters));
        }
        if let Some(s) = label_of(&PUB_STATUSES, &self.status) {
            parts.push(s.to_string());
        }
        parts.join(" · ")
    }
}

/// Katalog alanları (yönetici olmayan kullanıcı düzenlerken gönderilmez; web `save`)
const CATALOG_KEYS: [&str; 14] = [
    "name",
    "englishName",
    "status",
    "format",
    "totalChapters",
    "totalVolumes",
    "malScore",
    "genres",
    "cover",
    "anilistId",
    "malId",
    "malLink",
    "anilistLink",
    "seriesName",
];

/// Kaydetme gövdesi (web `MangaInput`): kimlik, eşitleme zamanı, liste bayrağı, MangaDex kimliği ve
/// dijital okuma zamanı gönderilmez; `include_catalog` yoksa katalog alanları da çıkarılır.
pub fn manga_body(m: &Manga, include_catalog: bool) -> serde_json::Value {
    let mut v = serde_json::to_value(m).expect("manga serileştirilebilir");
    let obj = v.as_object_mut().expect("nesne");
    for k in ["id", "syncedAt", "inMyList", "mangadexId", "digitalReadAt"] {
        obj.remove(k);
    }
    if !include_catalog {
        for k in CATALOG_KEYS {
            obj.remove(k);
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct MangaQuery {
    pub q: String,
    pub status: String,
    pub read_status: String,
    pub genres: Vec<String>,
    pub ptr: bool,
    pub mine: bool,
    pub sort: String,
    pub desc: bool,
    pub page: usize,
    pub count: usize,
}

impl Default for MangaQuery {
    fn default() -> Self {
        Self {
            q: String::new(),
            status: String::new(),
            read_status: String::new(),
            genres: Vec::new(),
            ptr: false,
            mine: false,
            sort: "name".into(),
            desc: false,
            page: 1,
            count: 48,
        }
    }
}

impl MangaQuery {
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut p = Vec::new();
        if !self.q.trim().is_empty() {
            p.push(("q", self.q.trim().to_string()));
        }
        if !self.status.is_empty() {
            p.push(("status", self.status.clone()));
        }
        if !self.read_status.is_empty() {
            p.push(("read-status", self.read_status.clone()));
        }
        for g in &self.genres {
            p.push(("genre", g.clone()));
        }
        if self.ptr {
            p.push(("ptr", "1".into()));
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
pub struct MangaPage {
    pub data: Vec<Manga>,
    pub pagination: ScreenPagination,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReadlistItem {
    pub id: i64,
    pub order_rank: i64,
    pub manga: Manga,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Chapter {
    pub id: i64,
    pub manga_id: i64,
    pub number: f64,
    pub volume: String,
    pub title: String,
    /// "mangadex" (canlı), "upload" (elle eklenen CBZ), "library" (kütüphane eşitlemesi) ya da
    /// eklentinin kaynak kısa adı
    pub source: String,
    pub external_id: String,
    pub page_count: i64,
    /// Kütüphane bölümleri: kütüphane köküne göre CBZ yolu ('<Seri>/<Bölüm N - Başlık>.cbz');
    /// MangaDex bölümlerinde boş
    pub file_path: String,
    pub lang: String,
    pub group_name: String,
    pub published_at: String,
    pub created_at: String,
}

impl Chapter {
    /// "Cilt 3 · Bölüm 12 — Başlık" (web `chapterLabel`)
    pub fn label(&self) -> String {
        let mut s = String::new();
        if !self.volume.is_empty() {
            s.push_str(&format!("Cilt {} · ", self.volume));
        }
        s.push_str(&format!("Bölüm {}", chapter_number_text(self.number)));
        if !self.title.is_empty() {
            s.push_str(&format!(" — {}", self.title));
        }
        s
    }

    /// Bölüm listesindeki alt satır: DİL · grup · N sayfa · tarih
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if !self.lang.is_empty() {
            parts.push(self.lang.to_uppercase());
        }
        if !self.group_name.is_empty() {
            parts.push(self.group_name.clone());
        }
        parts.push(format!("{} sayfa", self.page_count));
        if let Some(d) = self.published_at.get(..10) {
            parts.push(d.to_string());
        }
        parts.join(" · ")
    }
}

/// Aynı dildeki önceki / sonraki bölüm, numaraya göre (web okuyucu `prev`/`next`)
pub fn neighbours(chapters: &[Chapter], current: &Chapter) -> (Option<Chapter>, Option<Chapter>) {
    let mut list: Vec<&Chapter> = chapters.iter().filter(|c| c.lang == current.lang).collect();
    list.sort_by(|a, b| a.number.partial_cmp(&b.number).unwrap_or(std::cmp::Ordering::Equal).then(a.id.cmp(&b.id)));
    let Some(idx) = list.iter().position(|c| c.id == current.id) else { return (None, None) };
    let prev = idx.checked_sub(1).and_then(|i| list.get(i)).map(|c| (*c).clone());
    let next = list.get(idx + 1).map(|c| (*c).clone());
    (prev, next)
}

/// Kaldığın yerden: okunan bölümden sonraki ilk bölüm (web ayrıntı `next`)
pub fn next_to_read<'a>(visible: &[&'a Chapter], chapters_read: i64) -> Option<&'a Chapter> {
    visible.iter().copied().find(|c| c.number > chapters_read as f64)
}

/// Kütüphane eşitlemesinin bir serisinin sonucu (web `LibrarySyncResult`)
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LibrarySyncResult {
    pub manga_id: i64,
    pub manga_name: String,
    pub created: bool,
    pub added: i64,
    pub updated: i64,
    pub removed: i64,
    pub skipped: i64,
}

// ---------- MangaDex (Worker vekili) ----------

/// MangaDex arama sonucu (web `MangaDexHit`)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MangaDexHit {
    pub id: String,
    pub title: String,
    pub mal_id: Option<i64>,
    pub year: Option<i64>,
    pub status: String,
    pub languages: Vec<String>,
    pub cover: String,
}

impl MangaDexHit {
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if let Some(y) = self.year {
            parts.push(y.to_string());
        }
        if !self.status.is_empty() {
            parts.push(self.status.clone());
        }
        let langs: Vec<&str> = self.languages.iter().map(String::as_str).filter(|l| *l == "tr" || *l == "en").collect();
        if !langs.is_empty() {
            parts.push(langs.join("/"));
        }
        parts.join(" · ")
    }
}

#[derive(Deserialize)]
struct MdList<T> {
    #[serde(default = "Vec::new")]
    data: Vec<T>,
    #[serde(default)]
    total: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MdRel {
    #[serde(rename = "type")]
    kind: String,
    attributes: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct MdManga {
    id: String,
    attributes: MdMangaAttrs,
    #[serde(default)]
    relationships: Vec<MdRel>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MdMangaAttrs {
    title: std::collections::BTreeMap<String, String>,
    links: Option<std::collections::BTreeMap<String, String>>,
    year: Option<i64>,
    status: String,
    available_translated_languages: Vec<Option<String>>,
}

#[derive(Deserialize)]
struct MdChapter {
    id: String,
    attributes: MdChapterAttrs,
    #[serde(default)]
    relationships: Vec<MdRel>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MdChapterAttrs {
    chapter: Option<String>,
    volume: Option<String>,
    title: Option<String>,
    translated_language: String,
    pages: i64,
    external_url: Option<String>,
    publish_at: String,
}

#[derive(Deserialize)]
struct MdAtHome {
    #[serde(rename = "baseUrl")]
    base_url: String,
    chapter: MdAtHomeChapter,
}

#[derive(Deserialize)]
struct MdAtHomeChapter {
    hash: String,
    data: Vec<String>,
}

fn rel_attr(rels: &[MdRel], kind: &str, key: &str) -> Option<String> {
    rels.iter().find(|r| r.kind == kind)?.attributes.as_ref()?.get(key)?.as_str().map(str::to_string)
}

fn hits_from(list: Vec<MdManga>, mal_id: Option<i64>) -> Vec<MangaDexHit> {
    let hits: Vec<MangaDexHit> = list
        .into_iter()
        .map(|m| {
            let a = m.attributes;
            let cover = rel_attr(&m.relationships, "cover_art", "fileName")
                .map(|f| format!("https://uploads.mangadex.org/covers/{}/{f}.256.jpg", m.id))
                .unwrap_or_default();
            MangaDexHit {
                title: a.title.get("en").cloned().or_else(|| a.title.values().next().cloned()).unwrap_or_default(),
                mal_id: a.links.as_ref().and_then(|l| l.get("mal")).and_then(|v| v.parse().ok()).filter(|n: &i64| *n > 0),
                year: a.year,
                status: a.status,
                languages: a.available_translated_languages.into_iter().flatten().collect(),
                cover,
                id: m.id,
            }
        })
        .collect();
    // MAL bağlantısı katalogdaki MAL kimliğiyle eşleşen sonuç başa gelir
    match mal_id.filter(|n| *n > 0) {
        Some(mal) => {
            let (mut first, rest): (Vec<_>, Vec<_>) = hits.into_iter().partition(|h| h.mal_id == Some(mal));
            first.extend(rest);
            first
        }
        None => hits,
    }
}

fn chapters_from(list: Vec<MdChapter>) -> Vec<serde_json::Value> {
    list.into_iter()
        .filter(|c| c.attributes.external_url.is_none() && c.attributes.pages > 0)
        .map(|c| {
            let a = c.attributes;
            serde_json::json!({
                "externalId": c.id,
                "number": a.chapter.as_deref().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0),
                "volume": a.volume.unwrap_or_default(),
                "title": a.title.unwrap_or_default(),
                "pageCount": a.pages,
                "lang": a.translated_language,
                "groupName": rel_attr(&c.relationships, "scanlation_group", "name").unwrap_or_default(),
                "publishedAt": a.publish_at,
            })
        })
        .collect()
}

impl ApiClient {
    pub async fn manga_list(&self, q: &MangaQuery) -> Result<MangaPage, AppError> {
        self.get("/manga", &q.params()).await
    }
    pub async fn manga_get(&self, id: i64) -> Result<Manga, AppError> {
        self.get(&format!("/manga/{id}"), &[]).await
    }
    pub async fn manga_genres(&self) -> Result<Vec<String>, AppError> {
        self.get("/manga/genres", &[]).await
    }
    pub async fn manga_create(&self, body: &serde_json::Value) -> Result<Manga, AppError> {
        self.post("/manga", body).await
    }
    pub async fn manga_update(&self, id: i64, body: &serde_json::Value) -> Result<Manga, AppError> {
        self.put(&format!("/manga/{id}"), body).await
    }
    pub async fn manga_remove_mine(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/manga/{id}/mine"), &[]).await?;
        Ok(())
    }
    pub async fn manga_remove(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/manga/{id}"), &[]).await?;
        Ok(())
    }
    /// Okunan bölümü yazar (asla düşürmez)
    pub async fn manga_save_progress(&self, id: i64, chapters_read: i64) -> Result<Manga, AppError> {
        self.put(&format!("/manga/{id}/progress"), &serde_json::json!({ "chaptersRead": chapters_read })).await
    }
    /// Yönetici: AniList'ten gelen katalog alanları (gruplar hâlinde)
    pub async fn manga_sync_batch(&self, items: &[serde_json::Value]) -> Result<i64, AppError> {
        #[derive(Deserialize)]
        struct R {
            #[serde(default)]
            updated: i64,
        }
        let r: R = self.post("/manga/sync-batch", &serde_json::json!({ "items": items })).await?;
        Ok(r.updated)
    }

    // ---- Readlist ----
    pub async fn readlist(&self) -> Result<Vec<ReadlistItem>, AppError> {
        self.get("/readlist", &[]).await
    }
    pub async fn readlist_add(&self, manga_id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.post("/readlist", &serde_json::json!({ "mangaId": manga_id })).await?;
        Ok(())
    }
    pub async fn readlist_reorder(&self, items: &[(i64, i64)]) -> Result<(), AppError> {
        let body: Vec<serde_json::Value> = items.iter().map(|(id, rank)| serde_json::json!({ "id": id, "orderRank": rank })).collect();
        let _: serde_json::Value = self.put("/readlist/order", &body).await?;
        Ok(())
    }
    pub async fn readlist_remove(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/readlist/{id}"), &[]).await?;
        Ok(())
    }

    // ---- Bölümler ----
    pub async fn chapters(&self, manga_id: i64) -> Result<Vec<Chapter>, AppError> {
        self.get(&format!("/manga/{manga_id}/chapters"), &[]).await
    }
    pub async fn chapter_remove(&self, chapter_id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/manga/chapters/{chapter_id}"), &[]).await?;
        Ok(())
    }
    /// Kütüphanedeki bir CBZ'yi kaydeder (yalnızca bilgi; dosya Kiroku'ya gitmez)
    pub async fn chapter_register(&self, manga_id: i64, body: &serde_json::Value) -> Result<Chapter, AppError> {
        self.post(&format!("/manga/{manga_id}/chapters"), body).await
    }
    /// Kütüphane eşitlemesi: bir seri klasörü
    pub async fn library_sync(&self, body: &serde_json::Value) -> Result<LibrarySyncResult, AppError> {
        self.post("/manga/library-sync", body).await
    }
    /// Yönetici: MangaDex başlığını bağlar (boş metin bağı kaldırır)
    pub async fn manga_link_mangadex(&self, manga_id: i64, mangadex_id: &str) -> Result<(), AppError> {
        let _: serde_json::Value =
            self.put(&format!("/manga/{manga_id}/mangadex"), &serde_json::json!({ "mangadexId": mangadex_id })).await?;
        Ok(())
    }
    /// Yönetici: MangaDex bölüm listesini kaydeder; kaydedilen sayı döner
    pub async fn manga_save_mangadex(&self, manga_id: i64, chapters: &[serde_json::Value]) -> Result<i64, AppError> {
        #[derive(Deserialize)]
        struct R {
            #[serde(default)]
            saved: i64,
        }
        let r: R = self.post(&format!("/manga/{manga_id}/chapters/mangadex"), &serde_json::json!({ "chapters": chapters })).await?;
        Ok(r.saved)
    }

    // ---- MangaDex ----
    pub async fn mangadex_search(&self, title: &str, mal_id: Option<i64>) -> Result<Vec<MangaDexHit>, AppError> {
        let r: MdList<MdManga> = self.get("/mangadex/search", &[("title", title.to_string())]).await?;
        Ok(hits_from(r.data, mal_id))
    }
    /// Seçilen dillerdeki tüm bölümler (500'lük sayfalar); yalnızca dış bağlantılı (sayfasız) olanlar atlanır
    pub async fn mangadex_chapters(&self, mangadex_id: &str, langs: &[String]) -> Result<Vec<serde_json::Value>, AppError> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        while offset < 10_000 {
            let mut q: Vec<(&str, String)> = vec![("offset", offset.to_string())];
            q.extend(langs.iter().map(|l| ("lang", l.clone())));
            let r: MdList<MdChapter> = self.get(&format!("/mangadex/manga/{mangadex_id}/feed"), &q).await?;
            let total = r.total;
            out.extend(chapters_from(r.data));
            if offset + 500 >= total {
                break;
            }
            offset += 500;
        }
        Ok(out)
    }
    /// Bölüm sayfalarının adresleri (MangaDex at-home sunucusu, tam kalite)
    pub async fn mangadex_pages(&self, chapter_id: &str) -> Result<Vec<String>, AppError> {
        let r: MdAtHome = self.get(&format!("/mangadex/at-home/{chapter_id}"), &[]).await?;
        Ok(r.chapter.data.iter().map(|f| format!("{}/data/{}/{f}", r.base_url, r.chapter.hash)).collect())
    }
    /// Sayfa görselini Worker'ın görsel vekilinden alır (doğrudan erişilemezse)
    pub async fn mangadex_image(&self, url: &str) -> Result<(Vec<u8>, String), AppError> {
        self.get_bytes("/mangadex/image", &[("url", url.to_string())]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_progress() {
        assert_eq!(pub_status_label("HIATUS"), "Ara verildi");
        assert_eq!(pub_status_label("X"), "X");
        assert_eq!(format_label("NOVEL"), "Light novel");
        assert_eq!(progress_text(3, 0), "3/?");
        assert_eq!(chapter_number_text(12.0), "12");
        assert_eq!(chapter_number_text(12.5), "12.5");
        let c = Chapter { number: 12.0, volume: "3".into(), title: "Son".into(), ..Default::default() };
        assert_eq!(c.label(), "Cilt 3 · Bölüm 12 — Son");
    }

    #[test]
    fn body_drops_catalog_for_users() {
        let m = Manga { id: 4, name: "Berserk".into(), digital_chapter: Some(12.5), score: 9.0, ..Manga::empty() };
        let user = manga_body(&m, false);
        assert!(user.get("name").is_none() && user.get("id").is_none() && user.get("inMyList").is_none());
        assert_eq!(user["digitalChapter"], 12.5);
        assert_eq!(user["score"], 9.0);
        let admin = manga_body(&m, true);
        assert_eq!(admin["name"], "Berserk");
        assert_eq!(admin["format"], "MANGA");
        let none = manga_body(&Manga::default(), false);
        assert!(none["digitalChapter"].is_null());
    }

    #[test]
    fn neighbours_stay_in_language() {
        let ch = |id, n: f64, lang: &str| Chapter { id, number: n, lang: lang.into(), ..Default::default() };
        let list = vec![ch(1, 1.0, "tr"), ch(2, 2.0, "en"), ch(3, 2.0, "tr"), ch(4, 3.0, "tr")];
        let (p, n) = neighbours(&list, &list[2]);
        assert_eq!(p.map(|c| c.id), Some(1));
        assert_eq!(n.map(|c| c.id), Some(4));
        let refs: Vec<&Chapter> = list.iter().filter(|c| c.lang == "tr").collect();
        assert_eq!(next_to_read(&refs, 1).map(|c| c.id), Some(3));
        assert_eq!(next_to_read(&refs, 3), None);
    }

    #[test]
    fn mangadex_mapping() {
        let search: MdList<MdManga> = serde_json::from_str(
            r#"{"data":[
              {"id":"a","attributes":{"title":{"ja-ro":"Other"},"links":null,"year":2001,"status":"ongoing","availableTranslatedLanguages":["en","fr",null]},"relationships":[]},
              {"id":"b","attributes":{"title":{"en":"Berserk"},"links":{"mal":"2"},"year":1989,"status":"ongoing","availableTranslatedLanguages":["tr","en"]},
               "relationships":[{"type":"cover_art","attributes":{"fileName":"c.jpg"}}]}
            ],"total":2}"#,
        )
        .unwrap();
        let hits = hits_from(search.data, Some(2));
        assert_eq!(hits[0].id, "b");
        assert_eq!(hits[0].cover, "https://uploads.mangadex.org/covers/b/c.jpg.256.jpg");
        assert_eq!(hits[0].meta(), "1989 · ongoing · tr/en");
        assert_eq!(hits[1].title, "Other");

        let feed: MdList<MdChapter> = serde_json::from_str(
            r#"{"data":[
              {"id":"11111111-1111-1111-1111-111111111111","attributes":{"chapter":"1.5","volume":null,"title":"Başlangıç","translatedLanguage":"tr","pages":20,"externalUrl":null,"publishAt":"2024-01-02T00:00:00+00:00"},
               "relationships":[{"type":"scanlation_group","attributes":{"name":"Grup"}}]},
              {"id":"x","attributes":{"chapter":"2","translatedLanguage":"en","pages":0,"externalUrl":"https://x","publishAt":""},"relationships":[]}
            ],"total":2}"#,
        )
        .unwrap();
        let chapters = chapters_from(feed.data);
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0]["number"], 1.5);
        assert_eq!(chapters[0]["groupName"], "Grup");
        assert_eq!(chapters[0]["volume"], "");
    }
}
