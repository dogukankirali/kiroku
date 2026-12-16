//! Tasarım token'ları: renk, boşluk, köşe, yazı ve ölçüler.
//!
//! Bileşenler ham değer yazmaz; ya buradaki sabitleri (Rust hesapları için, ör. sanallaştırma)
//! ya da `base.css`'teki aynı adlı CSS değişkenlerini (`var(--…)`) kullanır. İkisi arasında
//! eşleşme `tests::css_variables_match_tokens` testiyle korunur.

/// Renkler (karanlık tema)
pub mod color {
    pub const BG: &str = "#0E0F13";
    pub const SURFACE_1: &str = "#14161C";
    pub const SURFACE_2: &str = "#1B1E26";
    pub const SURFACE_3: &str = "#242833";
    pub const HAIRLINE: &str = "#2A2E3A";
    pub const TEXT: &str = "#ECEAF2";
    pub const TEXT_MUTED: &str = "#A3A1B3";
    pub const TEXT_FAINT: &str = "#6E6C80";
    pub const ACCENT: &str = "#8B7CF6";
    pub const ACCENT_SOFT: &str = "#C4B8FF";
    pub const SUCCESS: &str = "#4CC38A";
    pub const WARNING: &str = "#E8B04B";
    pub const DANGER: &str = "#EF6B73";
    pub const INFO: &str = "#6BA8F0";

    /// `(CSS değişkeni, değer)` çiftleri: stil sayfasıyla eşleşme testi için
    pub const ALL: &[(&str, &str)] = &[
        ("--bg", BG),
        ("--surface-1", SURFACE_1),
        ("--surface-2", SURFACE_2),
        ("--surface-3", SURFACE_3),
        ("--hairline", HAIRLINE),
        ("--text", TEXT),
        ("--text-muted", TEXT_MUTED),
        ("--text-faint", TEXT_FAINT),
        ("--accent", ACCENT),
        ("--accent-soft", ACCENT_SOFT),
        ("--success", SUCCESS),
        ("--warning", WARNING),
        ("--danger", DANGER),
        ("--info", INFO),
    ];
}

/// 4 px ızgarası
pub mod space {
    pub const S1: f64 = 4.0;
    pub const S2: f64 = 8.0;
    pub const S3: f64 = 12.0;
    pub const S4: f64 = 16.0;
    pub const S5: f64 = 24.0;
    pub const S6: f64 = 32.0;
}

/// Sabit yerleşim ölçüleri. Sanallaştırma bu değerlere dayanır; CSS'teki karşılıkları
/// `components/media.rs` ve `components/table.rs` içinde bu sabitlerden üretilir.
pub mod layout {
    pub const SIDEBAR_WIDTH: f64 = 232.0;
    pub const SIDEBAR_COLLAPSED_WIDTH: f64 = 72.0;
    pub const TOPBAR_HEIGHT: f64 = 68.0;
    pub const CARD_WIDTH: f64 = 160.0;
    pub const POSTER_HEIGHT: f64 = 240.0;
    pub const CARD_HEIGHT: f64 = 300.0;
    pub const GRID_COLUMN_GAP: f64 = 18.0;
    pub const GRID_ROW_GAP: f64 = 24.0;
    /// Anime tablosu satırı: kapak 56 px + 2×8 px dolgu (web ile aynı)
    pub const TABLE_ROW_HEIGHT: f64 = 72.0;
}

/// Yazı ölçeği: (boyut px, ağırlık, satır yüksekliği)
pub mod typography {
    pub struct Style {
        pub class: &'static str,
        pub size: f64,
        pub weight: u16,
        pub line_height: f64,
        pub letter_spacing: f64,
        pub uppercase: bool,
    }

    pub const SCALE: &[Style] = &[
        Style { class: "t-display", size: 28.0, weight: 700, line_height: 1.15, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-title", size: 20.0, weight: 650, line_height: 1.2, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-heading", size: 16.0, weight: 600, line_height: 1.3, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-body", size: 14.0, weight: 400, line_height: 1.45, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-strong", size: 13.5, weight: 600, line_height: 1.35, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-meta", size: 12.0, weight: 400, line_height: 1.35, letter_spacing: 0.0, uppercase: false },
        Style { class: "t-label", size: 11.0, weight: 600, line_height: 1.3, letter_spacing: 1.2, uppercase: true },
        Style { class: "t-number", size: 24.0, weight: 650, line_height: 1.1, letter_spacing: -0.2, uppercase: false },
    ];

    /// Yazı ölçeğinden CSS sınıfları üretir (tek kaynak)
    pub fn css() -> String {
        let mut out = String::new();
        for s in SCALE {
            out.push_str(&format!(
                ".{} {{ font-size: {}px; font-weight: {}; line-height: {}; letter-spacing: {}px;{} }}\n",
                s.class,
                s.size,
                s.weight,
                s.line_height,
                s.letter_spacing,
                if s.uppercase { " text-transform: uppercase;" } else { "" }
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_variables_match_tokens() {
        let css = crate::theme::BASE_CSS;
        for (var, value) in color::ALL {
            let decl = format!("{var}: {value};");
            assert!(css.contains(&decl), "base.css içinde `{decl}` yok");
        }
    }

    #[test]
    fn typography_css_has_every_style() {
        let css = typography::css();
        for s in typography::SCALE {
            assert!(css.contains(&format!(".{} {{", s.class)));
        }
        assert!(css.contains("text-transform: uppercase"));
    }
}
