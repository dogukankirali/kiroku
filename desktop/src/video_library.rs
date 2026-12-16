//! Salon'un video kütüphanesi (Kiroku dışında; web `lib/videoLibrary.ts`). Her anime için bir
//! klasör, içinde bölüm dosyaları (`<Anime>/<Anime> - 01.mkv`) ve isteğe bağlı aynı adlı altyazılar.
//!
//! - `http`: JSON klasör listesi veren bir dosya sunucusu (`scripts/manga-library.mjs` ya da Caddy
//!   `file_server browse`). İsteğe bağlı erişim anahtarı web'deki gibi `?key=` olarak eklenir.
//! - `local`: bilgisayardaki bir klasör. Web'de sekmeye özel seçilir; masaüstünde yol tercihlerde
//!   kalıcı olarak saklanır ve dosyalar mpv'ye doğrudan yoluyla verilir.
//!
//! Adres ve klasör yolu yerel tercihlerde, erişim anahtarı işletim sisteminin kimlik deposunda
//! durur. Hiçbiri Kiroku Worker'ına gönderilmez; loglara yalnızca durum kodları gider.
//!
//! Dosyanın içindeki ses ve altyazı izleri masaüstünde sunucudan değil mpv'nin kendisinden okunur
//! (web'in ffmpeg'li sunucu gerektiren akış/çeviri yolu burada gerekmez).

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::manga_library::{LibraryEntry, parse_caddy_listing};

/// Kimlik deposundaki erişim anahtarının adı
pub const KEY_SECRET: &str = "video-library-key";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoLibraryKind {
    #[default]
    Http,
    Local,
}

/// Yerel tercihlerde saklanan kısım (anahtar hariç)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoLibraryConfig {
    pub kind: VideoLibraryKind,
    pub url: String,
    /// Yerel klasör (kind = local)
    pub local_path: String,
}

/// Anahtarıyla birlikte erişim bilgisi. `Debug` anahtarı göstermez.
#[derive(Clone, PartialEq)]
pub struct VideoLibrary {
    pub config: VideoLibraryConfig,
    pub key: String,
}

impl std::fmt::Debug for VideoLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoLibrary").field("config", &self.config).field("key", &"<gizli>").finish()
    }
}

/// Web `VideoLibraryError`: ayar eksik/yanlış, klasör seçilmedi ya da dosya/klasör yok
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum VideoLibraryError {
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Pick(String),
    #[error("{0}")]
    Missing(String),
}

/// Kütüphanedeki bir bölüm. `file` ve `subtitle` kütüphane köküne göre yollardır.
#[derive(Debug, Clone, PartialEq)]
pub struct Episode {
    pub file: String,
    pub number: f64,
    pub label: String,
    pub subtitle: Option<String>,
}

impl Episode {
    /// Dosya adı (yolun son parçası)
    pub fn file_name(&self) -> &str {
        self.file.rsplit('/').next().unwrap_or(&self.file)
    }
}

static VIDEO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(mp4|m4v|webm|mkv|mov|ogv|avi)$").expect("regex"));
static SUB_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(vtt|srt|ass|ssa)$").expect("regex"));

pub fn is_video(name: &str) -> bool {
    VIDEO_RE.is_match(name)
}

impl VideoLibrary {
    pub fn is_configured(&self) -> bool {
        match self.config.kind {
            VideoLibraryKind::Http => !self.config.url.trim().is_empty(),
            VideoLibraryKind::Local => !self.config.local_path.trim().is_empty(),
        }
    }

    fn local_root(&self) -> Result<PathBuf, VideoLibraryError> {
        if self.config.local_path.trim().is_empty() {
            return Err(VideoLibraryError::Pick("Video klasörü seçilmedi".into()));
        }
        Ok(PathBuf::from(self.config.local_path.trim()))
    }

    fn http_url(&self, path: &str, dir: bool, extra: &[(&str, String)]) -> String {
        let rel: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(encode_segment).collect();
        let rel = rel.join("/");
        let mut url = format!("{}/{}{}", self.config.url.trim().trim_end_matches('/'), rel, if dir && !rel.is_empty() { "/" } else { "" });
        let mut query: Vec<(String, String)> = Vec::new();
        if !self.key.is_empty() {
            query.push(("key".into(), self.key.clone()));
        }
        query.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
        if !query.is_empty() {
            url.push('?');
            url.push_str(&query.iter().map(|(k, v)| format!("{}={}", encode_segment(k), encode_segment(v))).collect::<Vec<_>>().join("&"));
        }
        url
    }

