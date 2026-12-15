//! Kitaplar (web `Services/BookService.ts`): `/books` listesi ve kaydı, ayrıntılar iki ücretsiz
//! kaynaktan: Google Books (Worker üzerinden, `GOOGLE_BOOKS_API_KEY` gerekir) ve Open Library
//! (anahtarsız, doğrudan). Open Library ucu yerel denemeler için `KIROKU_OPENLIBRARY_URL` ile
//! değiştirilebilir.
//!
//! - Liste: `q` (ad/yazar/ISBN), `read-status` (`NONE` = durum yok), `language`, `genre`
//!   (tekrarlanır), `ptr=1`, `mine=1`, `sort`, `order`, `page`, `count`.
//! - `PUT` kullanıcının okuma verisini yazar; admin katalog alanlarını da değiştirebilir.
//! - `DELETE /{id}/mine` listeden çıkarır, `DELETE /{id}` (admin) katalogdan siler.

use serde::{Deserialize, Serialize};

use super::ApiClient;
use super::screen::ScreenPagination;
use crate::error::AppError;

const OPEN_LIBRARY: &str = "https://openlibrary.org";

fn open_library() -> String {
    std::env::var("KIROKU_OPENLIBRARY_URL").ok().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| OPEN_LIBRARY.to_string())
}

/// Okuma durumları (web `BOOK_STATUS_LABEL`, aynı sıra)
pub const READ_STATUSES: [(&str, &str); 5] =
    [("READING", "Okuyorum"), ("COMPLETED", "Bitirdim"), ("PAUSED", "Ara verdim"), ("DROPPED", "Bıraktım"), ("PLANNING", "Okuyacağım")];

/// Web `LANGUAGE_LABEL`
pub const LANGUAGES: [(&str, &str); 8] = [
    ("tr", "Türkçe"),
    ("en", "İngilizce"),
    ("de", "Almanca"),
    ("fr", "Fransızca"),
    ("es", "İspanyolca"),
    ("it", "İtalyanca"),
    ("ru", "Rusça"),
    ("ja", "Japonca"),
];

pub fn read_status_label(s: &str) -> Option<&'static str> {
    READ_STATUSES.iter().find(|(k, _)| *k == s).map(|(_, v)| *v)
}

/// Bilinmeyen dil kodu olduğu gibi gösterilir (web `LANGUAGE_LABEL[x] ?? x`)
pub fn language_label(code: &str) -> String {
    LANGUAGES.iter().find(|(k, _)| *k == code).map(|(_, v)| v.to_string()).unwrap_or_else(|| code.to_string())
}

/// "2016-05-12" → "2016"
pub fn year_of(date: &str) -> &str {
    date.get(..4).unwrap_or(date)
}

/// "120/300", toplam bilinmiyorsa "120/?"
pub fn pages_text(read: i64, total: i64) -> String {
    if total > 0 { format!("{read}/{total}") } else { format!("{read}/?") }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub subtitle: String,
    pub authors: Vec<String>,
    pub publisher: String,
    pub published_date: String,
    pub page_count: i64,
    pub isbn: String,
    pub language: String,
    pub genres: Vec<String>,
    pub description: String,
    pub cover: String,
    pub google_id: String,
    pub open_library_key: String,
    pub google_link: String,
    pub open_library_link: String,
    pub score: f64,
    pub read_status: String,
    pub pages_read: i64,
    pub plan_to_read: bool,
    pub notes: String,
    pub started_at: String,
    pub finished_at: String,
    pub in_my_list: bool,
}

