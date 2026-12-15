//! Sayfalar. Faz 2'de yalnızca Ayarlar ve Tasarım sistemi gerçek içerik taşır; veri sayfaları
//! API bağlantısı (Faz 3+) gelene kadar bunu açıkça söyleyen bir durum ekranı gösterir.
//! Örnek veri yalnızca Tasarım sistemi sayfasında ve "örnek veri" etiketiyle kullanılır.

pub mod account;
pub mod anime;
pub mod anime_detail;
pub mod anime_form;
pub mod design_system;
pub mod palette;
pub mod pending;
pub mod profile;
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
    crate::state::sync::CSS,
];

#[component]
pub fn PageView(route: Route) -> Element {
    match route {
        Route::Settings => rsx! { settings::SettingsPage {} },
        Route::DesignSystem => rsx! { design_system::DesignSystemPage {} },
        Route::Account => rsx! { account::AccountPage {} },
        Route::Anime => rsx! { anime::AnimePage {} },
        Route::AnimeDetail(id) => rsx! { anime_detail::AnimeDetailPage { key: "{id}", id } },
        Route::Watchlist => rsx! { watchlist::WatchlistPage {} },
        Route::Waitlist => rsx! { waitlist::WaitlistPage {} },
        other => rsx! { pending::PendingPage { route: other } },
    }
}
