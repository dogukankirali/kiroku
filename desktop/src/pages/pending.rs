//! Henüz API'ye bağlanmamış sayfalar için dürüst durum ekranı: sahte veri göstermez, sayfanın
//! web'deki karşılığını ve hangi fazda geleceğini söyler.

use dioxus::prelude::*;

use crate::components::EmptyState;
use crate::router::Route;
use crate::state::ui::use_nav;

/// (web'deki karşılığı, geleceği faz)
pub fn page_plan(route: Route) -> (&'static str, u8) {
    match route {
        Route::Home => ("Ana sayfadaki özet, yayın takvimi ve son eklenenler", 6),
        Route::Anime => ("Anime arşivi: ızgara/tablo, filtreler, ekleme ve düzenleme", 4),
        Route::Watchlist => ("Sıradaki izlemeler ve sürükle-bırak sıralama", 5),
        Route::Waitlist => ("Yayınlanmasını beklediklerin ve bölüm sayaçları", 5),
        Route::Series => ("Dizi arşivi ve sezon/bölüm takibi", 5),
        Route::Movies => ("Film arşivi", 5),
        Route::Books => ("Kitap arşivi ve okuma ilerlemesi", 5),
        Route::Manga => ("Manga listesi, bölüm kaynakları, MangaDex okuyucu ve CBZ", 5),
        Route::Library => ("Fiziksel ciltlerin (Kitaplığım)", 5),
        Route::Readlist => ("Sıradaki okumalar ve sürükle-bırak sıralama", 5),
        Route::Salon => ("Yerel video kütüphanesi ve oynatıcı", 7),
        Route::Stats => ("İzleme ve okuma istatistikleri", 6),
        Route::Settings | Route::DesignSystem | Route::Account => ("", 2),
        Route::AnimeDetail(_) => ("Anime ayrıntı sayfası", 4),
        Route::SeriesDetail(_) | Route::MovieDetail(_) | Route::BookDetail(_) | Route::MangaDetail(_) | Route::MangaRead(..) => {
            ("Ayrıntı sayfası", 5)
        }
    }
}

/// Sayının bulunma eki (3'te, 6'da, 7'de)
pub fn locative(n: u8) -> &'static str {
    match n % 10 {
        3..=5 => "te",
        6 | 9 | 0 => "da",
        _ => "de",
    }
}

#[component]
pub fn PendingPage(route: Route) -> Element {
    let mut nav = use_nav();
    let (what, phase) = page_plan(route);
    rsx! {
        div { class: "content pending-page", id: "content",
            EmptyState {
                icon: route.icon(),
                title: "{route.label()} henüz bağlanmadı",
                message: "{what} burada olacak. Bu sayfa web'deki karşılığıyla aynı özelliklerle Faz {phase}'{locative(phase)} hesabına bağlanacak; o zamana kadar örnek veri gösterilmez.",
                action_label: "Tasarım sistemini aç",
                on_action: move |_| nav.go(Route::DesignSystem),
            }
        }
    }
}

pub const CSS: &str = r#"
.pending-page { display: flex; flex-direction: column; align-items: center; justify-content: center; }
"#;
