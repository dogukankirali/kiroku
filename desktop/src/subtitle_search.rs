//! Yerel klasör kütüphanesi için altyazı arama ve indirme (Podnapisi). Web'de bu iş kütüphane
//! sunucusunda (`scripts/manga-library.mjs`, `/__subs/*`) yapılır; masaüstü yerel klasörde
//! sunucu olmadan aynı kuralları uygular: arama, zip içinden bölüm numarası eşleşen dosya,
//! UTF-8'e çevirme (Türkçe için Windows-1254), videonun yanına `<ad>.<dil>.<uzantı>`.
//! Anahtar isteyen sağlayıcılar (AniSub, OpenSubtitles) yalnızca sunucu üzerinden kullanılır.

use std::io::Read;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Deserialize;

use crate::video_library::{SubtitleHit, SubtitleQuery, VideoLibraryError};

pub const PODNAPISI: &str = "podnapisi";

fn base_url() -> String {
    // Testler için yerel sahte sunucu; varsayılan gerçek site
    std::env::var("KIROKU_PODNAPISI_URL").unwrap_or_else(|_| "https://www.podnapisi.net".into())
}

fn client() -> Result<reqwest::Client, VideoLibraryError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| VideoLibraryError::Config(format!("HTTP istemcisi kurulamadı: {e}")))
}

fn net_err(e: reqwest::Error) -> VideoLibraryError {
    let host = e.url().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "podnapisi".into());
    let why = if e.is_timeout() {
        " (zaman aşımı)"
    } else if e.is_connect() {
        " (bağlanılamadı)"
    } else {
        ""
    };
    VideoLibraryError::Config(format!("{host} bağlantı hatası{why}"))
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    data: Vec<SearchItem>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: serde_json::Value,
    #[serde(default)]
    title: String,
    #[serde(default)]
    year: Option<serde_json::Value>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    custom_releases: Vec<serde_json::Value>,
    #[serde(default)]
    releases: Vec<serde_json::Value>,
    #[serde(default)]
    stats: Option<Stats>,
    #[serde(default)]
    downloads: Option<i64>,
}

#[derive(Deserialize)]
struct Stats {
    #[serde(default)]
    downloads: Option<i64>,
}

fn value_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Object(o) => o.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(),
        _ => String::new(),
    }
}

fn hits_from(body: &[u8], lang: &str) -> Result<Vec<SubtitleHit>, VideoLibraryError> {
    let res: SearchResponse =
        serde_json::from_slice(body).map_err(|_| VideoLibraryError::Config("Podnapisi beklenmeyen bir yanıt verdi".into()))?;
    Ok(res
        .data
        .into_iter()
        .map(|item| {
            let releases = if item.custom_releases.is_empty() { &item.releases } else { &item.custom_releases };
            let release = releases.iter().map(value_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let year = item.year.as_ref().map(value_text).unwrap_or_default();
            let name = [item.title, year, release].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            SubtitleHit {
                id: value_text(&item.id),
                name,
                lang: item.language.unwrap_or_else(|| lang.to_string()),
                downloads: item.stats.and_then(|s| s.downloads).or(item.downloads).unwrap_or(0),
                provider: PODNAPISI.into(),
            }
        })
        .collect())
}

/// Web sunucusundaki `searchSubtitles` (podnapisi kolu) ile aynı sorgu
pub async fn search(q: &SubtitleQuery) -> Result<Vec<SubtitleHit>, VideoLibraryError> {
    let mut query = vec![("keywords", q.query.clone()), ("language", q.lang.clone())];
    if !q.season.is_empty() {
        query.push(("seasons", q.season.clone()));
    }
    if !q.episode.is_empty() {
        query.push(("episodes", q.episode.clone()));
    }
    let res = client()?
        .get(format!("{}/subtitles/search/advanced", base_url()))
        .header("Accept", "application/json")
        .query(&query)
        .send()
        .await
        .map_err(net_err)?;
    let status = res.status();
    if !status.is_success() {
        return Err(VideoLibraryError::Config(format!("Podnapisi {} döndürdü", status.as_u16())));
    }
    let body = res.bytes().await.map_err(net_err)?;
    hits_from(&body, &q.lang)
}

async fn download(id: &str) -> Result<Vec<u8>, VideoLibraryError> {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let res =
        client()?.get(format!("{}/subtitles/{id}/download", base_url())).query(&[("container", "zip")]).send().await.map_err(net_err)?;
    if !res.status().is_success() {
        return Err(VideoLibraryError::Config(format!("Podnapisi dosya {}", res.status().as_u16())));
    }
    Ok(res.bytes().await.map_err(net_err)?.to_vec())
}

static SUB_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(srt|ass|ssa|vtt|sub)$").unwrap());
static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").unwrap());
static NOISE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:480|720|1080|2160)p|x26[45]|\[[0-9a-f]{8}\]").unwrap());

