//! Zamanlayıcılar. Dioxus Native'in kendi zamanlayıcısı yok; Tokio'ya bağlanmamak için kısa
//! beklemeler ayrı bir iş parçacığı + tek seferlik kanal ile yapılır (bildirim süresi gibi).

use std::time::Duration;

pub async fn sleep(duration: Duration) {
    let (tx, rx) = futures_channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(duration);
        let _ = tx.send(());
    });
    let _ = rx.await;
}

pub async fn sleep_ms(ms: u64) {
    sleep(Duration::from_millis(ms)).await
}

/// Kare zamanlayıcısı: alıcı düşürülene kadar her `ms` milisaniyede bir sinyal gönderir (tek iş
/// parçacığı; çark animasyonu gibi kısa süreli kare kare güncellemeler için).
pub fn ticker(ms: u64) -> futures_channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures_channel::mpsc::unbounded::<()>();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(ms));
            if tx.unbounded_send(()).is_err() {
                break;
            }
        }
    });
    rx
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` zaman eğrisi; `t` 0–1
pub fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let bez = |a: f64, b: f64, s: f64| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3);
    // x(s) = t'yi ikiye bölmeyle çöz (x monoton)
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if bez(x1, x2, mid) < t { lo = mid } else { hi = mid }
    }
    bez(y1, y2, (lo + hi) / 2.0)
}
