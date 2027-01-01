//! Kullanıcının kendi manga kütüphanesi (Kiroku dışında; web `lib/library.ts`, `lib/cbz.ts`).
//!
//! Kiroku'da kayıtlı kütüphane bölümleri, kütüphane köküne göre bir dosya yolu taşır:
//! `<Seri Adı>/<Chapter N - Başlık>.cbz`. Masaüstü uygulaması CBZ'yi doğrudan açar:
//!
//! - `webdav`: WebDAV kök adresi (+ isteğe bağlı Basic kullanıcı/şifre). Listeleme `PROPFIND`.
//! - `http`: Caddy `file_server browse` JSON listeleri (`Accept: application/json`), dosyalar GET.
//! - `local`: bilgisayardaki bir klasör (web'de sekmeye özel seçilen klasör; masaüstünde yol
//!   tercihlerde kalıcı olarak saklanır).
//!
//! Adres, kullanıcı adı ve klasör yolu yerel tercihlerde, şifre işletim sisteminin kimlik
//! deposunda (Windows Kimlik Bilgileri Yöneticisi) durur. Hiçbiri Kiroku Worker'ına gönderilmez
//! ve loglara yazılmaz; loglara yalnızca durum kodları gider.
//!
//! CBZ sayfaları yeniden kodlanmadan (orijinal JPEG/PNG/WebP/GIF baytları) gösterilir.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};

/// Kimlik deposundaki şifrenin anahtarı
pub const PASSWORD_KEY: &str = "manga-library-password";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryKind {
    #[default]
    Webdav,
    Http,
    Local,
}

impl LibraryKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Webdav => "webdav",
            Self::Http => "http",
            Self::Local => "local",
        }
    }
    pub fn from_key(k: &str) -> Self {
        match k {
            "http" => Self::Http,
            "local" => Self::Local,
            _ => Self::Webdav,
        }
    }
}

/// Yerel tercihlerde saklanan kısım (şifre hariç)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryConfig {
    pub kind: LibraryKind,
    pub url: String,
    pub username: String,
    /// Yerel klasör (kind = local)
    pub local_path: String,
}

/// Şifresiyle birlikte erişim bilgisi. `Debug` şifreyi göstermez.
#[derive(Clone, PartialEq)]
pub struct LibraryAccess {
    pub config: LibraryConfig,
    pub password: String,
}

impl std::fmt::Debug for LibraryAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryAccess").field("config", &self.config).field("password", &"<gizli>").finish()
    }
}

/// Web `LibraryError`: ayar eksik/yanlış, klasör seçilmedi ya da dosya yok
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LibraryError {
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Pick(String),
    #[error("{0}")]
    Missing(String),
    #[error("{0}")]
    Archive(String),
}

