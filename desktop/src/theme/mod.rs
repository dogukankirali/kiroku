//! Tema: token'lar ve uygulamanın tek stil sayfası.
//!
//! Stil sayfası parçalardan birleştirilir: `base.css` (değişkenler, sıfırlama, kabuk) +
//! yazı ölçeği (token'lardan üretilir) + her bileşen modülünün kendi `CSS` sabiti. Böylece bir
//! bileşenin stili kodunun yanında durur ama tek bir `<style>` olarak yüklenir.

pub mod appearance;
pub mod tokens;

/// Değişkenler, sıfırlama ve ortak yardımcı sınıflar
pub const BASE_CSS: &str = include_str!("base.css");

/// Uygulamanın tüm stil sayfası
pub fn stylesheet(reduce_motion: bool, mode: appearance::ThemeMode, accent: &str) -> String {
    let mut css = String::with_capacity(32 * 1024);
    css.push_str(BASE_CSS);
    css.push_str(&tokens::typography::css());
    for part in crate::components::STYLES {
        css.push_str(part);
        css.push('\n');
    }
    for part in crate::components::generated_styles() {
        css.push_str(&part);
        css.push('\n');
    }
    for part in crate::pages::STYLES {
        css.push_str(part);
        css.push('\n');
    }
    if reduce_motion {
        css.push_str(REDUCED_MOTION_CSS);
    }
    appearance::apply(css, mode, accent)
}

/// "Hareketi azalt" açıkken tüm animasyon ve geçişleri kapatır
const REDUCED_MOTION_CSS: &str = "* { animation: none !important; transition: none !important; }\n";
