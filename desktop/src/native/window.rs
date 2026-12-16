//! Pencere olayları: boyutu tercihlere kaydetme ve farenin geri/ileri tuşları.
//!
//! Yalnızca gerçek pencerede çalışır (`use_window` pencere bağlamı ister); headless testler bu
//! bileşeni çizmez.

use std::path::PathBuf;

use dioxus::prelude::*;
use dioxus_native::use_window_event;
use dioxus_native::winit::event::{ButtonSource, ElementState, MouseButton, WindowEvent};

use crate::state::prefs::LocalPrefs;
use crate::state::ui::Nav;

/// Görünmez yardımcı bileşen: pencere olaylarını dinler, hiçbir şey çizmez.
#[component]
pub fn WindowBridge(prefs: Signal<LocalPrefs>, nav: Nav, prefs_file: Option<PathBuf>) -> Element {
    let window = dioxus_native::use_window();
    let mut nav = nav;
    let mut prefs = prefs;
    let mut ui = crate::state::ui::use_ui();
    // Windows: tepsi simgesi, "kapatınca tepside kal" ve ikinci açılışın mesajları
    {
        let window = window.clone();
        use_hook(move || crate::native::desktop::attach_window(window.as_ref()));
    }
    use_effect(move || crate::native::desktop::set_close_to_tray(prefs.read().desktop.close_to_tray));
    // Açılıştan 15 sn sonra ve 6 saatte bir yeni sürüm denetimi (ayarlardan kapatılabilir)
    let mut update = use_context::<Signal<crate::updater::UpdateStatus>>();
    use_future(move || async move {
        use crate::updater::UpdateStatus;
        let mut wait_ms: u64 = 15_000;
        loop {
            crate::utils::time::sleep_ms(wait_ms).await;
            wait_ms = 6 * 3600 * 1000;
            let p = prefs.peek().desktop.clone();
            let busy = matches!(*update.peek(), UpdateStatus::Checking | UpdateStatus::Downloading(_) | UpdateStatus::Installing);
            if !p.check_updates || busy {
                continue;
            }
            match crate::updater::check().await {
                Ok(Some(info)) => {
                    if info.version != p.skipped_version && !matches!(*update.peek(), UpdateStatus::Available(_)) {
                        ui.info(format!("Kiroku {} hazır. Ayarlar → Güncellemeler'den kurabilirsin.", info.version));
                    }
                    update.set(UpdateStatus::Available(info));
                }
                Ok(None) => update.set(UpdateStatus::UpToDate),
                // Arka plandaki denetimin hatası sessizce günlüğe yazılır
                Err(err) => tracing::info!(%err, "güncelleme denetlenemedi"),
            }
        }
    });
    use_window_event(move |event, _| match event {
        // Mini oynatıcının küçük penceresi kalıcı boyut sayılmaz
        WindowEvent::SurfaceResized(_) if crate::components::salon_player::MINI_ACTIVE.load(std::sync::atomic::Ordering::Acquire) => {}
        WindowEvent::SurfaceResized(size) => {
            let scale = window.scale_factor().max(0.5);
            let maximized = window.is_maximized();
            let mut p = prefs.write();
            p.window_maximized = maximized;
            // Büyütülmüşken boyutu yazma: küçültünce eski boyuta dönülsün
            if !maximized {
                p.window_width = (size.width as f64 / scale).round();
                p.window_height = (size.height as f64 / scale).round();
            }
        }
        // Kapatırken bekleyen gecikmeli kaydı beklemeden hemen yaz
        WindowEvent::CloseRequested => {
            if let Some(path) = &prefs_file
                && let Err(err) = prefs.peek().save(path)
            {
                tracing::warn!(%err, "kapanışta tercihler kaydedilemedi");
            }
            tracing::info!("pencere kapatılıyor");
        }
        WindowEvent::PointerButton { state: ElementState::Pressed, button: ButtonSource::Mouse(MouseButton::Back), .. } => {
            nav.back();
        }
        WindowEvent::PointerButton { state: ElementState::Pressed, button: ButtonSource::Mouse(MouseButton::Forward), .. } => {
            nav.forward();
        }
        WindowEvent::Focused(true) => {
            let mut focus = ui.window_focus;
            let n = *focus.peek();
            focus.set(n + 1);
        }
        _ => {}
    });
    rsx! {}
}