    /// Bir klasördeki girdiler (gizli adlar atlanır, adlar NFC)
    pub async fn list(&self, path: &str) -> Result<Vec<LibraryEntry>, VideoLibraryError> {
        let entries = match self.config.kind {
            VideoLibraryKind::Local => {
                let root = self.local_root()?;
                let dir = join_relative(&root, path).ok_or_else(|| VideoLibraryError::Missing(format!("Klasör bulunamadı: {path}")))?;
                let rd = std::fs::read_dir(&dir).map_err(|_| {
                    if path.is_empty() {
                        VideoLibraryError::Pick(format!("Klasör okunamadı: {}", dir.display()))
                    } else {
                        VideoLibraryError::Missing(format!("Klasör bulunamadı: {path}"))
                    }
                })?;
                rd.filter_map(|e| e.ok())
                    .map(|e| LibraryEntry { is_dir: e.path().is_dir(), name: e.file_name().to_string_lossy().into_owned() })
                    .collect::<Vec<_>>()
            }
            VideoLibraryKind::Http => {
                if self.config.url.trim().is_empty() {
                    return Err(VideoLibraryError::Config("Video kütüphanesi adresi ayarlanmadı".into()));
                }
                let res = http()?.get(self.http_url(path, true, &[])).header("Accept", "application/json").send().await.map_err(|e| {
                    tracing::warn!(err = %e.without_url(), "video kütüphanesine ulaşılamadı");
                    VideoLibraryError::Config("Video kütüphanesine ulaşılamadı (sunucu kapalı ya da adres yanlış)".into())
                })?;
                let status = res.status().as_u16();
                tracing::debug!(status, "video kütüphanesi listesi");
                match status {
                    401 | 403 => return Err(VideoLibraryError::Config("Video kütüphanesi erişim anahtarını reddetti".into())),
                    404 => {
                        return Err(VideoLibraryError::Missing(format!("Klasör bulunamadı: {}", if path.is_empty() { "/" } else { path })));
                    }
                    s if !(200..300).contains(&s) => {
                        return Err(VideoLibraryError::Config(format!("Video kütüphanesi listelenemedi ({s})")));
                    }
                    _ => {}
                }
                let body = res.bytes().await.map_err(|_| VideoLibraryError::Config("Liste alınırken bağlantı kesildi".into()))?;
                parse_caddy_listing(&body).map_err(|_| VideoLibraryError::Config("Sunucu JSON klasör listesi döndürmedi".into()))?
            }
        };
        Ok(entries
            .into_iter()
            .map(|e| LibraryEntry { name: e.name.nfc().collect(), is_dir: e.is_dir })
            .filter(|e| !e.name.is_empty() && !e.name.starts_with('.'))
            .collect())
    }

    /// Kökteki ya da bir klasördeki alt klasörler, Türkçe/doğal sırayla
    pub async fn list_dirs(&self, path: &str) -> Result<Vec<String>, VideoLibraryError> {
        let mut dirs: Vec<String> = self.list(path).await?.into_iter().filter(|e| e.is_dir).map(|e| e.name).collect();
        dirs.sort_by(|a, b| natural_cmp(a, b));
        Ok(dirs)
    }

    /// Klasördeki videolar bölüm sırasıyla, varsa yanlarındaki altyazıyla (web `listEpisodes`)
    pub async fn episodes(&self, folder: &str) -> Result<Vec<Episode>, VideoLibraryError> {
        let names: Vec<String> = self.list(folder).await?.into_iter().filter(|e| !e.is_dir).map(|e| e.name).collect();
        Ok(episodes_from(folder, &names))
    }

    /// mpv'ye verilecek adres: yerelde dosyanın tam yolu, sunucuda anahtarlı adres
    pub fn media_url(&self, path: &str) -> Result<String, VideoLibraryError> {
        match self.config.kind {
            VideoLibraryKind::Local => {
                let root = self.local_root()?;
                let full = join_relative(&root, path)
                    .ok_or_else(|| VideoLibraryError::Missing(format!("Dosya seçilen klasörde bulunamadı: {path}")))?;
                if !full.is_file() {
                    return Err(VideoLibraryError::Missing(format!("Dosya seçilen klasörde bulunamadı: {path}")));
                }
                Ok(full.to_string_lossy().into_owned())
            }
            VideoLibraryKind::Http => {
                if self.config.url.trim().is_empty() {
                    return Err(VideoLibraryError::Config("Video kütüphanesi adresi ayarlanmadı".into()));
                }
                Ok(self.http_url(path, false, &[]))
            }
        }
    }