impl Book {
    /// Kartın alt satırı: yazarlar · yıl
    pub fn subline(&self) -> String {
        [self.authors.join(", "), year_of(&self.published_date).to_string()]
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub fn progress(&self) -> f64 {
        if self.page_count > 0 { (self.pages_read as f64 / self.page_count as f64).min(1.0) } else { 0.0 }
    }

    /// Arama sonucu ve editör özeti: yazarlar · yıl · N sayfa (· dil)
    pub fn summary(&self, with_language: bool) -> String {
        let mut parts = vec![self.authors.join(", "), year_of(&self.published_date).to_string()];
        if self.page_count > 0 {
            parts.push(format!("{} sayfa", self.page_count));
        }
        if with_language && !self.language.is_empty() {
            parts.push(language_label(&self.language));
        }
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

/// Kaydetme gövdesi; `include_catalog` yoksa yalnızca kullanıcı alanları gönderilir (web: yönetici
/// olmayan kullanıcı düzenlerken katalog anahtarları silinir).
pub fn book_body(b: &Book, include_catalog: bool) -> serde_json::Value {
    let mut v = serde_json::json!({
        "score": b.score,
        "readStatus": b.read_status,
        "pagesRead": b.pages_read,
        "planToRead": b.plan_to_read,
        "notes": b.notes,
        "startedAt": b.started_at,
        "finishedAt": b.finished_at,
    });
    if include_catalog {
        let m = v.as_object_mut().expect("nesne");
        for (k, val) in [
            ("title", serde_json::json!(b.title)),
            ("subtitle", serde_json::json!(b.subtitle)),
            ("authors", serde_json::json!(b.authors)),
            ("publisher", serde_json::json!(b.publisher)),
            ("publishedDate", serde_json::json!(b.published_date)),
            ("pageCount", serde_json::json!(b.page_count)),
            ("isbn", serde_json::json!(b.isbn)),
            ("language", serde_json::json!(b.language)),
            ("genres", serde_json::json!(b.genres)),
            ("description", serde_json::json!(b.description)),
            ("cover", serde_json::json!(b.cover)),
            ("googleId", serde_json::json!(b.google_id)),
            ("openLibraryKey", serde_json::json!(b.open_library_key)),
        ] {
            m.insert(k.into(), val);
        }
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookQuery {
    pub q: String,
    pub read_status: String,
    pub language: String,
    pub genres: Vec<String>,
    pub ptr: bool,
    pub mine: bool,
    pub sort: String,
    pub desc: bool,
    pub page: usize,
    pub count: usize,
}

impl Default for BookQuery {
    fn default() -> Self {
        Self {
            q: String::new(),
            read_status: String::new(),
            language: String::new(),
            genres: Vec::new(),
            ptr: false,
            mine: false,
            sort: "title".into(),
            desc: false,
            page: 1,
            count: 48,
        }
    }
}

impl BookQuery {
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut p = Vec::new();
        if !self.q.trim().is_empty() {
            p.push(("q", self.q.trim().to_string()));
        }
        if !self.read_status.is_empty() {
            p.push(("read-status", self.read_status.clone()));
        }
        if !self.language.is_empty() {
            p.push(("language", self.language.clone()));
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
pub struct BookPage {
    pub data: Vec<Book>,
    pub pagination: ScreenPagination,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BookSource {
    Google,
    #[serde(rename = "openlibrary")]
    OpenLibrary,
}

impl BookSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google Books",
            Self::OpenLibrary => "Open Library",
        }
    }
}

/// İki kaynaktan birinin arama sonucu, katalog alanlarına çevrilmiş olarak
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BookHit {
    pub source: BookSource,
    #[serde(flatten)]
    pub book: Book,
}

impl BookHit {
    pub fn key(&self) -> String {
        match self.source {
            BookSource::Google => format!("g-{}", self.book.google_id),
            BookSource::OpenLibrary => format!("o-{}", self.book.open_library_key),
        }
    }
}

/// 10 ya da 13 haneli ISBN (tire ve boşluklar yok sayılır)
pub fn is_isbn(q: &str) -> bool {
    let d: String = q.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    let n = d.len();
    (n == 13 && d.chars().all(|c| c.is_ascii_digit()))
        || (n == 10 && d[..9].chars().all(|c| c.is_ascii_digit()) && d[9..].chars().all(|c| c.is_ascii_digit() || c == 'X' || c == 'x'))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OlDoc {
    key: String,
    title: String,
    subtitle: Option<String>,
    author_name: Vec<String>,
    first_publish_year: Option<i64>,
    publisher: Vec<String>,
    number_of_pages_median: Option<i64>,
    isbn: Vec<String>,
    language: Vec<String>,
    subject: Vec<String>,
    cover_i: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct OlSearch {
    docs: Vec<OlDoc>,
}

fn ol_lang(code: &str) -> String {
    match code {
        "tur" => "tr",
        "eng" => "en",
        "ger" => "de",
        "fre" => "fr",
        "spa" => "es",
        "ita" => "it",
        "rus" => "ru",
        "jpn" => "ja",
        "ara" => "ar",
        "per" => "fa",
        other => other,
    }
    .to_string()
}

fn from_open_library(d: OlDoc) -> BookHit {
    let lang = if d.language.iter().any(|l| l == "tur") { Some("tur".to_string()) } else { d.language.first().cloned() };
    BookHit {
        source: BookSource::OpenLibrary,
        book: Book {
            open_library_key: d.key,
            title: d.title,
            subtitle: d.subtitle.unwrap_or_default(),
            authors: d.author_name,
            publisher: d.publisher.into_iter().next().unwrap_or_default(),
            published_date: d.first_publish_year.map(|y| y.to_string()).unwrap_or_default(),
            page_count: d.number_of_pages_median.unwrap_or(0),
            isbn: d.isbn.iter().find(|i| i.len() == 13).or(d.isbn.first()).cloned().unwrap_or_default(),
            language: lang.map(|l| ol_lang(&l)).unwrap_or_default(),
            genres: d.subject.into_iter().take(5).collect(),
            cover: d.cover_i.map(|c| format!("https://covers.openlibrary.org/b/id/{c}-L.jpg")).unwrap_or_default(),
            ..Default::default()
        },
    }
}

fn ol_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))
}

/// Open Library araması (en çok 15 sonuç; ISBN ise `isbn=` ile)
pub async fn search_open_library(q: &str) -> Result<Vec<BookHit>, AppError> {
    let fields = "key,title,subtitle,author_name,first_publish_year,publisher,number_of_pages_median,isbn,language,subject,cover_i";
    let digits: String = q.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    let (k, v) = if is_isbn(q) { ("isbn", digits) } else { ("q", q.to_string()) };
    let res = ol_client()?
        .get(format!("{}/search.json", open_library()))
        .query(&[("fields", fields), ("limit", "15"), (k, v.as_str())])
        .send()
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;
    if !res.status().is_success() {
        return Err(AppError::Api(format!("Open Library yanıt vermedi ({})", res.status().as_u16())));
    }
    let body: OlSearch = res.json().await.map_err(|e| AppError::Decode(e.to_string()))?;
    Ok(body.docs.into_iter().map(from_open_library).collect())
}

/// Eserin özeti (arama sonuçlarında yok); alınamazsa boş
pub async fn open_library_description(key: &str) -> String {
    let Ok(client) = ol_client() else { return String::new() };
    let Ok(res) = client.get(format!("{}{key}.json", open_library())).send().await else { return String::new() };
    if !res.status().is_success() {
        return String::new();
    }
    let Ok(v) = res.json::<serde_json::Value>().await else { return String::new() };
    let d = description_of(&v);
    tracing::debug!(key, chars = d.chars().count(), "Open Library özeti");
    d
}

fn description_of(v: &serde_json::Value) -> String {
    match v.get("description") {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(o) => o.get("value").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
        None => String::new(),
    }
}

impl ApiClient {
    pub async fn book_list(&self, q: &BookQuery) -> Result<BookPage, AppError> {
        self.get("/books", &q.params()).await
    }
    pub async fn book_get(&self, id: i64) -> Result<Book, AppError> {
        self.get(&format!("/books/{id}"), &[]).await
    }
    pub async fn book_genres(&self) -> Result<Vec<String>, AppError> {
        self.get("/books/genres", &[]).await
    }
    pub async fn book_create(&self, body: &serde_json::Value) -> Result<Book, AppError> {
        self.post("/books", body).await
    }
    pub async fn book_update(&self, id: i64, body: &serde_json::Value) -> Result<Book, AppError> {
        self.put(&format!("/books/{id}"), body).await
    }
    pub async fn book_remove_mine(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/books/{id}/mine"), &[]).await?;
        Ok(())
    }
    pub async fn book_remove(&self, id: i64) -> Result<(), AppError> {
        let _: serde_json::Value = self.delete(&format!("/books/{id}"), &[]).await?;
        Ok(())
    }
    pub async fn google_books_search(&self, q: &str) -> Result<Vec<BookHit>, AppError> {
        self.get("/google-books/search", &[("q", q.to_string())]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbn_detection() {
        assert!(is_isbn("978-605-09-1234-5"));
        assert!(is_isbn("975080123X"));
        assert!(!is_isbn("Tutunamayanlar"));
        assert!(!is_isbn("12345"));
    }

    #[test]
    fn open_library_mapping_prefers_turkish_and_isbn13() {
        let d: OlDoc = serde_json::from_value(serde_json::json!({
            "key": "/works/OL1W", "title": "Tutunamayanlar", "author_name": ["Oğuz Atay"],
            "first_publish_year": 1972, "number_of_pages_median": 724,
            "isbn": ["9750800001", "9789750800001"], "language": ["eng", "tur"],
            "subject": ["a", "b", "c", "d", "e", "f"], "cover_i": 42
        }))
        .unwrap();
        let h = from_open_library(d);
        assert_eq!(h.source, BookSource::OpenLibrary);
        assert_eq!(h.book.language, "tr");
        assert_eq!(h.book.isbn, "9789750800001");
        assert_eq!(h.book.genres.len(), 5);
        assert_eq!(h.book.cover, "https://covers.openlibrary.org/b/id/42-L.jpg");
        assert_eq!(h.book.summary(true), "Oğuz Atay · 1972 · 724 sayfa · Türkçe");
    }

    #[test]
    fn google_hit_parses_with_source() {
        let h: BookHit = serde_json::from_value(serde_json::json!({
            "source": "google", "googleId": "abc", "title": "X", "authors": ["Y"], "pageCount": 10
        }))
        .unwrap();
        assert_eq!(h.source, BookSource::Google);
        assert_eq!(h.key(), "g-abc");
        assert_eq!(h.book.page_count, 10);
    }

    #[test]
    fn description_shapes() {
        assert_eq!(description_of(&serde_json::json!({"description": " a "})), "a");
        assert_eq!(description_of(&serde_json::json!({"description": {"value": "b"}})), "b");
        assert_eq!(description_of(&serde_json::json!({})), "");
    }

    #[test]
    fn body_and_params() {
        let b = Book { title: "T".into(), pages_read: 5, ..Default::default() };
        assert!(book_body(&b, false).get("title").is_none());
        assert_eq!(book_body(&b, true)["title"], "T");
        let q = BookQuery { language: "tr".into(), ptr: true, ..Default::default() };
        let p = q.params();
        assert!(p.contains(&("language", "tr".into())));
        assert!(p.contains(&("ptr", "1".into())));
        assert!(p.contains(&("sort", "title".into())));
        assert_eq!(year_of("2016-05-12"), "2016");
        assert_eq!(pages_text(3, 0), "3/?");
    }
}