/// '<Seri>/<Chapter N - Başlık>.cbz'; dosya adlarında güvensiz karakterler boşluk olur (web `libraryPath`)
pub fn library_path(series: &str, number: f64, title: &str) -> String {
    fn seg(s: &str) -> String {
        let cleaned: String = s.chars().map(|c| if (c as u32) < 0x20 || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
        let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        let t = collapsed.trim_start_matches('.').trim_end_matches(['.', ' ']);
        let t: String = t.chars().take(120).collect();
        if t.is_empty() { "untitled".into() } else { t }
    }
    let n = crate::api::manga::chapter_number_text(number);
    let name = if title.is_empty() { format!("Chapter {n}") } else { format!("Chapter {n} - {title}") };
    format!("{}/{}.cbz", seg(series), seg(&name))
}

/// Dosya adından bölüm numarası ve başlık: 'Bölüm 12 - Başlık.cbz', 'Chapter 12.5.cbz', 'Seri 012.cbz'
/// (web `parseChapterFile`)
pub fn parse_chapter_file(file: &str) -> (f64, String) {
    let base = file.rsplit('/').next().unwrap_or(file);
    let base = strip_ext_ci(base, ".cbz").trim();
    let lower = base.to_lowercase();
    // Önce anahtar kelimeden sonraki sayı
    let keywords = ["bölüm", "bolum", "bölum", "bolüm", "chapter", "chap", "ch.", "ch", "ep.", "ep"];
    let mut found: Option<(usize, usize)> = None; // (sayının başı, eşleşmenin sonu)
    'outer: for (i, _) in lower.char_indices() {
        for kw in keywords {
            if lower[i..].starts_with(kw) {
                let mut j = i + kw.len();
                let rest = &lower[j..];
                let skip = rest.len() - rest.trim_start_matches([' ', '#']).len();
                j += skip;
                if let Some((len, _)) = number_at(&lower[j..]) {
                    found = Some((j, j + len));
                    break 'outer;
                }
            }
        }
    }
    // Yoksa son sayı
    if found.is_none() {
        let bytes = lower.as_bytes();
        let mut end = None;
        for i in (0..bytes.len()).rev() {
            if bytes[i].is_ascii_digit() {
                end = Some(i + 1);
                break;
            }
        }
        if let Some(e) = end {
            let mut s = e;
            while s > 0
                && (bytes[s - 1].is_ascii_digit()
                    || ((bytes[s - 1] == b'.' || bytes[s - 1] == b',') && s >= 2 && bytes[s - 2].is_ascii_digit()))
            {
                s -= 1;
            }
            found = Some((s, e));
        }
    }
    let Some((start, end)) = found else { return (0.0, base.to_string()) };
    let number: f64 = lower[start..end].replace(',', ".").parse().unwrap_or(0.0);
    let after = base[end..].trim_start_matches([' ', '-', '–', '—', ':', '.', '_']).trim().to_string();
    (number, after)
}

/// Metnin başındaki "12", "12.5", "12,5" sayısı: (bayt uzunluğu, değer)
fn number_at(s: &str) -> Option<(usize, f64)> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    if i + 1 < b.len() && (b[i] == b'.' || b[i] == b',') && b[i + 1].is_ascii_digit() {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
    }
    s[..i].replace(',', ".").parse().ok().map(|v| (i, v))
}

fn strip_ext_ci<'a>(s: &'a str, ext: &str) -> &'a str {
    if s.len() >= ext.len() && s[s.len() - ext.len()..].eq_ignore_ascii_case(ext) { &s[..s.len() - ext.len()] } else { s }
}

/// Klasördeki series.json'dan kimlikler (web `parseSeriesJson`)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesMeta {
    pub anilist_id: Option<i64>,
    pub mal_id: Option<i64>,
    pub name: Option<String>,
}

pub fn parse_series_json(text: &str) -> SeriesMeta {
    let Ok(serde_json::Value::Object(j)) = serde_json::from_str::<serde_json::Value>(text) else { return SeriesMeta::default() };
    let id = |keys: &[&str]| {
        keys.iter().find_map(|k| {
            let v = j.get(*k)?;
            let n = v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))?;
            (n > 0).then_some(n)
        })
    };
    let name = j.get("name").and_then(|v| v.as_str()).or_else(|| j.get("title").and_then(|v| v.as_str())).map(|s| s.trim().to_string());
    SeriesMeta {
        anilist_id: id(&["anilist_id", "al_id", "anilistId"]),
        mal_id: id(&["mal_id", "malId"]),
        name: name.filter(|n| !n.is_empty()),
    }
}

// ---------- okuma ----------

fn http() -> Result<reqwest::Client, LibraryError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| LibraryError::Config(format!("HTTP istemcisi kurulamadı: {e}")))
}

fn dav_url(base: &str, path: &str) -> String {
    let segs: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(encode_segment).collect();
    format!("{}/{}", base.trim_end_matches('/'), segs.join("/"))
}

fn encode_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~!*'()".contains(b) {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn authed(req: reqwest::RequestBuilder, a: &LibraryAccess) -> reqwest::RequestBuilder {
    if a.config.username.is_empty() { req } else { req.basic_auth(&a.config.username, Some(&a.password)) }
}

fn local_root(a: &LibraryAccess) -> Result<PathBuf, LibraryError> {
    if a.config.local_path.trim().is_empty() {
        return Err(LibraryError::Pick("Yerel kütüphane klasörü seçilmedi".into()));
    }
    Ok(PathBuf::from(a.config.local_path.trim()))
}

