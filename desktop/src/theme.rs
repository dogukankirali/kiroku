//! Tasarım token'ları ve global stil sayfası.
//!
//! Renk, boşluk, yazı ve köşe değerleri tek yerde tutulur; bileşenler yalnızca buradaki
//! CSS değişkenlerini (`var(--…)`) ve sınıflarını kullanır. Blitz (Stylo) CSS özel
//! değişkenlerini, flexbox'ı ve grid'i destekler. Ayrıntılar: docs/desktop/DESIGN_SYSTEM.md

/// Renk token'ları (karanlık tema). Hex değerleri Rust tarafında da kullanılabilsin diye sabit.
pub mod color {
    pub const BG: &str = "#0E0F13"; // uygulama zemini (sumi)
    pub const SURFACE_1: &str = "#14161C"; // kenar çubuğu, paneller
    pub const SURFACE_2: &str = "#1B1E26"; // kartlar, girdiler
    pub const SURFACE_3: &str = "#242833"; // hover, seçili
    pub const HAIRLINE: &str = "#2A2E3A"; // ince ayraçlar
    pub const TEXT: &str = "#ECEAF2"; // birincil yazı (kâğıt beyazı)
    pub const TEXT_MUTED: &str = "#A3A1B3"; // ikincil yazı
    pub const TEXT_FAINT: &str = "#6E6C80"; // metadata, pasif
    pub const ACCENT: &str = "#8B7CF6"; // sınırlı kullanılan mor vurgu (fuji)
    pub const ACCENT_SOFT: &str = "#C4B8FF"; // lavanta ikincil vurgu
    pub const SUCCESS: &str = "#4CC38A";
    pub const WARNING: &str = "#E8B04B";
    pub const DANGER: &str = "#EF6B73";
    pub const INFO: &str = "#6BA8F0";
}

/// Uygulama genelindeki stil sayfası. Blitz'in desteklemediği özellikler (ör. `transition`)
/// kullanılmıyor; desteklenmeyen bir özellik sessizce yok sayılır, bu yüzden her yeni özellik
/// headless ekran görüntüsüyle doğrulanmalı.
pub const GLOBAL_CSS: &str = r#"
:root {
  --bg: #0E0F13;
  --surface-1: #14161C;
  --surface-2: #1B1E26;
  --surface-3: #242833;
  --hairline: #2A2E3A;
  --text: #ECEAF2;
  --text-muted: #A3A1B3;
  --text-faint: #6E6C80;
  --accent: #8B7CF6;
  --accent-soft: #C4B8FF;
  --accent-wash: rgba(139, 124, 246, 0.14);
  --success: #4CC38A;
  --warning: #E8B04B;
  --danger: #EF6B73;
  --info: #6BA8F0;

  --space-1: 4px;
  --space-2: 8px;
  --space-3: 12px;
  --space-4: 16px;
  --space-5: 24px;
  --space-6: 32px;

  --radius-s: 6px;
  --radius-m: 10px;
  --radius-l: 14px;

  --font-ui: "Inter", "Segoe UI Variable Text", "Segoe UI", "Noto Sans", "Yu Gothic UI", "Meiryo", sans-serif;
  --font-display: "Segoe UI Variable Display", "Segoe UI", "Noto Sans", sans-serif;
  --font-jp: "Yu Gothic UI", "Meiryo", "Noto Sans CJK JP", "Noto Sans JP", sans-serif;
}

* { box-sizing: border-box; }

html, body {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  background: var(--bg);
  color: var(--text);
  font-family: var(--font-ui);
  font-size: 14px;
  line-height: 1.45;
  overflow: hidden;
}

/* ---------- Kabuk ---------- */
.shell { display: flex; flex-direction: row; width: 100vw; height: 100vh; background: var(--bg); }
.shell:focus { outline: none; }