    // ---- Altyazı bul: HTTP'de kütüphane sunucusu (--writable; anahtarlar sunucuda kalır),
    // yerel klasörde uygulamanın kendisi (Podnapisi, `subtitle_search`) ----

    /// Altyazı özelliği (yoksa `None`: eski sunucu ya da Caddy)
    pub async fn subtitle_info(&self) -> Option<SubtitleInfo> {
        if self.config.kind == VideoLibraryKind::Local {
            return self
                .local_root()
                .ok()
                .map(|_| SubtitleInfo { writable: true, providers: vec![crate::subtitle_search::PODNAPISI.into()] });
        }
        if self.config.url.trim().is_empty() {
            return None;
        }
        let res = http().ok()?.get(self.http_url("__subs/providers", false, &[])).send().await.ok()?;
        let json = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").contains("json");
        if !res.status().is_success() || !json {
            return None;
        }
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            writable: bool,
            providers: Option<Vec<String>>,
        }
        let raw: Raw = res.json().await.ok()?;
        raw.providers.map(|providers| SubtitleInfo { writable: raw.writable, providers })
    }

    pub async fn search_subtitles(&self, q: &SubtitleQuery) -> Result<Vec<SubtitleHit>, VideoLibraryError> {
        if self.config.kind == VideoLibraryKind::Local {
            return crate::subtitle_search::search(q).await;
        }
        let mut extra = vec![("provider", q.provider.clone()), ("q", q.query.clone()), ("lang", q.lang.clone())];
        if !q.season.is_empty() {
            extra.push(("season", q.season.clone()));
        }
        if !q.episode.is_empty() {
            extra.push(("episode", q.episode.clone()));
        }
        let res = http()?.get(self.http_url("__subs/search", false, &extra)).send().await.map_err(|_| unreachable_err())?;
        subs_json(res).await
    }

    /// Altyazıyı sunucuda videonun yanına kaydeder; kaydedilen dosyanın adını döner
    pub async fn save_subtitle(
        &self,
        provider: &str,
        id: &str,
        lang: &str,
        file: &str,
        episode: &str,
    ) -> Result<String, VideoLibraryError> {
        if self.config.kind == VideoLibraryKind::Local {
            let video = PathBuf::from(self.media_url(file)?);
            return crate::subtitle_search::save_next_to(&video, id, lang, episode.parse().unwrap_or(0)).await;
        }
        let mut extra =
            vec![("provider", provider.to_string()), ("id", id.to_string()), ("lang", lang.to_string()), ("file", file.to_string())];
        if !episode.is_empty() {
            extra.push(("episode", episode.to_string()));
        }
        let res = http()?.post(self.http_url("__subs/save", false, &extra)).send().await.map_err(|_| unreachable_err())?;
        #[derive(Deserialize)]
        struct Saved {
            saved: String,
        }
        Ok(subs_json::<Saved>(res).await?.saved)
    }
}

fn unreachable_err() -> VideoLibraryError {
    VideoLibraryError::Config("Video kütüphanesine ulaşılamadı (sunucu kapalı ya da adres yanlış)".into())
}