/// Kök altındaki göreli yolu güvenle birleştirir ('..' ve mutlak parçalar reddedilir)
fn join_relative(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    for seg in rel.split('/').filter(|s| !s.is_empty()) {
        if seg == "." || seg == ".." || seg.contains('\\') || seg.contains(':') {
            return None;
        }
        p.push(seg);
    }
    Some(p)
}

/// Kütüphanedeki bir dosyayı okur (web `readLibraryFile`)
pub async fn read_file(a: &LibraryAccess, path: &str) -> Result<Vec<u8>, LibraryError> {
    match a.config.kind {
        LibraryKind::Local => {
            let root = local_root(a)?;
            let full = join_relative(&root, path).ok_or_else(|| LibraryError::Missing(format!("Geçersiz dosya yolu: {path}")))?;
            std::fs::read(&full).map_err(|_| LibraryError::Missing(format!("Dosya seçilen klasörde bulunamadı: {path}")))
        }
        LibraryKind::Webdav | LibraryKind::Http => {
            if a.config.url.trim().is_empty() {
                return Err(LibraryError::Config("Kütüphane adresi ayarlanmadı".into()));
            }
            let res = authed(http()?.get(dav_url(&a.config.url, path)), a).send().await.map_err(|e| {
                tracing::warn!(err = %e.without_url(), "kütüphane sunucusuna ulaşılamadı");
                LibraryError::Config("Kütüphane sunucusuna ulaşılamadı (adresi kontrol et)".into())
            })?;
            let status = res.status().as_u16();
            tracing::debug!(status, "kütüphane dosyası");
            match status {
                401 | 403 => Err(LibraryError::Config("Kütüphane sunucusu girişi reddetti".into())),
                404 => Err(LibraryError::Missing(format!("Dosya bulunamadı: {path}"))),
                s if !(200..300).contains(&s) => Err(LibraryError::Config(format!("Kütüphane sunucusu hatası ({s})"))),
                _ => res.bytes().await.map(|b| b.to_vec()).map_err(|_| LibraryError::Config("Dosya indirilirken bağlantı kesildi".into())),
            }
        }
    }
}

/// Bir klasördeki girdi
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryEntry {
    pub name: String,
    pub is_dir: bool,
}

/// PROPFIND (Depth: 1) yanıtından girdiler; klasörün kendisi ve gizli adlar atlanır
pub fn parse_propfind(xml: &str, self_path: &str) -> Result<Vec<LibraryEntry>, LibraryError> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| LibraryError::Config("WebDAV yanıtı okunamadı".into()))?;
    let me = percent_decode(self_path).trim_end_matches('/').to_string();
    let mut out = Vec::new();
    for r in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "response" && n.tag_name().namespace() == Some("DAV:")) {
        let href = r
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "href")
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string();
        // Tam adres de gelebilir: yalnızca yol kısmı
        let path = match href.find("://") {
            Some(i) => href[i + 3..].find('/').map(|j| href[i + 3 + j..].to_string()).unwrap_or_default(),
            None => href,
        };
        let path = percent_decode(&path).trim_end_matches('/').to_string();
        if path == me {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let is_dir = r.descendants().any(|n| n.is_element() && n.tag_name().name() == "collection");
        out.push(LibraryEntry { name, is_dir });
    }
    Ok(out)
}

/// Caddy `file_server browse` JSON listesi
pub fn parse_caddy_listing(body: &[u8]) -> Result<Vec<LibraryEntry>, LibraryError> {
    #[derive(Deserialize)]
    struct E {
        #[serde(default)]
        name: String,
        #[serde(default)]
        is_dir: bool,
    }
    let list: Vec<E> = serde_json::from_slice(body)
        .map_err(|_| LibraryError::Config("Sunucu JSON dizin listesi döndürmedi (Caddy file_server browse bekleniyor)".into()))?;
    Ok(list
        .into_iter()
        .map(|e| LibraryEntry { name: e.name.trim_end_matches('/').to_string(), is_dir: e.is_dir })
        .filter(|e| !e.name.is_empty() && !e.name.starts_with('.'))
        .collect())
}

