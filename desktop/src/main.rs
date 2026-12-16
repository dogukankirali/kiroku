// Windows'ta sürüm derlemesinde ayrı bir konsol penceresi açılmasın
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use dioxus_native::{Config, LogicalSize, WindowAttributes};
use kiroku_desktop::app::{App, AppProps};
use kiroku_desktop::config::{APP_VERSION, AppConfig, renderer_name};
use kiroku_desktop::native::credentials::CredentialStore;
use kiroku_desktop::native::desktop::{self, LaunchArgs};
use kiroku_desktop::native::paths::AppPaths;
use kiroku_desktop::state::prefs::{LocalPrefs, MIN_WINDOW};

fn main() {
    let args = LaunchArgs::parse(std::env::args());
    let paths = AppPaths::resolve();
    // Koruyucu `main` boyunca yaşamalı: düşünce dosyaya yazılmamış kayıtlar boşaltılır
    let _log_guard = kiroku_desktop::logging::init(paths.as_ref().map(|p| p.log_dir.as_path()));
    kiroku_desktop::logging::install_panic_hook();
    tracing::info!(version = APP_VERSION, renderer = renderer_name(), "Kiroku Masaüstü başlıyor");
    desktop::init_process();
    if args.register || args.unregister {
        desktop::run_command(&args);
        return;
    }
    // İkinci açılış: çalışan pencere öne gelir (ya da `--quit` ile kapanır), bu işlem çıkar
    if !desktop::single_instance(&args) {
        return;
    }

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

    desktop::set_close_to_tray(prefs.desktop.close_to_tray);
    // Windows ile başlarken (`--hidden`) pencere tepside gizli açılır; tepsi kapalıysa görünür
    let start_hidden = args.hidden && desktop::CLOSE_TO_TRAY.load(std::sync::atomic::Ordering::Acquire);
    let window = WindowAttributes::default()
        .with_title("Kiroku")
        .with_window_icon(window_icon())
        .with_visible(!start_hidden)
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

/// Pencere ve görev çubuğu simgesi (web'deki uygulama simgesi)
fn window_icon() -> Option<dioxus_native::winit::icon::Icon> {
    let decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/icon-256.png").as_slice()));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    (info.color_type == png::ColorType::Rgba).then_some(())?;
    dioxus_native::winit::icon::RgbaIcon::new(buf, info.width, info.height).ok().map(Into::into)
}
