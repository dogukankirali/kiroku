//! Sayfalar. Faz 2'de yalnızca Ayarlar ve Tasarım sistemi gerçek içerik taşır; veri sayfaları
//! API bağlantısı (Faz 3+) gelene kadar bunu açıkça söyleyen bir durum ekranı gösterir.
//! Örnek veri yalnızca Tasarım sistemi sayfasında ve "örnek veri" etiketiyle kullanılır.

pub mod account;
pub mod anime;
pub mod anime_detail;
pub mod anime_form;
pub mod books;
pub mod design_system;
pub mod home;
pub mod library;
pub mod manga;
pub mod manga_detail;
pub mod manga_reader;
pub mod palette;
pub mod pending;
pub mod profile;
pub mod readlist;
pub mod screen;
pub mod search;
pub mod settings;
pub mod waitlist;
pub mod watchlist;

use dioxus::prelude::*;

use crate::router::Route;

pub const STYLES: &[&str] = &[
    crate::app::CSS,
    design_system::CSS,
    settings::CSS,
    pending::CSS,
    account::CSS,
    anime::CSS,
    anime_form::CSS,
    anime_detail::CSS,
    search::CSS,
    watchlist::CSS,
    waitlist::CSS,
    palette::CSS,
    profile::CSS,
    screen::CSS,
    books::CSS,
    home::CSS,
    library::CSS,
    manga::CSS,
    manga_detail::CSS,
    manga_reader::CSS,
    crate::state::sync::CSS,
];

#[component]
pub fn PageView(route: Route) -> Element {
    match route {
        Route::Settings => rsx! { settings::SettingsPage {} },
        Route::DesignSystem => rsx! { design_system::DesignSystemPage {} },
        Route::Account => rsx! { account::AccountPage {} },
        Route::Anime => rsx! { anime::AnimePage {} },
        Route::AnimeDetail(id) => rsx! {
            for i in [id] {
                anime_detail::AnimeDetailPage { key: "{i}", id: i }
            }
        },
        Route::Home => rsx! { home::HomePage {} },
        Route::Watchlist => rsx! { watchlist::WatchlistPage {} },
        Route::Readlist => rsx! { readlist::ReadlistPage {} },
        Route::Waitlist => rsx! { waitlist::WaitlistPage {} },
        // Tek kökte `key` farklı match kollarında bileşeni yeniden kurmuyor (Diziler → Filmler
        // eski listeyi gösteriyordu); tek elemanlı anahtarlı liste kök değişince yeniden kurar.
        Route::Series | Route::Movies => {
            let kind = if route == Route::Series { crate::api::screen::ScreenKind::Series } else { crate::api::screen::ScreenKind::Movie };
            rsx! {
                for k in [kind] {
                    screen::ScreenLibraryPage { key: "{k:?}", kind: k }
                }
            }
        }
        Route::Books => rsx! { books::BookLibraryPage {} },
        Route::BookDetail(id) => rsx! {
            for i in [id] {
                books::BookDetailPage { key: "{i}", id: i }
            }
        },
        Route::Manga => rsx! { manga::MangaLibraryPage {} },
        Route::Library => rsx! { library::ShelfLibraryPage {} },
        Route::MangaDetail(id) => rsx! {
            for i in [id] {
                manga_detail::MangaDetailPage { key: "{i}", id: i }
            }
        },
        Route::MangaRead(m, c) => rsx! {
            for (mi, ci) in [(m, c)] {
                manga_reader::MangaReaderPage { key: "{mi}-{ci}", manga_id: mi, chapter_id: ci }
            }
        },
        Route::SeriesDetail(_) | Route::MovieDetail(_) => {
            let (kind, id) = match route {
                Route::SeriesDetail(id) => (crate::api::screen::ScreenKind::Series, id),
                Route::MovieDetail(id) => (crate::api::screen::ScreenKind::Movie, id),
                _ => unreachable!(),
            };
            rsx! {
                for (k, i) in [(kind, id)] {
                    screen::ScreenDetailPage { key: "{k:?}-{i}", kind: k, id: i }
                }
            }
        }
        other => rsx! { pending::PendingPage { route: other } },
    }
}
