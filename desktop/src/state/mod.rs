//! Uygulama durumu. Tek global yapı yok: her alan kendi bağlam (context) değeri.
//!
//! - [`prefs`]: yalnızca bu bilgisayara ait tercihler (diskte)
//! - [`ui`]: bildirimler (toast), kabuk odağı, gezinme
//!
//! Faz 3+: `auth`, `archive` (sayfa önbelleği), `filters`, `player`, `notifications`.

pub mod prefs;
pub mod salon_positions;
pub mod session;
pub mod sync;
pub mod ui;