async fn subs_json<T: serde::de::DeserializeOwned>(res: reqwest::Response) -> Result<T, VideoLibraryError> {
    let status = res.status().as_u16();
    tracing::debug!(status, "altyazı sunucusu");
    let body = res.bytes().await.unwrap_or_default();
    if (200..300).contains(&status)
        && let Ok(v) = serde_json::from_slice::<T>(&body)
    {
        return Ok(v);
    }
    let msg = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_string))
        .unwrap_or_else(|| format!("Altyazı sunucusu {status} döndürdü"));
    Err(VideoLibraryError::Config(msg))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleInfo {
    pub writable: bool,
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubtitleQuery {
    pub provider: String,
    pub query: String,
    pub lang: String,
    pub season: String,
    pub episode: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SubtitleHit {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub downloads: i64,
    #[serde(default)]
    pub provider: String,
}

fn http() -> Result<reqwest::Client, VideoLibraryError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| VideoLibraryError::Config(format!("HTTP istemcisi kurulamadı: {e}")))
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

/// Anahtarı (`key=…`) gizler: mpv logları ve tanı bilgisi adresleri içerebilir
pub fn redact(text: &str) -> String {
    static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([?&]key=)[^&\s]*").expect("regex"));
    KEY.replace_all(text, "${1}***").into_owned()
}

// ---- Bölümler ve klasör eşleştirme ----

static CLEAN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]|\([^)]*\)").expect("regex"));
static CLEAN_TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:480|540|720|1080|2160)p(?-u:\b)|(?-u:\b)x26[45](?-u:\b)|(?-u:\b)h\.?26[45](?-u:\b)|(?-u:\b)10.?bit(?-u:\b)")
        .expect("regex")
});
static EP_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:(?-u:\b)s\d{1,2}\s*)?e(?:p(?:isode)?)?\.?\s*(\d{1,4}(?:\.\d)?)(?-u:\b)").expect("regex"));
static EP_TR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)b[öo]l[üu]m\s*(\d{1,4})").expect("regex"));
static EP_DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s-\s*(\d{1,4}(?:\.\d)?)(?-u:\b)").expect("regex"));

/// Dosya adından bölüm numarası: 'Show - 01.mkv', 'Show S2E05.mp4', 'Episode 12.webm',
/// '[Group] Show 07 [1080p].mkv' (web `parseEpisodeFile`). Bulunamazsa 0.
pub fn parse_episode_file(file_name: &str) -> f64 {
    let base = VIDEO_RE.replace(file_name, "");
    let base = CLEAN_BRACKETS.replace_all(&base, " ");
    let base = CLEAN_TAGS.replace_all(&base, " ").into_owned();
    let found = EP_MARK
        .captures(&base)
        .or_else(|| EP_TR.captures(&base))
        .or_else(|| EP_DASH.captures(&base))
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
        .or_else(|| last_number(&base));
    found.and_then(|s| s.parse().ok()).unwrap_or(0.0)
}

/// JS `/(\d{1,4}(?:\.\d)?)(?!.*\d)/`: ardından hiç rakam gelmeyen ilk sayı
fn last_number(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let no_digit_after = |i: usize| !b[i..].iter().any(u8::is_ascii_digit);
    for start in 0..b.len() {
        if !b[start].is_ascii_digit() {
            continue;
        }
        let run = b[start..].iter().take(4).take_while(|c| c.is_ascii_digit()).count();
        for len in (1..=run).rev() {
            let end = start + len;
            if end + 1 < b.len() && b[end] == b'.' && b[end + 1].is_ascii_digit() && no_digit_after(end + 2) {
                return Some(s[start..end + 2].to_string());
            }
            if no_digit_after(end) {
                return Some(s[start..end].to_string());
            }
        }
    }
    None
}

/// Bölüm etiketi: "12. bölüm" ya da dosya adı
pub fn episode_label(number: f64, file_name: &str) -> String {
    if number > 0.0 { format!("{}. bölüm", fmt_number(number)) } else { file_name.to_string() }
}

