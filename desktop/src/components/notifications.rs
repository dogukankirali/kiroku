//! Üst çubuktaki bildirim zili (web `components/layout/NotificationBell.tsx`): yeni bölüm
//! bildirimleri. 5 dakikada bir yenilenir; açınca hepsi okundu sayılır; bildirime tıklamak ilgili
//! sayfayı açar. Bildirimler alınamazsa zil sessizce boş kalır (web'deki gibi).
//!
//! Açıkken yeni bir bildirim gelirse (ilk yüklemeden sonra) `on_new` çağrılır: uygulama bunu
//! işletim sisteminin bildirimi olarak gösterir (web'de Web Push'un yaptığı iş).

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::api::notifications::{AppNotification, ago, route_for_url};
use crate::router::Route;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};
use crate::utils::time::sleep_ms;

const REFRESH_MS: u64 = 5 * 60 * 1000;

/// Yoklama aralığı; geliştirme ve uçtan uca denemeler için `KIROKU_NOTIFICATION_POLL_SECS` ile kısaltılabilir
fn refresh_ms() -> u64 {
    std::env::var("KIROKU_NOTIFICATION_POLL_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|s| *s > 0)
        .map(|s| s * 1000)
        .unwrap_or(REFRESH_MS)
}

/// Web `Badge max={99}`: 99'dan büyükse "99+"
pub fn badge_count(n: i64) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

/// Önceki yoklamadan sonra gelen okunmamış bildirimler (en yeni önce)
pub fn fresh_since(items: &[AppNotification], last_seen: i64) -> Vec<AppNotification> {
    items.iter().filter(|n| !n.read && n.id > last_seen).cloned().collect()
}

#[component]
pub fn NotificationBell(#[props(default)] on_new: EventHandler<Vec<AppNotification>>) -> Element {
    let auth = use_auth();
    let ui = use_ui();
    let mut nav = use_nav();
    let mut open = use_signal(|| false);
    let mut items = use_signal(Vec::<AppNotification>::new);
    let mut unread = use_signal(|| 0i64);
    // En büyük görülen kimlik; None: henüz ilk yükleme yapılmadı (eski bildirimler yeniden gösterilmez)
    let mut last_seen = use_signal(|| None::<i64>);

    let poll_auth = auth.clone();
    use_future(move || {
        let auth = poll_auth.clone();
        async move {
            loop {
                if let Ok(res) = auth.api.notifications().await {
                    let max_id = res.items.iter().map(|n| n.id).max().unwrap_or(0);
                    if let Some(seen) = *last_seen.peek() {
                        let fresh = fresh_since(&res.items, seen);
                        if !fresh.is_empty() {
                            on_new.call(fresh);
                        }
                    }
                    let seen = last_seen.peek().unwrap_or(0).max(max_id);
                    last_seen.set(Some(seen));
                    // Açıkken gelen yenileme okundu bilgisini geri almasın
                    if !*open.peek() {
                        unread.set(res.unread);
                        items.set(res.items);
                    }
                }
                sleep_ms(refresh_ms()).await;
            }
        }
    });

    let read_auth = auth.clone();
    let mut close = move || {
        open.set(false);
        items.write().iter_mut().for_each(|n| n.read = true);
        ui.focus_shell();
    };
    let toggle = move |e: MouseEvent| {
        e.stop_propagation();
        if open() {
            close();
            return;
        }
        open.set(true);
        if *unread.peek() > 0 {
            unread.set(0);
            let auth = read_auth.clone();
            spawn(async move {
                let _ = auth.api.notifications_read().await;
            });
        }
    };

    let count = unread();
    let list = items();
    rsx! {
        div { class: "bell",
            div {
                class: if open() { "bell-button open" } else { "bell-button" },
                id: "notification-bell",
                role: "button",
                tabindex: "0",
                title: "Bildirimler",
                aria_label: if count > 0 { format!("Bildirimler, {count} okunmamış") } else { "Bildirimler".to_string() },
                onclick: toggle,
                Icon { name: IconName::Bell }
                if count > 0 {
                    span { class: "bell-badge", id: "notification-badge", "{badge_count(count)}" }
                }
            }
            if open() {
                div { class: "click-catcher", id: "bell-catcher", onclick: move |e: MouseEvent| { e.stop_propagation(); close() } }
                div {
                    class: "bell-popover",
                    id: "notification-menu",
                    role: "menu",
                    tabindex: "-1",
                    onmounted: move |e: MountedEvent| {
                        let el = e.data();
                        spawn(async move { let _ = el.set_focus(true).await; });
                    },
                    onkeydown: move |e: KeyboardEvent| if e.key() == Key::Named(NamedKey::Escape) { e.stop_propagation(); close() },
                    div { class: "bell-head", "Bildirimler" }
                    if list.is_empty() {
                        div { class: "bell-empty", id: "notification-empty",
                            span { class: "bell-empty-text", "Henüz bildirim yok. Listendeki animelerin yeni bölümleri burada görünür." }
                            div { class: "bell-link", role: "button", id: "notification-settings",
                                onclick: move |e: MouseEvent| { e.stop_propagation(); close(); nav.go(Route::Account) },
                                "Bildirim ayarlarını aç"
                            }
                        }
                    } else {
                        div { class: "bell-list",
                            for n in list {
                                {
                                    let target = route_for_url(&n.url);
                                    let when = ago(&n.created_at, chrono::Utc::now());
                                    let class = match (n.read, target.is_some()) {
                                        (false, true) => "bell-item unread link",
                                        (false, false) => "bell-item unread",
                                        (true, true) => "bell-item link",
                                        (true, false) => "bell-item",
                                    };
                                    let body = n.body.replace('\n', " · ");
                                    rsx! {
                                        div { key: "{n.id}", class: "{class}", role: "menuitem",
                                            onclick: move |e: MouseEvent| {
                                                e.stop_propagation();
                                                close();
                                                if let Some(r) = target { nav.go(r) }
                                            },
                                            span { class: "bell-title", "{n.title}" }
                                            span { class: "bell-body", "{body} · {when}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.bell { position: relative; flex-shrink: 0; }
.bell-button { position: relative; width: 42px; height: 42px; border-radius: 21px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-muted); }
.bell-button:hover, .bell-button.open { background: var(--surface-2); color: var(--text); }
.bell-badge {
  position: absolute; top: 4px; right: 2px; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px;
  display: flex; align-items: center; justify-content: center; font-size: 10.5px; font-weight: 700; color: var(--on-accent); background: var(--accent);
}
.bell-popover {
  position: fixed; top: 62px; right: 24px; width: 340px; max-height: 440px; z-index: 60; display: flex; flex-direction: column;
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out; overflow: hidden;
}
.bell-popover:focus { outline: none; }
.bell-head { padding: 10px 16px; font-weight: 700; font-size: 14px; color: var(--text); border-bottom: 1px solid var(--hairline); flex-shrink: 0; }
.bell-list { overflow-y: auto; display: flex; flex-direction: column; }
.bell-item { display: flex; flex-direction: column; gap: 2px; padding: 10px 16px; border-bottom: 1px solid var(--hairline); }
.bell-item.link { cursor: pointer; }
.bell-item.unread { background: var(--accent-wash); }
.bell-item:hover { background: var(--surface-3); }
.bell-title { font-size: 13.5px; font-weight: 600; color: var(--text); }
.bell-body { font-size: 12.5px; color: var(--text-muted); }
.bell-empty { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 24px 16px; text-align: center; }
.bell-empty-text { font-size: 13.5px; color: var(--text-muted); line-height: 1.45; }
.bell-link { font-size: 13px; font-weight: 600; color: var(--accent-soft); cursor: pointer; padding: 4px 8px; border-radius: 6px; }
.bell-link:hover { background: var(--surface-3); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_only_unread_newer() {
        let n = |id, read| AppNotification { id, read, ..Default::default() };
        let items = vec![n(5, false), n(4, true), n(3, false)];
        assert_eq!(fresh_since(&items, 3).iter().map(|x| x.id).collect::<Vec<_>>(), vec![5]);
        assert!(fresh_since(&items, 5).is_empty());
        assert_eq!(badge_count(7), "7");
        assert_eq!(badge_count(120), "99+");
    }
}
