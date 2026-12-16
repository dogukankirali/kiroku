// Windows'ta sürüm derlemesinde ayrı bir konsol penceresi açılmasın
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use dioxus_native::{Config, LogicalSize, WindowAttributes};
use kiroku_desktop::app::{App, AppProps};
use kiroku_desktop::config::{APP_VERSION, AppConfig, renderer_name};
use kiroku_desktop::native::credentials::CredentialStore;
use kiroku_desktop::native::paths::AppPaths;
use kiroku_desktop::state::prefs::{LocalPrefs, MIN_WINDOW};

fn main() {
    let paths = AppPaths::resolve();
    // Koruyucu `main` boyunca yaşamalı: düşünce dosyaya yazılmamış kayıtlar boşaltılır
    let _log_guard = kiroku_desktop::logging::init(paths.as_ref().map(|p| p.log_dir.as_path()));
    kiroku_desktop::logging::install_panic_hook();
    tracing::info!(version = APP_VERSION, renderer = renderer_name(), "Kiroku Masaüstü başlıyor");

    let config = AppConfig::from_env().unwrap_or_else(|err| {
        tracing::error!(%err, "geçersiz yapılandırma, varsayılan sunucu kullanılıyor");
        AppConfig::default()
    });
    let prefs = paths.as_ref().map(|p| LocalPrefs::load(&p.prefs_file())).unwrap_or_default();
    if let Some(p) = &paths {
        kiroku_desktop::state::salon_positions::init(p.config_dir.join("salon-positions.json"));
    }
    if paths.is_none() {
        tracing::warn!("kullanıcı klasörü bulunamadı; tercihler ve loglar diske yazılmayacak");
    }

    let window = WindowAttributes::default()
        .with_title("Kiroku")
        .with_surface_size(LogicalSize::new(prefs.window_width, prefs.window_height))
        .with_min_surface_size(LogicalSize::new(MIN_WINDOW.0, MIN_WINDOW.1))
        .with_maximized(prefs.window_maximized);
    let paths_config = paths.as_ref().map(|p| p.config_dir.clone());
    let props = AppProps {
        native: true,
        paths,
        prefs,
        config,
        store: Some(CredentialStore::from_env(paths_config.as_deref())),
        ..Default::default()
    };
    dioxus_native::launch_cfg_with_props(App, props, vec![], vec![Box::new(Config::new().with_window_attributes(window))]);
}