/// 12 → "12", 12.5 → "12.5"
pub fn fmt_number(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

fn stem(name: &str) -> String {
    match name.rfind('.') {
        Some(i) => name[..i].to_lowercase(),
        None => name.to_lowercase(),
    }
}

/// Klasördeki dosya adlarından bölümler (web `listEpisodes`)
pub fn episodes_from(folder: &str, names: &[String]) -> Vec<Episode> {
    static TR_SUB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(tr|tur|turkce|turkish)\.[^.]+$").expect("regex"));
    let subs: Vec<&String> = names.iter().filter(|n| SUB_RE.is_match(n)).collect();
    let join = |n: &str| if folder.is_empty() { n.to_string() } else { format!("{folder}/{n}") };
    let mut out: Vec<Episode> = names
        .iter()
        .filter(|n| VIDEO_RE.is_match(n))
        .map(|n| {
            let st = stem(n);
            // Aynı bölümün birden çok altyazısı olabilir ('Ad.tr.srt', 'Ad.en.srt'): Türkçe olan öne alınır
            let matching: Vec<&&String> = subs.iter().filter(|s| stem(s) == st || stem(s).starts_with(&format!("{st}."))).collect();
            let sub = matching.iter().find(|s| TR_SUB.is_match(s)).or(matching.first()).map(|s| join(s));
            let number = parse_episode_file(n);
            Episode { file: join(n), number, label: episode_label(number, n), subtitle: sub }
        })
        .collect();
    out.sort_by(|a, b| a.number.partial_cmp(&b.number).unwrap_or(Ordering::Equal).then_with(|| natural_cmp(&a.file, &b.file)));
    out
}

/// Karşılaştırma için ad: aksanlar ve köşeli/normal parantezli kısımlar atılır, harf ve rakam dışı
/// her şey tek boşluk olur (web `norm`)
pub fn norm(s: &str) -> String {
    let folded: String = s.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
    let folded: String = folded.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    let cleaned = CLEAN_BRACKETS.replace_all(&folded, " ");
    let mut out = String::new();
    let mut space = false;
    for c in cleaned.chars() {
        if c.is_alphanumeric() {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        } else {
            space = true;
        }
    }
    out
}

/// Animenin klasörü: daha önce seçilen (ilk parçası kütüphanede durduğu sürece) ya da adı uyan
/// (web `matchFolder`)
pub fn match_folder(anime_id: i64, names: &[&str], folders: &[String], saved: &BTreeMap<i64, String>) -> Option<String> {
    if let Some(s) = saved.get(&anime_id) {
        let first = s.split('/').next().unwrap_or("");
        if folders.iter().any(|f| f == first) {
            return Some(s.clone());
        }
    }
    let wanted: Vec<String> = names.iter().filter(|n| !n.is_empty()).map(|n| norm(n)).collect();
    folders.iter().find(|f| wanted.contains(&norm(f))).cloned()
}

/// Doğal sıralama (sayılar sayı olarak, Türkçe I/İ katlanarak): "Bölüm 2" < "Bölüm 10"
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (crate::utils::text::fold(a), crate::utils::text::fold(b));
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    bi.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

/// Animenin şu an açılacak bölümü: `ep` verilmişse o (numara ya da dosya adı), yoksa izlenenden
/// sonraki ilk bölüm, hepsi izlendiyse sonuncusu (web `current`)
pub fn current_episode<'a>(episodes: &'a [Episode], ep: Option<&str>, watched: f64) -> Option<&'a Episode> {
    if episodes.is_empty() {
        return None;
    }
    if let Some(ep) = ep {
        return episodes
            .iter()
            .find(|e| fmt_number(e.number) == ep)
            .or_else(|| episodes.iter().find(|e| e.file.ends_with(&format!("/{ep}")) || e.file == ep))
            .or(episodes.first());
    }
    episodes.iter().find(|e| e.number > watched).or(episodes.last())
}

/// Bölüm değiştirirken hatırlanacak anahtar: numara ya da dosya adı (web `go`)
pub fn episode_key(ep: &Episode) -> String {
    if ep.number > 0.0 { fmt_number(ep.number) } else { ep.file_name().to_string() }
}