.sidebar {
  width: 232px; flex-shrink: 0; display: flex; flex-direction: column;
  background: var(--surface-1); border-right: 1px solid var(--hairline);
  padding: var(--space-4) var(--space-3);
}
.sidebar.collapsed { width: 72px; }
.brand { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-2) var(--space-5); }
.brand-mark {
  width: 34px; height: 34px; border-radius: var(--radius-m); flex-shrink: 0;
  background: var(--accent-wash); color: var(--accent-soft);
  display: flex; align-items: center; justify-content: center;
  font-family: var(--font-jp); font-size: 17px; font-weight: 700;
}
.brand-name { font-family: var(--font-display); font-size: 17px; font-weight: 650; letter-spacing: 0.2px; }
.brand-sub { font-size: 11px; color: var(--text-faint); letter-spacing: 1.5px; }
.nav-section { font-size: 11px; color: var(--text-faint); letter-spacing: 1.2px; padding: var(--space-4) var(--space-3) var(--space-2); }
.nav-item {
  display: flex; align-items: center; gap: var(--space-3); height: 38px;
  padding: 0 var(--space-3); border-radius: var(--radius-m); color: var(--text-muted); cursor: pointer;
}
.nav-item:hover { background: var(--surface-2); color: var(--text); }
.nav-item.active { background: var(--accent-wash); color: var(--text); }
.nav-item.active .nav-icon { color: var(--accent-soft); }
.nav-icon { width: 18px; height: 18px; flex-shrink: 0; color: var(--text-faint); }
.nav-label { font-size: 13.5px; font-weight: 500; }
.sidebar-spacer { flex-grow: 1; }
.profile-chip { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-m); }
.avatar {
  width: 32px; height: 32px; border-radius: 16px; flex-shrink: 0; background: var(--surface-3);
  color: var(--accent-soft); display: flex; align-items: center; justify-content: center; font-weight: 600;
}
.profile-name { font-size: 13px; font-weight: 600; }
.profile-meta { font-size: 11.5px; color: var(--text-faint); }

.main { flex-grow: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; }

/* ---------- Üst çubuk ---------- */
.topbar {
  height: 68px; flex-shrink: 0; display: flex; align-items: center; gap: var(--space-4);
  padding: 0 var(--space-6); border-bottom: 1px solid var(--hairline);
}
.page-title { font-family: var(--font-display); font-size: 20px; font-weight: 650; }
.page-kicker { font-size: 11px; color: var(--text-faint); letter-spacing: 1.4px; }
.topbar-spacer { flex-grow: 1; }
.icon-button {
  width: 36px; height: 36px; border-radius: var(--radius-m); display: flex; align-items: center; justify-content: center;
  color: var(--text-muted); cursor: pointer; border: 1px solid transparent; background: transparent;
}
.icon-button:hover { background: var(--surface-2); color: var(--text); }
.icon { width: 18px; height: 18px; }

.search {
  width: 340px; height: 38px; display: flex; align-items: center; gap: var(--space-2);
  padding: 0 var(--space-3); background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  color: var(--text-faint);
}
.search:focus-within { border-color: var(--accent); }
.search input {
  flex-grow: 1; min-width: 0; height: 30px; border: none; outline: none; background: transparent;
  color: var(--text); font-family: var(--font-ui); font-size: 13.5px;
}
.kbd { white-space: nowrap;
  font-size: 11px; color: var(--text-faint); border: 1px solid var(--hairline); border-radius: 5px; padding: 1px 6px;
}

/* ---------- Açılır menü ---------- */
.dropdown { position: relative; }
.dropdown-trigger {
  white-space: nowrap; flex-shrink: 0;
  height: 38px; display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  color: var(--text-muted); cursor: pointer; font-size: 13px;
}
.dropdown-trigger:hover { color: var(--text); }
.dropdown-trigger.open { border-color: var(--accent); color: var(--text); }
.dropdown-menu {
  position: absolute; top: 44px; right: 0; width: 210px; z-index: 30;
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  padding: var(--space-1); box-shadow: 0 16px 40px rgba(0, 0, 0, 0.45);
}
.menu-item {
  height: 34px; display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-3);
  border-radius: var(--radius-s); color: var(--text-muted); cursor: pointer; font-size: 13px;
}
.menu-item:hover { background: var(--surface-3); color: var(--text); }
.menu-item.selected { color: var(--accent-soft); }
.menu-item.danger { color: var(--danger); }
.menu-sep { height: 1px; background: var(--hairline); margin: var(--space-1) var(--space-2); }

/* ---------- İçerik ---------- */
.toolbar { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-4) var(--space-6) var(--space-2); flex-shrink: 0; }
.chip {
  white-space: nowrap; flex-shrink: 0;
  height: 28px; display: flex; align-items: center; padding: 0 var(--space-3); border-radius: 14px; cursor: pointer;
  border: 1px solid var(--hairline); color: var(--text-muted); font-size: 12.5px;
}
.chip:hover { color: var(--text); }
.chip.on { background: var(--accent-wash); border-color: var(--accent); color: var(--text); }
.toolbar-count { white-space: nowrap; font-size: 12.5px; color: var(--text-faint); margin-left: var(--space-2); }

.content { flex-grow: 1; min-height: 0; overflow-y: auto; padding: var(--space-3) var(--space-6) var(--space-6); }

.grid { display: grid; grid-template-columns: repeat(auto-fill, 160px); justify-content: start; row-gap: 24px; column-gap: 18px; }