async fn list_dir(a: &LibraryAccess, path: &str) -> Result<Vec<LibraryEntry>, LibraryError> {
    match a.config.kind {
        LibraryKind::Local => {
            let root = local_root(a)?;
            let dir = join_relative(&root, path).ok_or_else(|| LibraryError::Missing(format!("Geçersiz yol: {path}")))?;
            let rd = std::fs::read_dir(&dir).map_err(|_| LibraryError::Pick(format!("Klasör okunamadı: {}", dir.display())))?;
            Ok(rd
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    (!name.starts_with('.')).then(|| LibraryEntry { is_dir: e.file_type().map(|t| t.is_dir()).unwrap_or(false), name })
                })
                .collect())
        }
        LibraryKind::Webdav | LibraryKind::Http => {
            if a.config.url.trim().is_empty() {
                return Err(LibraryError::Config("Kütüphane adresi ayarlanmadı".into()));
            }
            let mut url = dav_url(&a.config.url, path);
            if !url.ends_with('/') {
                url.push('/');
            }
            let client = http()?;
            let req = if a.config.kind == LibraryKind::Webdav {
                client
                    .request(reqwest::Method::from_bytes(b"PROPFIND").expect("yöntem"), &url)
                    .header("Depth", "1")
                    .header("Content-Type", "application/xml")
                    .body(r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#)
            } else {
                client.get(&url).header("Accept", "application/json")
            };
            let res = authed(req, a).send().await.map_err(|e| {
                tracing::warn!(err = %e.without_url(), "kütüphane listelenemedi");
                LibraryError::Config("Kütüphane sunucusuna ulaşılamadı (adresi kontrol et)".into())
            })?;
            let status = res.status().as_u16();
            tracing::debug!(status, "kütüphane listesi");
            if status == 401 || status == 403 {
                return Err(LibraryError::Config("Kütüphane sunucusu girişi reddetti".into()));
            }
            if !(200..300).contains(&status) {
                return Err(LibraryError::Config(format!("Kütüphane listelenemedi ({status})")));
            }
            let body = res.bytes().await.map_err(|_| LibraryError::Config("Liste alınırken bağlantı kesildi".into()))?;
            if a.config.kind == LibraryKind::Webdav {
                let self_path = match url.find("://") {
                    Some(i) => url[i + 3..].find('/').map(|j| url[i + 3 + j..].to_string()).unwrap_or_default(),
                    None => url.clone(),
                };
                parse_propfind(&String::from_utf8_lossy(&body), &self_path)
            } else {
                parse_caddy_listing(&body)
            }
        }
    }
}

/// Kökteki seri klasörü, içindeki *.cbz dosyaları ve series.json kimlikleri
#[derive(Debug, Clone, PartialEq)]
pub struct LibrarySeries {
    pub series: String,
    pub files: Vec<String>,
    pub meta: SeriesMeta,
}

/// Kütüphanedeki seriler (web `listLibrary`); `on_series(done, total)` ilerleme bildirir
pub async fn list_library(a: &LibraryAccess, mut on_series: impl FnMut(usize, usize)) -> Result<Vec<LibrarySeries>, LibraryError> {
    let folders: Vec<LibraryEntry> = list_dir(a, "").await?.into_iter().filter(|e| e.is_dir).collect();
    let mut out = Vec::new();
    for (i, f) in folders.iter().enumerate() {
        let entries = list_dir(a, &f.name).await?;
        let mut files: Vec<String> = entries
            .iter()
            .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".cbz"))
            .map(|e| format!("{}/{}", f.name, e.name))
            .collect();
        files.sort_by(|x, y| natural_cmp(x, y));
        let meta = match entries.iter().find(|e| !e.is_dir && e.name.eq_ignore_ascii_case("series.json")) {
            Some(j) => read_file(a, &format!("{}/{}", f.name, j.name))
                .await
                .map(|b| parse_series_json(&String::from_utf8_lossy(&b)))
                .unwrap_or_default(),
            None => SeriesMeta::default(),
        };
        out.push(LibrarySeries { series: f.name.clone(), files, meta });
        on_series(i + 1, folders.len());
    }
    Ok(out)
}

