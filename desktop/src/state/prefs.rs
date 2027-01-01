//! Yalnızca bu bilgisayara ait tercihler (bulut verisi değil).
//!
//! `%APPDATA%\Kiroku\Kiroku\config\prefs.json` içinde JSON olarak tutulur. Bulut verisi (anime,
//! puanlar, notlar…) burada asla saklanmaz; o veri yalnızca API'den gelir. Dosya bozuksa ya da
//! sürüm farklıysa varsayılanlara dönülür ve bozuk dosya `.bak` olarak bırakılır.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::router::Route;

fn route_or_home<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Route, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or(Route::Home))
}

pub const PREFS_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalPrefs {
    pub version: u32,
    /// Mantıksal piksel (ölçekten bağımsız)
    pub window_width: f64,
    pub window_height: f64,
    pub window_maximized: bool,
    pub sidebar_collapsed: bool,
    /// Kaldırılmış bir sayfa (ör. eski "İstatistikler") kayıtlıysa Ana Sayfa'ya döner, diğer tercihler korunur
    #[serde(deserialize_with = "route_or_home")]
    pub last_route: Route,
    /// Animasyonları kapat (erişilebilirlik)
    pub reduce_motion: bool,
    /// Anime tablosu: sayfa başına satır (web'de `localStorage.tableRowsPerPage`)
    pub table_rows_per_page: usize,
    /// Anime tablosu: gizlenen sütunların kimlikleri (web'de `localStorage.tableHiddenColumns`)
    pub table_hidden_columns: Vec<String>,
    /// Anime sayfası kart görünümünde mi (web `localStorage.viewMode`, varsayılan kart)
    pub anime_grid_view: bool,
    /// Kart ızgarası sütun sayısı 5–10 (web `localStorage.gridSize`)
    pub anime_grid_columns: usize,
    /// Profil → Görünüm (web `localStorage.kirokuMode`)
    pub theme_mode: crate::theme::appearance::ThemeMode,
    /// Profil → Görünüm vurgu rengi kimliği (web `localStorage.kirokuAccent`)
    pub accent: String,
    /// Profil → öneriler: "İlgilenmiyorum" denen AniList kimlikleri, kullanıcı kimliğine göre
    /// (web `localStorage["kiroku:discover-hidden:<id>"]`, son 2000)
    pub discover_hidden: std::collections::BTreeMap<String, Vec<i64>>,
    /// Diziler kart görünümünde mi (web `localStorage.kirokuSeriesView`, varsayılan ızgara)
    pub series_grid_view: bool,
    /// Filmler kart görünümünde mi (web `localStorage.kirokuMoviesView`)
    pub movies_grid_view: bool,
    /// Kitaplar kart görünümünde mi (web `localStorage.kirokuBooksView`)
    pub books_grid_view: bool,
    /// Manga kart görünümünde mi (web `localStorage.kirokuMangaView`)
    pub manga_grid_view: bool,
    /// Manga kütüphanem: tür, adres, kullanıcı, yerel klasör (şifre kimlik deposunda; web
    /// `localStorage.kirokuMangaLibrary`)
    pub manga_library: crate::manga_library::LibraryConfig,
    /// Okuyucu ayarları (web `localStorage.kirokuReader`)
    pub reader: ReaderSettings,
    /// Bölüm kimliğine göre kalınan sayfa (web `kirokuReaderPos:<id>`); en fazla 500 kayıt
    pub reader_positions: std::collections::BTreeMap<i64, usize>,
    /// Salon video kütüphanesi: tür, adres, yerel klasör (anahtar kimlik deposunda; web
    /// `localStorage.kirokuVideoLibrary`)
    pub video_library: crate::video_library::VideoLibraryConfig,
    /// Anime kimliğine göre seçilen kütüphane klasörü (web `kirokuSalonFolders`)
    pub salon_folders: std::collections::BTreeMap<i64, String>,
    /// Oynatıcı tercihleri: ses, altyazı, dil seçimleri ve altyazı görünümü (web `kirokuSalon`)
    pub salon: SalonPrefs,
    /// Masaüstüne özgü: tepsi ve güncelleme tercihleri (web'de karşılığı yok)
    pub desktop: DesktopPrefs,
}

