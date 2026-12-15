//! Ayarlar: yalnızca bu bilgisayara ait tercihler (kenar çubuğu, hareket, pencere) ve
//! uygulama bilgileri. Hesap ayarları (profil, avatar, şifre) Faz 6'da web'deki Profil
//! sayfasıyla aynı uç noktalara bağlanır.

use dioxus::prelude::*;

use crate::components::{Button, ButtonVariant, ConfirmationDialog, SettingsPanel, SettingsRow, Toggle};
use crate::config::{APP_VERSION, AppConfig, renderer_name};
use crate::native::paths::AppPaths;
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::use_auth;
use crate::state::ui::{use_nav, use_ui};

#[component]
pub fn SettingsPage() -> Element {
    let mut prefs = use_context::<Signal<LocalPrefs>>();
    let paths = try_use_context::<Option<AppPaths>>().flatten();
    let config = try_use_context::<AppConfig>().unwrap_or_default();
    let mut ui = use_ui();
    let mut confirm_reset = use_signal(|| false);
    let auth = use_auth();
    let mut nav = use_nav();
    let account = auth.user();
    let p = prefs();

    rsx! {
        div { class: "content settings-page", id: "content",
            div { class: "settings-stack",
                SettingsPanel { title: "Görünüm", description: "Bu tercihler yalnızca bu bilgisayarda saklanır.",
                    SettingsRow { label: "Kenar çubuğunu daralt", description: "Yalnızca simgeler görünür. Kısayol: Ctrl+B",
                        Toggle { id: "pref-sidebar", label: "Kenar çubuğunu daralt", checked: p.sidebar_collapsed, on_change: move |v| prefs.write().sidebar_collapsed = v }
                    }
                    SettingsRow { label: "Hareketi azalt", description: "Açılış, kayma ve geçiş animasyonlarını kapatır.",
                        Toggle { id: "pref-motion", label: "Hareketi azalt", checked: p.reduce_motion, on_change: move |v| prefs.write().reduce_motion = v }
                    }
                    SettingsRow { label: "Pencere boyutu", description: "Kapatırken kaydedilir, sonraki açılışta geri yüklenir.",
                        span { class: "t-meta muted nowrap", id: "pref-window",
                            if p.window_maximized { "Tam ekran" } else { "{p.window_width:.0} × {p.window_height:.0}" }
                        }
                    }
                }
                SettingsPanel { title: "Hesap", description: "Profil, avatar ve şifre ayarları web'deki Profil sayfasıyla aynı uçlara Faz 6'da bağlanır.",
                    SettingsRow { label: "Oturum",
                        description: match &account { Some(u) => format!("{} olarak giriş yapıldı", u.username), None => "Giriş yapılmadı".to_string() },
                        Button { id: "settings-account", label: if account.is_some() { "Hesabı aç" } else { "Giriş yap" }, onclick: move |_| nav.go(Route::Account) }
                    }
                    SettingsRow { label: "Sunucu", description: "Web uygulamasıyla aynı arka uç.",
                        span { class: "t-meta muted nowrap", "{config.api_origin}" }
                    }
                }
                SettingsPanel { title: "Uygulama",
                    SettingsRow { label: "Sürüm", span { class: "t-meta muted", "Kiroku Masaüstü {APP_VERSION}" } }
                    SettingsRow { label: "Çizim", description: "Arayüz Dioxus Native ile çizilir; WebView kullanılmaz.",
                        span { class: "t-meta muted nowrap", "{renderer_name()}" }
                    }
                    if let Some(paths) = paths {
                        SettingsRow { label: "Log klasörü", description: "Sorun bildirirken bu klasördeki dosyaları ekleyebilirsin. Loglarda parola ya da belirteç bulunmaz.",
                            span { class: "t-meta muted path", "{paths.log_dir.display()}" }
                        }
                        SettingsRow { label: "Tercih dosyası",
                            span { class: "t-meta muted path", "{paths.prefs_file().display()}" }
                        }
                    }
                    SettingsRow { label: "Tercihleri sıfırla", description: "Pencere boyutu, kenar çubuğu ve hareket tercihleri varsayılana döner.",
                        Button { label: "Sıfırla", variant: ButtonVariant::Danger, id: "prefs-reset", onclick: move |_| confirm_reset.set(true) }
                    }
                }
            }
            if confirm_reset() {
                ConfirmationDialog {
                    title: "Tercihler sıfırlansın mı?",
                    message: "Bu bilgisayardaki görünüm tercihleri varsayılana döner. Hesabındaki veriler etkilenmez.",
                    confirm_label: "Sıfırla",
                    destructive: true,
                    on_confirm: move |_| {
                        let last = prefs.peek().last_route;
                        prefs.set(LocalPrefs { last_route: last, ..LocalPrefs::default() });
                        confirm_reset.set(false);
                        ui.success("Tercihler sıfırlandı");
                    },
                    on_cancel: move |_| confirm_reset.set(false),
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.settings-page { display: flex; justify-content: center; }
.settings-stack { width: 100%; max-width: 760px; display: flex; flex-direction: column; gap: var(--space-5); padding-top: var(--space-3); }
.path { max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
"#;