// ---------- CBZ ----------

/// Sayfa olarak gösterilen görseller (uygulamanın görsel çözücüsünün desteklediği biçimler)
const IMAGE_EXT: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];

fn mime_for(name: &str) -> &'static str {
    match name.rsplit('.').next().map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CbzPage {
    pub name: String,
    pub data: Vec<u8>,
}

impl CbzPage {
    /// `<img>` için data adresi (baytlar olduğu gibi)
    pub fn data_url(&self) -> String {
        data_url(mime_for(&self.name), &self.data)
    }
}

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CbzContent {
    pub pages: Vec<CbzPage>,
    pub comic_info: BTreeMap<String, String>,
}

/// CBZ'yi açar: sayfalar doğal sırada (2 < 10), ComicInfo.xml alanları (web `openCbz`)
pub fn open_cbz(bytes: &[u8]) -> Result<CbzContent, LibraryError> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| LibraryError::Archive("Dosya geçerli bir CBZ (zip) değil".into()))?;
    let mut pages = Vec::new();
    let mut comic_info = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|_| LibraryError::Archive("CBZ içindeki bir dosya okunamadı".into()))?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().map(|n| n.to_string()).unwrap_or_default();
        let file = name.rsplit('/').next().unwrap_or(&name).to_string();
        if name.starts_with("__MACOSX/") || file.starts_with('.') {
            continue;
        }
        let ext = file.rsplit('.').next().map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        let is_image = file.contains('.') && IMAGE_EXT.contains(&ext.as_str());
        let is_info = file.eq_ignore_ascii_case("comicinfo.xml");
        if !is_image && !is_info {
            continue;
        }
        let mut data = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut data).map_err(|_| LibraryError::Archive(format!("CBZ içindeki {file} açılamadı")))?;
        if is_info {
            if let Ok(doc) = roxmltree::Document::parse(&String::from_utf8_lossy(&data)) {
                for el in doc.root_element().children().filter(|n| n.is_element()) {
                    comic_info.insert(el.tag_name().name().to_string(), el.text().unwrap_or("").trim().to_string());
                }
            }
        } else if !data.is_empty() {
            pages.push(CbzPage { name, data });
        }
    }
    pages.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(CbzContent { pages, comic_info })
}

