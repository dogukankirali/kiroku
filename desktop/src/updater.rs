//! Otomatik güncelleme (Faz 8). Sürümler deponun GitHub Releases sayfasından gelir (depo
//! herkese açık; anahtar gerekmez): `desktop-vX.Y.Z` etiketli, taslak ya da ön sürüm olmayan
//! en yeni yayın. Yayında `Kiroku-Setup-X.Y.Z.exe` ve `Kiroku-Setup-X.Y.Z.exe.sha256` bulunur.
//! Kurulum dosyası indirilir, SHA-256 doğrulanır, sessiz kurulum (`/S /UPDATE`) başlatılır ve
//! uygulama kapanır; kurulum bitince Kiroku yeniden açılır.
//!
//! Not: exe imzalı değilse SHA-256 yalnızca dosyanın bozulmadığını gösterir, yayını kimin
//! yaptığını değil. Asıl güven GitHub hesabının güvenliğine dayanır (bkz. docs/desktop).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config::APP_VERSION;

const DEFAULT_RELEASES: &str = "https://api.github.com/repos/dogukankirali/kiroku/releases?per_page=30";
pub const TAG_PREFIX: &str = "desktop-v";

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub page_url: String,
    pub installer_url: String,
    pub installer_name: String,
    pub checksum_url: String,
    pub size: u64,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// "1.2.3" → (1, 2, 3); ek ("-beta") ve fazlası yok sayılmaz, geçersiz sayılır
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim().split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    let c = it.next()?.parse().ok()?;
    it.next().is_none().then_some((a, b, c))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Yayın listesinden şu sürümden yeni olan en yüksek masaüstü sürümü
fn pick(releases: Vec<Release>, current: &str) -> Option<UpdateInfo> {
    releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = r.tag_name.strip_prefix(TAG_PREFIX)?.to_string();
            if !is_newer(&version, current) {
                return None;
            }
            let installer_name = format!("Kiroku-Setup-{version}.exe");
            let installer = r.assets.iter().find(|a| a.name == installer_name)?;
            let checksum = r.assets.iter().find(|a| a.name == format!("{installer_name}.sha256"))?;
            Some(UpdateInfo {
                notes: r.body.clone().unwrap_or_default(),
                page_url: r.html_url.clone(),
                installer_url: installer.browser_download_url.clone(),
                checksum_url: checksum.browser_download_url.clone(),
                size: installer.size,
                installer_name,
                version,
            })
        })
        .max_by_key(|u| parse_version(&u.version))
}

fn client(timeout: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("HTTP istemcisi kurulamadı: {e}"))
}

fn releases_url() -> String {
    // Testler için yerel sahte sunucu
    std::env::var("KIROKU_UPDATE_URL").unwrap_or_else(|_| DEFAULT_RELEASES.into())
}

/// Yeni sürüm var mı (yoksa `None`)
pub async fn check() -> Result<Option<UpdateInfo>, String> {
    let res = client(20)?
        .get(releases_url())
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "Güncelleme sunucusuna ulaşılamadı".to_string())?;
    if !res.status().is_success() {
        return Err(format!("Güncelleme denetimi başarısız ({})", res.status().as_u16()));
    }
    let releases: Vec<Release> = res.json().await.map_err(|_| "Güncelleme bilgisi okunamadı".to_string())?;
    let found = pick(releases, APP_VERSION);
    tracing::info!(current = APP_VERSION, latest = found.as_ref().map(|u| u.version.as_str()), "güncelleme denetlendi");
    Ok(found)
}

