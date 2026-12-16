//! Masaüstü entegrasyonu (Faz 8): tek örnek, sistem tepsisi, "kapatınca tepside kal",
//! Windows ile başlat, Başlat menüsü kısayolu ve bildirim kimliği (AUMID).
//!
//! Gerçek iş yalnızca Windows'ta yapılır (`win` alt modülü); diğer sistemlerde işlevler
//! hiçbir şey yapmaz ve uygulama eskisi gibi çalışır.

use std::sync::atomic::{AtomicBool, Ordering};

/// Windows bildirimlerinin ve görev çubuğunun uygulama kimliği. Kurulum paketi Başlat menüsü
/// kısayoluna aynı kimliği yazar (`--register`); kısayol olmadan Windows toast göstermez.
pub const APP_ID: &str = "Kiroku.Desktop";

/// Pencere kapatma düğmesi uygulamadan çıkmak yerine pencereyi tepsiye gizlesin mi
pub static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(false);

/// Komut satırı: `--hidden` (Windows ile başlarken pencereyi gösterme), `--register` /
/// `--unregister` (kurulum paketi: kısayol ve otomatik başlatma), `--quit` (çalışan örneği kapat)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchArgs {
    pub hidden: bool,
    pub register: bool,
    pub unregister: bool,
    pub quit: bool,
}

impl LaunchArgs {
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Self {
        let mut out = Self::default();
        for a in args {
            match a.as_str() {
                "--hidden" => out.hidden = true,
                "--register" => out.register = true,
                "--unregister" => out.unregister = true,
                "--quit" => out.quit = true,
                _ => {}
            }
        }
        out
    }

    /// Pencere açmadan iş görüp çıkan komutlar
    pub fn is_command(&self) -> bool {
        self.register || self.unregister || self.quit
    }
}

pub fn set_close_to_tray(on: bool) {
    CLOSE_TO_TRAY.store(on && tray_supported(), Ordering::Release);
}

/// Bu sistemde tepsi, otomatik başlatma ve kısayol var mı (ayarlar bölümü buna göre görünür)
pub const fn tray_supported() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{
    attach_window, autostart_enabled, init_process, is_installed, register, request_quit, run_command, set_autostart, single_instance,
    toast_app_id,
};

#[cfg(not(windows))]
mod other {
    use super::LaunchArgs;

    pub fn init_process() {}
    /// Birincil örnek mi (Windows dışında her zaman evet)
    pub fn single_instance(_args: &LaunchArgs) -> bool {
        true
    }
    pub fn run_command(_args: &LaunchArgs) {}
    pub fn attach_window(_window: &dyn dioxus_native::winit::window::Window) {}
    pub fn request_quit() {}
    pub fn autostart_enabled() -> bool {
        false
    }
    pub fn set_autostart(_on: bool) -> Result<(), String> {
        Err("Bu sistemde desteklenmiyor".into())
    }
    pub fn is_installed() -> bool {
        false
    }
    pub fn register() -> Result<(), String> {
        Ok(())
    }
    pub fn toast_app_id() -> Option<&'static str> {
        None
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launch_args() {
        let a = LaunchArgs::parse(["kiroku.exe", "--hidden"].map(String::from));
        assert!(a.hidden && !a.is_command());
        let a = LaunchArgs::parse(["kiroku.exe", "--register", "--bilinmeyen"].map(String::from));
        assert!(a.register && a.is_command());
        assert_eq!(LaunchArgs::parse(Vec::<String>::new()), LaunchArgs::default());
    }

    #[test]
    fn close_to_tray_only_where_supported() {
        set_close_to_tray(true);
        assert_eq!(CLOSE_TO_TRAY.load(Ordering::Acquire), tray_supported());
        set_close_to_tray(false);
        assert!(!CLOSE_TO_TRAY.load(Ordering::Acquire));
    }
}
