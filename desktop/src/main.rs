// Windows'ta sürüm derlemesinde ayrı bir konsol penceresi açılmasın
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use dioxus_native::{Config, LogicalSize, WindowAttributes};
use kiroku_desktop::app::{App, AppProps};

fn main() {
    let window = WindowAttributes::default()
        .with_title("Kiroku")
        .with_surface_size(LogicalSize::new(1360.0, 860.0))
        .with_min_surface_size(LogicalSize::new(760.0, 520.0));
    let config = Config::new().with_window_attributes(window);
    dioxus_native::launch_cfg_with_props(App, AppProps::default(), vec![], vec![Box::new(config)]);
}