.card { width: 160px; height: 300px; display: flex; flex-direction: column; cursor: pointer; border-radius: var(--radius-m); }
.poster {
  width: 160px; height: 240px; border-radius: var(--radius-m); overflow: hidden; position: relative;
  background: var(--surface-2); border: 1px solid var(--hairline);
}
.poster img { width: 160px; height: 240px; object-fit: cover; display: block; }
.card:hover .poster { border-color: var(--text-faint); }
.card.selected .poster { border: 2px solid var(--accent); }
.poster-badge {
  position: absolute; left: 8px; top: 8px; height: 20px; padding: 0 7px; border-radius: 10px;
  background: rgba(14, 15, 19, 0.78); font-size: 11px; font-weight: 600; display: flex; align-items: center;
}
.poster-score {
  position: absolute; right: 8px; bottom: 8px; height: 22px; padding: 0 7px; border-radius: 6px;
  background: rgba(14, 15, 19, 0.82); color: var(--warning); font-size: 12px; font-weight: 700; display: flex; align-items: center;
}
.progress { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: rgba(255, 255, 255, 0.12); }
.progress-fill { height: 3px; background: var(--accent); }
.card-title { margin-top: 9px; font-size: 13.5px; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.card-meta { font-size: 12px; color: var(--text-faint); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

.status-watching { color: var(--info); }
.status-completed { color: var(--success); }
.status-planning { color: var(--accent-soft); }
.status-paused { color: var(--warning); }
.status-dropped { color: var(--danger); }

.empty { padding: 80px 0; text-align: center; color: var(--text-faint); }
.empty-title { font-size: 16px; color: var(--text-muted); font-weight: 600; margin-bottom: 6px; }

/* ---------- Durum çubuğu (prototip ölçümleri) ---------- */
.statusbar {
  white-space: nowrap; overflow: hidden;
  height: 28px; flex-shrink: 0; display: flex; align-items: center; gap: var(--space-5); padding: 0 var(--space-6);
  border-top: 1px solid var(--hairline); color: var(--text-faint); font-size: 11.5px; background: var(--surface-1);
}

/* ---------- Modal ---------- */
.overlay {
  position: absolute; left: 0; top: 0; width: 100%; height: 100%; z-index: 50;
  background: rgba(6, 7, 10, 0.72); display: flex; align-items: center; justify-content: center;
}
.modal {
  width: 720px; display: flex; flex-direction: row; gap: var(--space-5); padding: var(--space-5);
  background: var(--surface-1); border: 1px solid var(--hairline); border-radius: var(--radius-l);
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55);
}
.modal-poster { width: 200px; height: 300px; border-radius: var(--radius-m); overflow: hidden; flex-shrink: 0; background: var(--surface-2); }
.modal-poster img { width: 200px; height: 300px; object-fit: cover; }
.modal-body { flex-grow: 1; display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.modal-title { font-family: var(--font-display); font-size: 24px; font-weight: 700; line-height: 1.2; }
.modal-sub { color: var(--text-muted); font-size: 13px; }
.meta-row { display: flex; gap: var(--space-5); margin-top: var(--space-3); }
.meta-label { font-size: 11px; color: var(--text-faint); letter-spacing: 1px; }
.meta-value { font-size: 15px; font-weight: 600; }
.genres { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-2); }
.genre { font-size: 12px; color: var(--text-muted); background: var(--surface-2); border-radius: 12px; padding: 3px 10px; }
.modal-actions { display: flex; gap: var(--space-2); margin-top: auto; justify-content: flex-end; }
.button {
  height: 36px; padding: 0 var(--space-4); border-radius: var(--radius-m); display: flex; align-items: center;
  font-size: 13px; font-weight: 600; cursor: pointer; border: 1px solid var(--hairline); background: var(--surface-2); color: var(--text);
}
.button:hover { background: var(--surface-3); }
.button.primary { background: var(--accent); border-color: var(--accent); color: #0E0F13; }

/* ---------- Sağ tık menüsü ve bildirim ---------- */
.context-menu {
  position: absolute; z-index: 60; width: 220px; padding: var(--space-1);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
}
.click-catcher { position: absolute; left: 0; top: 0; width: 100%; height: 100%; z-index: 40; }
.toast {
  position: absolute; left: 50%; bottom: 44px; z-index: 70; margin-left: -180px; width: 360px;
  padding: var(--space-3) var(--space-4); border-radius: var(--radius-m);
  background: var(--surface-3); border: 1px solid var(--hairline); color: var(--text); font-size: 13px;
}
"#;
