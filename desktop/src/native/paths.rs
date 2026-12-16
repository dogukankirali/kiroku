//! Uygulama klasörleri (Windows'ta `%APPDATA%\Kiroku\Kiroku\` altında).
//!
//! `KIROKU_HOME` ortam değişkeni verilirse her şey o klasöre yazılır (taşınabilir kullanım ve
//! testler için).

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

#[derive(Clone, Debug, PartialEq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Option<Self> {
        if let Some(home) = std::env::var_os("KIROKU_HOME").filter(|v| !v.is_empty()) {
            return Some(Self::under(Path::new(&home)));
        }
        let dirs = ProjectDirs::from("", "Kiroku", "Kiroku")?;
        Some(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_local_dir().to_path_buf(),
            log_dir: dirs.data_local_dir().join("logs"),
        })
    }

    pub fn under(root: &Path) -> Self {
        Self { config_dir: root.join("config"), data_dir: root.join("data"), log_dir: root.join("logs") }
    }

    pub fn prefs_file(&self) -> PathBuf {
        self.config_dir.join("prefs.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_under_root() {
        let p = AppPaths::under(Path::new("/tmp/k"));
        assert_eq!(p.prefs_file(), Path::new("/tmp/k/config/prefs.json"));
        assert_eq!(p.log_dir, Path::new("/tmp/k/logs"));
    }
}