/// Kalınan saniyenin anahtarı (web `kirokuSalonPos:{id}:{file}`)
pub fn position_key(anime_id: i64, file: &str) -> String {
    format!("{anime_id}:{file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_numbers_like_web() {
        assert_eq!(parse_episode_file("Show - 01.mkv"), 1.0);
        assert_eq!(parse_episode_file("Show S2E05.mp4"), 5.0);
        assert_eq!(parse_episode_file("Episode 12.webm"), 12.0);
        assert_eq!(parse_episode_file("[Group] Show 07 [1080p].mkv"), 7.0);
        assert_eq!(parse_episode_file("Frieren Bölüm 3 1080p.mkv"), 3.0);
        assert_eq!(parse_episode_file("Show - 12.5.mkv"), 12.5);
        assert_eq!(parse_episode_file("Show 2 - 03 x265 10bit.mkv"), 3.0);
        assert_eq!(parse_episode_file("Movie.mkv"), 0.0);
        assert_eq!(parse_episode_file("Yerel Kapak 1 - 02.mkv"), 2.0);
    }

    #[test]
    fn last_number_matches_js_lookahead() {
        assert_eq!(last_number("abc 12345").as_deref(), Some("2345"));
        assert_eq!(last_number("a 12.5 b").as_deref(), Some("12.5"));
        assert_eq!(last_number("x 7 y 9 z").as_deref(), Some("9"));
        assert_eq!(last_number("yok"), None);
    }

    #[test]
    fn episodes_sorted_with_turkish_sidecar_first() {
        let names: Vec<String> = ["B - 10.mkv", "B - 2.mkv", "B - 2.en.srt", "B - 2.tr.srt", "B - 10.srt", "notlar.txt", "Ekstra.mp4"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let eps = episodes_from("B", &names);
        assert_eq!(eps.iter().map(|e| e.file.as_str()).collect::<Vec<_>>(), ["B/Ekstra.mp4", "B/B - 2.mkv", "B/B - 10.mkv"]);
        assert_eq!(eps[0].label, "Ekstra.mp4");
        assert_eq!(eps[1].label, "2. bölüm");
        assert_eq!(eps[1].subtitle.as_deref(), Some("B/B - 2.tr.srt"));
        assert_eq!(eps[2].subtitle.as_deref(), Some("B/B - 10.srt"));
    }

    #[test]
    fn folder_match_by_name_or_saved() {
        let folders: Vec<String> = ["Frieren - Beyond Journey's End", "Sousou no Frieren", "Diğer"].iter().map(|s| s.to_string()).collect();
        let mut saved = BTreeMap::new();
        assert_eq!(match_folder(1, &["Sousou no Frieren"], &folders, &saved).as_deref(), Some("Sousou no Frieren"));
        assert_eq!(match_folder(1, &["sousou-no FRIEREN [BD]"], &folders, &saved).as_deref(), Some("Sousou no Frieren"));
        assert_eq!(match_folder(1, &["Yok"], &folders, &saved), None);
        saved.insert(1, "Diğer/Sezon 1".to_string());
        assert_eq!(match_folder(1, &["Sousou no Frieren"], &folders, &saved).as_deref(), Some("Diğer/Sezon 1"));
        saved.insert(1, "Silinmiş".to_string());
        assert_eq!(match_folder(1, &["Sousou no Frieren"], &folders, &saved).as_deref(), Some("Sousou no Frieren"));
    }

    #[test]
    fn norm_strips_accents_and_brackets() {
        assert_eq!(norm("Kimi no Na wa. (2016) [BD]"), "kimi no na wa");
        assert_eq!(norm("Pokémon: Şampiyon"), "pokemon sampiyon");
    }

    #[test]
    fn current_episode_rules() {
        let eps = episodes_from("A", &["A - 01.mkv".into(), "A - 02.mkv".into(), "A - 03.mkv".into()]);
        assert_eq!(current_episode(&eps, None, 1.0).unwrap().number, 2.0);
        assert_eq!(current_episode(&eps, None, 3.0).unwrap().number, 3.0);
        assert_eq!(current_episode(&eps, Some("3"), 0.0).unwrap().number, 3.0);
        assert_eq!(current_episode(&eps, Some("A - 01.mkv"), 2.0).unwrap().number, 1.0);
        assert_eq!(current_episode(&[], None, 0.0), None);
    }

    #[test]
    fn urls_encode_and_redact_key() {
        let lib = VideoLibrary {
            config: VideoLibraryConfig { kind: VideoLibraryKind::Http, url: "http://pi:8789/".into(), local_path: String::new() },
            key: "gizli 1".into(),
        };
        let url = lib.media_url("Frieren/Bölüm 1.mkv").unwrap();
        assert_eq!(url, "http://pi:8789/Frieren/B%C3%B6l%C3%BCm%201.mkv?key=gizli%201");
        assert_eq!(redact(&format!("Opening {url} ok")), "Opening http://pi:8789/Frieren/B%C3%B6l%C3%BCm%201.mkv?key=*** ok");
        assert_eq!(lib.http_url("", true, &[]), "http://pi:8789/?key=gizli%201");
        assert!(format!("{lib:?}").contains("<gizli>") && !format!("{lib:?}").contains("gizli 1"));
    }

    #[test]
    fn local_paths_stay_inside_root() {
        let dir = std::env::temp_dir().join(format!("kiroku-vl-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("A/A - 01.mkv"), b"x").unwrap();
        let lib = VideoLibrary {
            config: VideoLibraryConfig { kind: VideoLibraryKind::Local, url: String::new(), local_path: dir.display().to_string() },
            key: String::new(),
        };
        assert!(lib.media_url("A/A - 01.mkv").unwrap().ends_with("A - 01.mkv"));
        assert!(lib.media_url("../etc/passwd").is_err());
        assert!(lib.media_url("A/yok.mkv").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn natural_order() {
        assert_eq!(natural_cmp("Bölüm 2", "Bölüm 10"), Ordering::Less);
        assert_eq!(natural_cmp("ısık", "Isik"), Ordering::Equal);
    }
}