/// `<hex>  <ad>` ya da yalnızca `<hex>` biçimindeki SHA-256 dosyası
pub fn parse_checksum(text: &str) -> Option<String> {
    let hex = text.split_whitespace().next()?.to_ascii_lowercase();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Kurulum dosyasını indirir ve doğrular; `progress` 0–1 arası çağrılır
pub async fn download(info: &UpdateInfo, dir: &Path, progress: impl Fn(f64)) -> Result<PathBuf, String> {
    let http = client(600)?;
    let sum_text = http
        .get(&info.checksum_url)
        .send()
        .await
        .map_err(|_| "Doğrulama dosyası indirilemedi".to_string())?
        .text()
        .await
        .map_err(|_| "Doğrulama dosyası indirilemedi".to_string())?;
    let expected = parse_checksum(&sum_text).ok_or("Doğrulama dosyası geçersiz")?;
    let mut res = http.get(&info.installer_url).send().await.map_err(|_| "Kurulum dosyası indirilemedi".to_string())?;
    if !res.status().is_success() {
        return Err(format!("Kurulum dosyası indirilemedi ({})", res.status().as_u16()));
    }
    let total = res.content_length().unwrap_or(info.size).max(1);
    let mut data = Vec::with_capacity(total as usize);
    while let Some(chunk) = res.chunk().await.map_err(|_| "İndirme yarıda kaldı".to_string())? {
        data.extend_from_slice(&chunk);
        progress((data.len() as f64 / total as f64).min(1.0));
    }
    let actual = sha256_hex(&data);
    if actual != expected {
        tracing::warn!(%expected, %actual, "güncelleme doğrulanamadı");
        return Err("İndirilen dosya doğrulanamadı (SHA-256 tutmuyor); kurulmadı".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let path = dir.join(&info.installer_name);
    std::fs::write(&path, &data).map_err(|e| format!("Kurulum dosyası yazılamadı: {e}"))?;
    tracing::info!(version = %info.version, "güncelleme indirildi ve doğrulandı");
    Ok(path)
}

/// Sessiz kurulumu başlatır; çağıran ardından uygulamayı kapatmalı
pub fn launch_installer(path: &Path) -> Result<(), String> {
    std::process::Command::new(path).args(["/S", "/UPDATE"]).spawn().map(|_| ()).map_err(|e| format!("Kurulum başlatılamadı: {e}"))
}

/// Arayüzde gösterilen güncelleme durumu (uygulama bağlamında tek sinyal)
#[derive(Debug, Clone, PartialEq, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    /// 0–1
    Downloading(f64),
    Installing,
    Failed(String),
}

/// Kurulum paketiyle kurulduysa indirip kurar; taşınabilir sürümde yayın sayfasını açar
pub async fn install(info: UpdateInfo, mut status: dioxus::prelude::Signal<UpdateStatus>) {
    use dioxus::prelude::*;
    if !crate::native::desktop::is_installed() {
        let _ = webbrowser::open(&info.page_url);
        status.set(UpdateStatus::Available(info));
        return;
    }
    status.set(UpdateStatus::Downloading(0.0));
    let dir = std::env::temp_dir().join("kiroku-update");
    // İlerleme ana iş parçacığındaki sinyale kanal üzerinden aktarılır
    let (tx, mut rx) = futures_channel::mpsc::unbounded::<f64>();
    let pump = spawn(async move {
        use futures_util::StreamExt;
        let mut last = -1.0;
        while let Some(p) = rx.next().await {
            if p - last >= 0.01 {
                last = p;
                status.set(UpdateStatus::Downloading(p));
            }
        }
    });
    let result = download(&info, &dir, move |p| {
        let _ = tx.unbounded_send(p);
    })
    .await;
    pump.cancel();
    match result.and_then(|path| launch_installer(&path)) {
        Ok(()) => {
            status.set(UpdateStatus::Installing);
            crate::native::desktop::request_quit();
        }
        Err(err) => status.set(UpdateStatus::Failed(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, draft: bool, pre: bool, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            draft,
            prerelease: pre,
            body: Some("notlar".into()),
            html_url: format!("https://example.invalid/{tag}"),
            assets: assets
                .iter()
                .map(|n| Asset { name: (*n).into(), browser_download_url: format!("https://example.invalid/{n}"), size: 10 })
                .collect(),
        }
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.2.0-beta", "0.1.0"));
        assert_eq!(parse_version("1.2"), None);
    }

    #[test]
    fn picks_newest_complete_desktop_release() {
        let full = |v: &str| [format!("Kiroku-Setup-{v}.exe"), format!("Kiroku-Setup-{v}.exe.sha256")];
        let a = full("0.3.0");
        let b = full("0.2.0");
        let c = full("0.4.0");
        let releases = vec![
            rel("desktop-v0.2.0", false, false, &[b[0].as_str(), b[1].as_str()]),
            rel("desktop-v0.3.0", false, false, &[a[0].as_str(), a[1].as_str()]),
            // Ön sürüm, taslak, eksik dosyalı ve masaüstü dışı yayınlar atlanır
            rel("desktop-v0.4.0", false, true, &[c[0].as_str(), c[1].as_str()]),
            rel("desktop-v0.5.0", true, false, &[]),
            rel("desktop-v0.6.0", false, false, &["Kiroku-Setup-0.6.0.exe"]),
            rel("v9.0.0", false, false, &[]),
        ];
        let u = pick(releases, "0.1.0").unwrap();
        assert_eq!(u.version, "0.3.0");
        assert_eq!(u.installer_name, "Kiroku-Setup-0.3.0.exe");
        assert!(u.checksum_url.ends_with(".sha256"));
        assert!(pick(vec![rel("desktop-v0.1.0", false, false, &[])], "0.1.0").is_none());
    }

    #[test]
    fn checksum_file_formats() {
        let h = "a".repeat(64);
        assert_eq!(parse_checksum(&format!("{h}  Kiroku-Setup-0.2.0.exe\n")), Some(h.clone()));
        assert_eq!(parse_checksum(&h.to_uppercase()), Some(h));
        assert_eq!(parse_checksum("bozuk"), None);
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
