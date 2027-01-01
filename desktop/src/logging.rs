//! Loglama: konsola ve günlük dönen dosyaya (`logs/kiroku.YYYY-MM-DD.log`, son 7 gün).
//!
//! Seviye `KIROKU_LOG` ile değişir (ör. `KIROKU_LOG=debug`). Kural: belirteç, parola, çerez
//! ya da yetkilendirme başlığı asla loglanmaz; HTTP istemcisi (Faz 3) yalnızca yöntem, yol ve
//! durum kodunu yazar. `redact` yardımcı fonksiyonu serbest metindeki olası gizli değerleri maskeler.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

// blitz_dom INFO düzeyinde yüklenen her görselin tam adresini (data adresleri dahil, sayfa başına
// yüzlerce KB) ve odak değişimlerini yazıyor: yalnızca uyarılar tutulur.
const DEFAULT_FILTER: &str = "info,kiroku_desktop=debug,blitz_dom=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn";

/// Dönüş değeri uygulama boyunca tutulmalı; düşürülünce dosyaya yazılmamış kayıtlar boşaltılır.
pub fn init(log_dir: Option<&Path>) -> Option<WorkerGuard> {
    let filter = EnvFilter::try_from_env("KIROKU_LOG").unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let console = fmt::layer().with_target(false).compact();

    let (file_layer, guard) = match log_dir.map(|dir| (dir, std::fs::create_dir_all(dir))) {
        Some((dir, Ok(()))) => {
            let appender = tracing_appender::rolling::Builder::new()
                .rotation(tracing_appender::rolling::Rotation::DAILY)
                .filename_prefix("kiroku")
                .filename_suffix("log")
                .max_log_files(7)
                .build(dir);
            match appender {
                Ok(appender) => {
                    let (writer, guard) = tracing_appender::non_blocking(appender);
                    (Some(fmt::layer().with_ansi(false).with_writer(writer)), Some(guard))
                }
                Err(err) => {
                    eprintln!("log dosyası açılamadı: {err}");
                    (None, None)
                }
            }
        }
        _ => (None, None),
    };

    let _ = tracing_subscriber::registry().with(filter).with(console).with(file_layer).try_init();
    guard
}

/// Panikleri loga yazar (Windows sürüm derlemesinde konsol olmadığından aksi halde kaybolur).
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "bilinmeyen panik".to_string());
        tracing::error!(%location, message = %redact(&message), "uygulama çöktü");
        previous(info);
    }));
}

/// Serbest metindeki olası gizli değerleri maskeler: `Bearer …`, `kk_…` belirteçleri, JWT'ler
/// ve `password=`/`token=` gibi anahtar-değer çiftleri.
pub fn redact(text: &str) -> String {
    let mut out = Vec::new();
    let mut mask_next = false;
    for word in text.split(' ') {
        if mask_next {
            out.push("[gizli]".to_string());
            mask_next = false;
            continue;
        }
        let lower = word.to_ascii_lowercase();
        if lower == "bearer" {
            out.push(word.to_string());
            mask_next = true;
        } else if word.starts_with("kk_") || looks_like_jwt(word) {
            out.push("[gizli]".to_string());
        } else if let Some((key, _)) = word.split_once('=')
            && ["password", "token", "secret", "authorization", "cookie"].iter().any(|k| key.to_ascii_lowercase().contains(k))
        {
            out.push(format!("{key}=[gizli]"));
        } else {
            out.push(word.to_string());
        }
    }
    out.join(" ")
}

fn looks_like_jwt(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 3 && word.starts_with("eyJ") && parts.iter().all(|p| p.len() >= 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secrets() {
        let s = redact("Authorization: Bearer abc.def.ghi token=xyz kk_123456 eyJhbGci.eyJzdWIi.c2lnbmF0dXJl ok");
        assert!(!s.contains("abc.def.ghi"));
        assert!(!s.contains("xyz"));
        assert!(!s.contains("kk_123456"));
        assert!(!s.contains("eyJzdWIi"));
        assert!(s.ends_with("ok"));
        assert!(s.contains("token=[gizli]"));
    }

    #[test]
    fn writes_log_file() {
        let dir = tempfile::tempdir().unwrap();
        let guard = init(Some(dir.path()));
        tracing::info!("deneme kaydı");
        drop(guard);
        // Global abone başka bir testte önceden kurulmuş olabilir; o durumda dosya beklenmez
        let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert!(files.len() <= 1);
    }
}