/// Masaüstüne özgü tercihler. "Windows ile başlat" kayıt defterinde tutulur, burada değil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopPrefs {
    /// Pencereyi kapatınca uygulama tepside çalışmaya devam eder (bildirimler gelmeye devam eder)
    pub close_to_tray: bool,
    /// Açılışta ve 6 saatte bir yeni sürüm denetlenir
    pub check_updates: bool,
    /// "Bu sürümü atla" denen sürüm
    pub skipped_version: String,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        Self { close_to_tray: true, check_updates: true, skipped_version: String::new() }
    }
}

/// Web `Prefs` (SalonPlayer): ses düzeyi, altyazı açık mı, tercih edilen ses/altyazı dili ve
/// altyazı görünümü
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SalonPrefs {
    /// 0–1
    pub volume: f64,
    pub captions: bool,
    /// Son seçilen ses izinin dili (ISO 639-2, ör. "jpn"); boşsa dosyanın varsayılanı
    pub audio_lang: String,
    /// Son seçilen altyazı dili; "off" kapalı, boşsa "tur"
    pub sub_lang: String,
    pub sub_style: SubStyle,
}

impl Default for SalonPrefs {
    fn default() -> Self {
        Self { volume: 1.0, captions: true, audio_lang: String::new(), sub_lang: String::new(), sub_style: SubStyle::default() }
    }
}

/// Altyazı görünümü (web `SubStyle`): boyut çarpanı, alttan uzaklık (%), arka plan saydamlığı, renk
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubStyle {
    pub size: f64,
    pub bottom: f64,
    pub bg: f64,
    pub color: String,
}

impl Default for SubStyle {
    fn default() -> Self {
        Self { size: 1.0, bottom: 6.0, bg: 0.6, color: "#ffffff".into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReaderSettings {
    /// Dikey (webtoon) mu, sayfa sayfa mı
    pub vertical: bool,
    /// Sağdan sola
    pub rtl: bool,
    /// Genişliğe (true) ya da yüksekliğe sığdır
    pub fit_width: bool,
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self { vertical: true, rtl: false, fit_width: true }
    }
}

/// Kalınan sayfa kaydının üst sınırı
pub const MAX_READER_POSITIONS: usize = 500;

impl LocalPrefs {
    /// Okuyucu konumunu yazar; ilk ve son sayfada kayıt silinir (web: `page > 0 && page < count - 1`)
    pub fn set_reader_position(&mut self, chapter_id: i64, page: usize, count: usize) {
        if page > 0 && page + 1 < count {
            self.reader_positions.insert(chapter_id, page);
            while self.reader_positions.len() > MAX_READER_POSITIONS {
                // En eski (en küçük kimlikli) kayıt atılır
                let first = *self.reader_positions.keys().next().expect("boş değil");
                self.reader_positions.remove(&first);
            }
        } else {
            self.reader_positions.remove(&chapter_id);
        }
    }
}

impl Default for LocalPrefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            window_width: 1360.0,
            window_height: 860.0,
            window_maximized: false,
            sidebar_collapsed: false,
            last_route: Route::Home,
            reduce_motion: false,
            table_rows_per_page: 10,
            table_hidden_columns: Vec::new(),
            anime_grid_view: true,
            anime_grid_columns: 5,
            theme_mode: crate::theme::appearance::ThemeMode::Dark,
            accent: crate::theme::appearance::DEFAULT_ACCENT.to_string(),
            discover_hidden: Default::default(),
            series_grid_view: true,
            movies_grid_view: true,
            books_grid_view: true,
            manga_grid_view: true,
            manga_library: Default::default(),
            reader: ReaderSettings::default(),
            reader_positions: Default::default(),
            video_library: Default::default(),
            salon_folders: Default::default(),
            salon: SalonPrefs::default(),
            desktop: DesktopPrefs::default(),
        }
    }
}

pub const MIN_WINDOW: (f64, f64) = (760.0, 520.0);