/// Sayıları sayı olarak karşılaştıran, büyük/küçük harf duyarsız sıralama (web `Intl.Collator({ numeric: true })`)
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() {
                Some((kind, buf)) if *kind == d => buf.push(c),
                _ => out.push((d, c.to_string())),
            }
        }
        out
    }
    let (ca, cb) = (chunks(a), chunks(b));
    for (x, y) in ca.iter().zip(cb.iter()) {
        let ord = match (x.0, y.0) {
            (true, true) => {
                let (tx, ty) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
                tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty))
            }
            _ => x.1.to_lowercase().cmp(&y.1.to_lowercase()),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ca.len().cmp(&cb.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    pub(crate) fn make_cbz(names: &[&str], comic_info: Option<&str>) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for n in names {
                w.start_file(*n, opts).unwrap();
                w.write_all(b"\xff\xd8\xff\xe0 fake").unwrap();
            }
            if let Some(ci) = comic_info {
                w.start_file("ComicInfo.xml", opts).unwrap();
                w.write_all(ci.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn library_paths_are_safe() {
        assert_eq!(library_path("One Piece", 12.0, ""), "One Piece/Chapter 12.cbz");
        assert_eq!(library_path("A/B: C?", 1.5, "Son."), "A B C/Chapter 1.5 - Son.cbz");
        assert_eq!(library_path("...", 1.0, ""), "untitled/Chapter 1.cbz");
    }

    #[test]
    fn chapter_file_names() {
        assert_eq!(parse_chapter_file("Seri/Bölüm 12 - Başlık.cbz"), (12.0, "Başlık".into()));
        assert_eq!(parse_chapter_file("Chapter 12.5.cbz"), (12.5, String::new()));
        assert_eq!(parse_chapter_file("Berserk 012.cbz"), (12.0, String::new()));
        assert_eq!(parse_chapter_file("ch.3 - Yolculuk.CBZ"), (3.0, "Yolculuk".into()));
        assert_eq!(parse_chapter_file("Özel.cbz"), (0.0, "Özel".into()));
    }

    #[test]
    fn series_json_ids() {
        let m = parse_series_json(r#"{"mal_id": 171196, "name": " Seri ", "anilist_id": "55"}"#);
        assert_eq!(m, SeriesMeta { anilist_id: Some(55), mal_id: Some(171196), name: Some("Seri".into()) });
        assert_eq!(parse_series_json("bozuk"), SeriesMeta::default());
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["p10.jpg", "p2.jpg", "P1.jpg", "p02b.jpg"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["P1.jpg", "p2.jpg", "p02b.jpg", "p10.jpg"]);
    }

    #[test]
    fn cbz_pages_and_comic_info() {
        let bytes = make_cbz(
            &["10.jpg", "2.png", "__MACOSX/2.png", ".hidden.jpg", "notes.txt", "x/1.webp"],
            Some("<ComicInfo><Number>7</Number><Title>Başlık</Title><LanguageISO>EN</LanguageISO></ComicInfo>"),
        );
        let c = open_cbz(&bytes).unwrap();
        let names: Vec<&str> = c.pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["2.png", "10.jpg", "x/1.webp"]);
        assert_eq!(c.comic_info.get("Number").map(String::as_str), Some("7"));
        assert!(c.pages[0].data_url().starts_with("data:image/png;base64,"));
        assert!(open_cbz(b"zip degil").is_err());
    }

    #[test]
    fn propfind_and_caddy_listings() {
        let xml = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:">
          <D:response><D:href>/dav/Manga/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response>
          <D:response><D:href>/dav/Manga/One%20Piece/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response>
          <D:response><D:href>https://h/dav/Manga/a.cbz</D:href><D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat></D:response>
          <D:response><D:href>/dav/Manga/.gizli</D:href><D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat></D:response>
        </D:multistatus>"#;
        let e = parse_propfind(xml, "/dav/Manga/").unwrap();
        assert_eq!(e, vec![LibraryEntry { name: "One Piece".into(), is_dir: true }, LibraryEntry { name: "a.cbz".into(), is_dir: false }]);
        let c = parse_caddy_listing(br#"[{"name":"Seri/","is_dir":true},{"name":"b.cbz","is_dir":false},{"name":".x"}]"#).unwrap();
        assert_eq!(c.len(), 2);
        assert!(parse_caddy_listing(b"<html>").is_err());
    }

    #[test]
    fn local_library_reads_and_lists() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("Seri")).unwrap();
        std::fs::write(dir.path().join("Seri/Bölüm 2.cbz"), make_cbz(&["1.jpg"], None)).unwrap();
        std::fs::write(dir.path().join("Seri/Bölüm 10.cbz"), make_cbz(&["1.jpg"], None)).unwrap();
        std::fs::write(dir.path().join("Seri/series.json"), r#"{"mal_id": 9}"#).unwrap();
        let a = LibraryAccess {
            config: LibraryConfig { kind: LibraryKind::Local, local_path: dir.path().display().to_string(), ..Default::default() },
            password: String::new(),
        };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let series = rt.block_on(list_library(&a, |_, _| {})).unwrap();
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].files, ["Seri/Bölüm 2.cbz", "Seri/Bölüm 10.cbz"]);
        assert_eq!(series[0].meta.mal_id, Some(9));
        assert!(rt.block_on(read_file(&a, "Seri/Bölüm 2.cbz")).is_ok());
        assert!(matches!(rt.block_on(read_file(&a, "../x.cbz")), Err(LibraryError::Missing(_))));
        assert!(matches!(rt.block_on(read_file(&a, "Seri/yok.cbz")), Err(LibraryError::Missing(_))));
        let none = LibraryAccess { config: LibraryConfig { kind: LibraryKind::Local, ..Default::default() }, password: String::new() };
        assert!(matches!(rt.block_on(read_file(&none, "a.cbz")), Err(LibraryError::Pick(_))));
    }
}
