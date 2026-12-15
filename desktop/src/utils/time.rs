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