/// Ad içinde (başka rakama bitişik olmadan) bölüm numarası geçiyor mu; web `epRe` ile aynı
fn has_episode(name: &str, episode: u32) -> bool {
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    let clean = NOISE.replace_all(stem, "");
    DIGITS.find_iter(&clean).any(|m| m.as_str().parse::<u32>().ok() == Some(episode))
}

/// Zip içindeki altyazı: bölüm numarası eşleşen, yoksa ilk (web `firstSubtitleInZip`)
pub fn subtitle_in_zip(bytes: &[u8], episode: u32) -> Option<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut first = None;
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else { continue };
        let Ok(name) = f.name().map(|n| n.into_owned()) else { continue };
        if !f.is_file() || !SUB_FILE.is_match(&name) || f.size() > 20 * 1024 * 1024 {
            continue;
        }
        let mut data = Vec::new();
        if f.read_to_end(&mut data).is_err() {
            continue;
        }
        if episode > 0 && has_episode(&name, episode) {
            return Some((name, data));
        }
        if first.is_none() {
            first = Some((name, data));
        }
    }
    first
}

/// Metni UTF-8'e çevirir (BOM atılır); geçersizse Türkçe için Windows-1254, diğerleri 1252
pub fn to_utf8(bytes: &[u8], lang: &str) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let enc = if lang == "tr" { encoding_rs::WINDOWS_1254 } else { encoding_rs::WINDOWS_1252 };
            enc.decode_without_bom_handling(bytes).0.into_owned()
        }
    }
}

/// İndirir, paketten çıkarır ve videonun yanına yazar; kaydedilen dosya adını döner
pub async fn save_next_to(video: &std::path::Path, id: &str, lang: &str, episode: u32) -> Result<String, VideoLibraryError> {
    let bytes = download(id).await?;
    let (name, data) = if bytes.starts_with(b"PK") {
        subtitle_in_zip(&bytes, episode).ok_or_else(|| VideoLibraryError::Config("İndirilen dosyada altyazı bulunamadı".into()))?
    } else if bytes.starts_with(b"Rar!") {
        return Err(VideoLibraryError::Config("Bu altyazı RAR paketi olarak geliyor; masaüstü RAR açamıyor".into()));
    } else {
        ("altyazi.srt".to_string(), bytes)
    };
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let ext = if ["srt", "ass", "ssa", "vtt"].contains(&ext.as_str()) { ext } else { "srt".into() };
    let lang: String = lang.chars().filter(|c| c.is_ascii_alphabetic()).take(3).collect::<String>().to_ascii_lowercase();
    let lang = if lang.is_empty() { "tr".to_string() } else { lang };
    let text = to_utf8(&data, &lang);
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = video.parent().ok_or_else(|| VideoLibraryError::Missing("Video klasörü bulunamadı".into()))?;
    let out = format!("{stem}.{lang}.{ext}");
    std::fs::write(dir.join(&out), text).map_err(|e| VideoLibraryError::Config(format!("Altyazı kaydedilemedi: {e}")))?;
    tracing::info!(file = %out, "altyazı kaydedildi");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (n, d) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn picks_episode_from_pack() {
        let z = make_zip(&[("readme.txt", b"x"), ("Show - 01 [1080p].srt", b"one"), ("Show - 12 [1080p].srt", b"twelve")]);
        assert_eq!(subtitle_in_zip(&z, 12).unwrap().1, b"twelve");
        assert_eq!(subtitle_in_zip(&z, 1).unwrap().1, b"one");
        // Eşleşme yoksa ilk altyazı; 1080p bölüm 1080 sanılmaz
        assert_eq!(subtitle_in_zip(&z, 1080).unwrap().1, b"one");
        assert!(subtitle_in_zip(b"not a zip", 1).is_none());
    }

    #[test]
    fn decodes_turkish_legacy_encoding() {
        // "şğİ" Windows-1254'te
        assert_eq!(to_utf8(&[0xFE, 0xF0, 0xDD], "tr"), "şğİ");
        assert_eq!(to_utf8("\u{FEFF}merhaba".as_bytes(), "tr"), "merhaba");
        assert_eq!(to_utf8("çalış".as_bytes(), "tr"), "çalış");
    }

    #[test]
    fn parses_search_results_like_web() {
        let body = br#"{"data":[{"id":"AbC1","title":"Show","year":2024,"language":"tr","custom_releases":[],"releases":["Show.S01E02.1080p"],"stats":{"downloads":42}}]}"#;
        let hits = hits_from(body, "tr").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "AbC1");
        assert_eq!(hits[0].name, "Show · 2024 · Show.S01E02.1080p");
        assert_eq!(hits[0].downloads, 42);
        assert_eq!(hits[0].provider, "podnapisi");
    }
}
