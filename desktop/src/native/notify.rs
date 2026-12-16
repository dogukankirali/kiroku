//! İşletim sisteminin bildirimleri (web'de Web Push'un gösterdiği yeni bölüm bildirimleri).
//! Windows'ta WinRT toast, Linux'ta D-Bus (`notify-rust`). Gösterilemezse yalnızca günlüğe
//! düşülür; uygulama içi zil yine çalışır. Bildirim metni günlüğe yazılmaz.

use crate::api::notifications::AppNotification;

/// (başlık, gövde): tek bildirimde kendisi, birden çoksa "N yeni bildirim" ve başlıklar
pub fn summary(fresh: &[AppNotification]) -> Option<(String, String)> {
    match fresh {
        [] => None,
        [one] => Some((one.title.clone(), one.body.clone())),
        many => Some((format!("{} yeni bildirim", many.len()), many.iter().map(|n| n.title.as_str()).collect::<Vec<_>>().join("\n"))),
    }
}

/// Yeni bildirimleri ayrı bir iş parçacığında gösterir (çağıranı bekletmez)
pub fn show_new(fresh: &[AppNotification]) {
    let Some((title, body)) = summary(fresh) else { return };
    let count = fresh.len();
    std::thread::spawn(move || match build(&title, &body).show() {
        Ok(_) => tracing::info!(count, "sistem bildirimi gösterildi"),
        Err(err) => tracing::warn!(%err, "sistem bildirimi gösterilemedi"),
    });
}

/// Tek bir bilgi bildirimi (ör. "tepside çalışıyor"); çağıranı bekletmez
pub fn show_text(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        if let Err(err) = build(&title, &body).show() {
            tracing::warn!(%err, "sistem bildirimi gösterilemedi");
        }
    });
}

fn build(title: &str, body: &str) -> notify_rust::Notification {
    let mut n = notify_rust::Notification::new();
    n.summary(title).body(body).appname("Kiroku");
    // Windows: Başlat menüsü kısayolundaki uygulama kimliği (yoksa Windows'un varsayılanı)
    #[cfg(windows)]
    if let Some(id) = crate::native::desktop::toast_app_id() {
        n.app_id(id);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_single_and_many() {
        let n = |t: &str| AppNotification { title: t.into(), body: format!("{t} gövde"), ..Default::default() };
        assert_eq!(summary(&[]), None);
        assert_eq!(summary(&[n("A")]), Some(("A".into(), "A gövde".into())));
        assert_eq!(summary(&[n("A"), n("B")]), Some(("2 yeni bildirim".into(), "A\nB".into())));
    }
}
