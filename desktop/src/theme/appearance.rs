//! Görünüm: karanlık/aydınlık tema ve 20 vurgu rengi (web Profil → Görünüm, `theme/customTheme.ts`).
//!
//! Web seçimi tarayıcıda (`localStorage`) saklayıp sayfayı yeniler; masaüstü bu bilgisayarın
//! tercihlerinde saklar ve stil sayfasını yeniden üreterek anında uygular. Renk adları ve sırası
//! web'dekiyle aynı. "Mor" masaüstünün kendi vurgu rengidir (#8B7CF6; web'de #7C5CFF), diğer 19 renk
//! web'deki değerlerdir.
//!
//! Uygulama: stil sayfasındaki varsayılan vurgu değerleri (hex, açık tonu ve `rgba(139, 124, 246, …)`
//! katmanları) seçilen renkle değiştirilir; aydınlık temada `:root` değişkenleri ve koyu zemine göre
//! yazılmış ince beyaz katmanlar ters çevrilir.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

pub struct AccentColor {
    pub id: &'static str,
    pub name: &'static str,
    pub hex: &'static str,
}

const fn c(id: &'static str, name: &'static str, hex: &'static str) -> AccentColor {
    AccentColor { id, name, hex }
}

pub const DEFAULT_ACCENT: &str = "mor";

pub const ACCENT_COLORS: [AccentColor; 20] = [
    c("mor", "Mor", "#8B7CF6"),
    c("lavanta", "Lavanta", "#A78BFA"),
    c("indigo", "İndigo", "#6366F1"),
    c("gece-mavisi", "Gece mavisi", "#5B8CFF"),
    c("gok", "Gök", "#38BDF8"),
    c("petrol", "Petrol", "#14A3B8"),
    c("turkuaz", "Turkuaz", "#22D3EE"),
    c("yesim", "Yeşim", "#2DD4A7"),
    c("zumrut", "Zümrüt", "#10B981"),
    c("matcha", "Matcha", "#9BCB5C"),
    c("limon", "Limon", "#D4E157"),
    c("kehribar", "Kehribar", "#F5B942"),
    c("turuncu", "Turuncu", "#FB923C"),
    c("mercan", "Mercan", "#FF7849"),
    c("kiraz", "Kiraz", "#F43F5E"),
    c("sarap", "Şarap", "#C2416B"),
    c("sakura", "Sakura", "#F06292"),
    c("fusya", "Fuşya", "#E879F9"),
    c("kahve", "Kahve", "#C08457"),
    c("monokrom", "Monokrom", "#9AA3B5"),
];

pub fn accent(id: &str) -> &'static AccentColor {
    ACCENT_COLORS.iter().find(|a| a.id == id).unwrap_or(&ACCENT_COLORS[0])
}

fn rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    (p(0), p(2), p(4))
}

fn hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `t` oranında `to` rengine yaklaştırır
fn mix(from: (u8, u8, u8), to: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let m = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round().clamp(0.0, 255.0) as u8;
    (m(from.0, to.0), m(from.1, to.1), m(from.2, to.2))
}

/// Vurgu renginin üzerindeki yazı: açık renklerde koyu, koyularda beyaz
pub fn on_accent(hex_color: &str) -> &'static str {
    let (r, g, b) = rgb(hex_color);
    let lum = 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
    if lum > 120.0 { "#0E0F13" } else { "#FFFFFF" }
}

/// Yazı olarak kullanılan vurgu tonu (`--accent-soft`): karanlıkta açık, aydınlıkta koyu
pub fn accent_soft(hex_color: &str, mode: ThemeMode) -> String {
    match mode {
        ThemeMode::Dark => hex(mix(rgb(hex_color), (255, 255, 255), 0.55)),
        ThemeMode::Light => hex(mix(rgb(hex_color), (0, 0, 0), 0.3)),
    }
}

const LIGHT_ROOT: &str = ":root {
  --bg: #F4F5F8; --surface-1: #FFFFFF; --surface-2: #EEF0F5; --surface-3: #E2E5EC; --hairline: #DDE1EA;
  --text: #12161E; --text-muted: #5B6478; --text-faint: #8A93A6;
  --success: #1F9D63; --warning: #B7791F; --danger: #D64550; --info: #2F74C9;
  --scrim: rgba(18, 22, 30, 0.45); --shadow-float: 0 16px 40px rgba(18, 22, 30, 0.16);
}
";

/// Stil sayfasına tema ve vurgu rengini uygular. Varsayılan (karanlık + mor) sayfayı değiştirmez.
pub fn apply(css: String, mode: ThemeMode, accent_id: &str) -> String {
    let a = accent(accent_id);
    if mode == ThemeMode::Dark && a.id == DEFAULT_ACCENT {
        return css;
    }
    let (r, g, b) = rgb(a.hex);
    let mut out = css
        .replace("#8B7CF6", a.hex)
        .replace("#C4B8FF", &accent_soft(a.hex, mode))
        .replace("139, 124, 246", &format!("{r}, {g}, {b}"))
        .replace("--on-accent: #0E0F13", &format!("--on-accent: {}", on_accent(a.hex)));
    if mode == ThemeMode::Light {
        // Koyu zemin için yazılmış ince beyaz katmanlar aydınlıkta koyu katman olur
        for alpha in ["0.03", "0.04", "0.05", "0.06", "0.08", "0.1)", "0.12"] {
            out = out.replace(&format!("rgba(255, 255, 255, {alpha}"), &format!("rgba(18, 22, 30, {alpha}"));
        }
        out = out.replace("rgba(14, 15, 19", "rgba(244, 245, 248");
        out.push_str(LIGHT_ROOT);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_unique_accents_like_web() {
        let mut ids: Vec<&str> = ACCENT_COLORS.iter().map(|a| a.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), 20);
        assert_eq!(accent("yok").id, "mor");
        assert_eq!(accent("kiraz").hex, "#F43F5E");
    }

    #[test]
    fn default_theme_is_untouched() {
        let css = ":root { --accent: #8B7CF6; } .x { color: rgba(139, 124, 246, 0.2); }".to_string();
        assert_eq!(apply(css.clone(), ThemeMode::Dark, "mor"), css);
    }

    #[test]
    fn accent_and_light_mode_rewrite_values() {
        let css = ":root { --accent: #8B7CF6; --accent-soft: #C4B8FF; --on-accent: #0E0F13; } .x { background: rgba(139, 124, 246, 0.2); border: 1px solid rgba(255, 255, 255, 0.06); }".to_string();
        let out = apply(css, ThemeMode::Light, "indigo");
        assert!(out.contains("--accent: #6366F1"));
        assert!(out.contains("rgba(99, 102, 241, 0.2)"));
        assert!(out.contains("rgba(18, 22, 30, 0.06)"));
        assert!(out.contains("--on-accent: #FFFFFF"));
        assert!(out.contains("--bg: #F4F5F8"));
        assert!(!out.contains("#C4B8FF"));
    }

    #[test]
    fn on_accent_contrast() {
        assert_eq!(on_accent("#D4E157"), "#0E0F13");
        assert_eq!(on_accent("#6366F1"), "#FFFFFF");
        assert_eq!(on_accent("#8B7CF6"), "#0E0F13");
    }
}