impl LocalPrefs {
    /// Dosyadan okur; yoksa ya da okunamazsa varsayılan döner (hata loglanır, uygulama açılır).
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<LocalPrefs>(&text) {
                Ok(p) if p.version == PREFS_VERSION => p.sanitized(),
                Ok(p) => {
                    tracing::warn!(version = p.version, "tercih dosyasının sürümü farklı, varsayılanlar kullanılıyor");
                    Self::default()
                }
                Err(err) => {
                    tracing::warn!(%err, "tercih dosyası bozuk, yedeklenip varsayılanlar kullanılıyor");
                    let _ = std::fs::rename(path, path.with_extension("json.bak"));
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                tracing::warn!(%err, "tercih dosyası okunamadı");
                Self::default()
            }
        }
    }

    /// Geçici dosyaya yazıp yeniden adlandırır: yazma yarıda kesilirse eski dosya bozulmaz.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp: PathBuf = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).expect("tercihler serileştirilebilir"))?;
        std::fs::rename(&tmp, path)
    }

    /// Ekran dışına taşmış ya da anlamsız pencere boyutlarını düzeltir.
    pub fn sanitized(mut self) -> Self {
        let valid = |v: f64| v.is_finite() && v > 0.0;
        let d = Self::default();
        if !valid(self.window_width) {
            self.window_width = d.window_width;
        }
        if !valid(self.window_height) {
            self.window_height = d.window_height;
        }
        self.window_width = self.window_width.clamp(MIN_WINDOW.0, 7680.0);
        self.window_height = self.window_height.clamp(MIN_WINDOW.1, 4320.0);
        if !crate::components::table::ROWS_PER_PAGE_OPTIONS.contains(&self.table_rows_per_page) {
            self.table_rows_per_page = d.table_rows_per_page;
        }
        if !(crate::components::anime_grid::GRID_MIN_COLUMNS..=crate::components::anime_grid::GRID_MAX_COLUMNS)
            .contains(&self.anime_grid_columns)
        {
            self.anime_grid_columns = d.anime_grid_columns;
        }
        if matches!(
            self.last_route,
            Route::DesignSystem
                | Route::Account
                | Route::SeriesDetail(_)
                | Route::MovieDetail(_)
                | Route::BookDetail(_)
                | Route::MangaDetail(_)
                | Route::MangaRead(..)
        ) {
            self.last_route = Route::Home;
        }
        self
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn removed_route_falls_back_to_home() {
        let mut v = serde_json::to_value(LocalPrefs { sidebar_collapsed: true, ..LocalPrefs::default() }).unwrap();
        v["last_route"] = serde_json::json!("Stats");
        let p: LocalPrefs = serde_json::from_value(v).unwrap();
        assert_eq!(p.last_route, Route::Home);
        assert!(p.sidebar_collapsed);
    }
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        let prefs = LocalPrefs { sidebar_collapsed: true, last_route: Route::Books, window_width: 1000.0, ..Default::default() };
        prefs.save(&path).unwrap();
        assert_eq!(LocalPrefs::load(&path), prefs);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(LocalPrefs::load(&dir.path().join("yok.json")), LocalPrefs::default());
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, "{ bozuk").unwrap();
        assert_eq!(LocalPrefs::load(&path), LocalPrefs::default());
        assert!(dir.path().join("prefs.json.bak").exists());
    }

    #[test]
    fn unknown_fields_and_missing_fields_are_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, r#"{"version":1,"sidebar_collapsed":true,"gelecekte_eklenecek":5}"#).unwrap();
        let p = LocalPrefs::load(&path);
        assert!(p.sidebar_collapsed);
        assert_eq!(p.window_width, 1360.0);
    }

    #[test]
    fn sanitizes_table_rows_per_page() {
        let p = LocalPrefs { table_rows_per_page: 7, ..Default::default() }.sanitized();
        assert_eq!(p.table_rows_per_page, 10);
        let p = LocalPrefs { table_rows_per_page: 50, ..Default::default() }.sanitized();
        assert_eq!(p.table_rows_per_page, 50);
    }

    #[test]
    fn reader_positions_are_bounded() {
        let mut p = LocalPrefs::default();
        p.set_reader_position(5, 3, 10);
        assert_eq!(p.reader_positions.get(&5), Some(&3));
        p.set_reader_position(5, 9, 10);
        assert_eq!(p.reader_positions.get(&5), None);
        for i in 0..(MAX_READER_POSITIONS as i64 + 5) {
            p.set_reader_position(i + 100, 1, 10);
        }
        assert_eq!(p.reader_positions.len(), MAX_READER_POSITIONS);
        assert!(!p.reader_positions.contains_key(&100));
    }

    #[test]
    fn sanitizes_window_size() {
        let p = LocalPrefs { window_width: 10.0, window_height: f64::NAN, ..Default::default() }.sanitized();
        assert_eq!(p.window_width, MIN_WINDOW.0);
        assert_eq!(p.window_height, 860.0);
    }
}
