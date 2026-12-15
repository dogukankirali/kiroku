//! Uygulama içi gezinme: sayfa listesi ve ileri/geri geçmişi.
//!
//! Masaüstünde URL yok; Dioxus Router'ın native'deki davranışı henüz olgun değil ve Kiroku'nun
//! gezinmesi düz bir sayfa listesi. Bu yüzden küçük, test edilebilir bir geçmiş yığını kullanılır.
//! Kısayollar: Alt+← / Alt+→, farenin geri/ileri tuşları.

use serde::{Deserialize, Serialize};

use crate::components::icon::IconName;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Route {
    Home,
    Anime,
    Watchlist,
    Waitlist,
    Series,
    Movies,
    Books,
    Manga,
    Library,
    Readlist,
    Salon,
    Stats,
    Settings,
    DesignSystem,
    /// Giriş / kayıt / şifre sıfırlama ve hesap özeti (kenar çubuğundaki profil alanından açılır)
    Account,
    /// Anime ayrıntı sayfası (web `/anime/detail?id=`); kenar çubuğunda Anime seçili görünür
    AnimeDetail(i64),
    /// Dizi ayrıntı sayfası (web `/series/detail?id=`)
    SeriesDetail(i64),
    /// Film ayrıntı sayfası (web `/movies/detail?id=`)
    MovieDetail(i64),
    /// Kitap ayrıntı sayfası (web `/book/detail?id=`)
    BookDetail(i64),
    /// Manga ayrıntı sayfası (web `/manga/detail?id=`)
    MangaDetail(i64),
    /// Manga okuyucu (web `/manga/read?id=&ch=`): manga ve bölüm kimliği; kabuk olmadan tam pencere
    MangaRead(i64, i64),
}

pub struct NavSection {
    pub title: &'static str,
    pub routes: &'static [Route],
}

/// Kenar çubuğu düzeni (kullanıcının istediği sıra)
pub const NAV: &[NavSection] = &[
    NavSection { title: "Kütüphane", routes: &[Route::Home, Route::Anime, Route::Watchlist, Route::Waitlist, Route::Readlist] },
    NavSection { title: "Medya", routes: &[Route::Series, Route::Movies, Route::Books, Route::Manga, Route::Library] },
    NavSection { title: "Sen", routes: &[Route::Salon, Route::Stats, Route::Settings] },
];

impl Route {
    pub fn label(self) -> &'static str {
        match self {
            Route::Home => "Ana Sayfa",
            Route::Anime => "Anime",
            Route::Watchlist => "Watchlist",
            Route::Waitlist => "Waitlist",
            Route::Series => "Diziler",
            Route::Movies => "Filmler",
            Route::Books => "Kitaplar",
            Route::Manga => "Manga",
            Route::Library => "Kitaplığım",
            Route::Readlist => "Readlist",
            Route::Salon => "Salon",
            Route::Stats => "İstatistikler",
            Route::Settings => "Ayarlar",
            Route::DesignSystem => "Tasarım sistemi",
            Route::Account => "Profil",
            Route::AnimeDetail(_) => "Anime",
            Route::SeriesDetail(_) => "Diziler",
            Route::MovieDetail(_) => "Filmler",
            Route::BookDetail(_) => "Kitaplar",
            Route::MangaDetail(_) | Route::MangaRead(..) => "Manga",
        }
    }

    /// Üst çubuktaki küçük üst başlık
    pub fn section(self) -> &'static str {
        match self {
            Route::Home | Route::Anime | Route::Watchlist | Route::Waitlist | Route::Readlist => "Kütüphane",
            Route::Series | Route::Movies | Route::Books | Route::Manga | Route::Library => "Medya",
            Route::Salon | Route::Stats => "Sen",
            Route::Settings | Route::DesignSystem => "Ayarlar",
            Route::Account => "Sen",
            Route::AnimeDetail(_) => "Kütüphane",
            Route::SeriesDetail(_) | Route::MovieDetail(_) | Route::BookDetail(_) | Route::MangaDetail(_) | Route::MangaRead(..) => "Medya",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Route::Home => IconName::Home,
            Route::Anime => IconName::Anime,
            Route::Watchlist => IconName::Watchlist,
            Route::Waitlist => IconName::Waitlist,
            Route::Series => IconName::Series,
            Route::Movies => IconName::Movie,
            Route::Books => IconName::Book,
            Route::Manga => IconName::Manga,
            Route::Library => IconName::Shelf,
            Route::Readlist => IconName::Readlist,
            Route::Salon => IconName::Salon,
            Route::Stats => IconName::Stats,
            Route::Settings => IconName::Settings,
            Route::DesignSystem => IconName::Palette,
            Route::Account => IconName::User,
            Route::AnimeDetail(_) => IconName::Anime,
            Route::SeriesDetail(_) => IconName::Series,
            Route::MovieDetail(_) => IconName::Movie,
            Route::BookDetail(_) => IconName::Book,
            Route::MangaDetail(_) | Route::MangaRead(..) => IconName::Manga,
        }
    }

    /// Kenar çubuğunda seçili görünecek sayfa (ayrıntı sayfası → Anime)
    pub fn nav_root(self) -> Route {
        match self {
            Route::AnimeDetail(_) => Route::Anime,
            Route::SeriesDetail(_) => Route::Series,
            Route::MovieDetail(_) => Route::Movies,
            Route::BookDetail(_) => Route::Books,
            Route::MangaDetail(_) | Route::MangaRead(..) => Route::Manga,
            r => r,
        }
    }

    /// Alt+1…9 kısayolu için kenar çubuğundaki sıra
    pub fn by_shortcut(n: usize) -> Option<Route> {
        NAV.iter().flat_map(|s| s.routes.iter().copied()).nth(n.checked_sub(1)?)
    }
}

/// İleri/geri geçmişi. Aynı sayfaya gitmek geçmişe eklenmez.
#[derive(Clone, Debug, PartialEq)]
pub struct History {
    back: Vec<Route>,
    current: Route,
    forward: Vec<Route>,
}

const MAX_HISTORY: usize = 50;

impl History {
    pub fn new(start: Route) -> Self {
        Self { back: Vec::new(), current: start, forward: Vec::new() }
    }

    pub fn current(&self) -> Route {
        self.current
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn push(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        self.back.push(self.current);
        if self.back.len() > MAX_HISTORY {
            self.back.remove(0);
        }
        self.current = route;
        self.forward.clear();
    }

    pub fn back(&mut self) -> bool {
        match self.back.pop() {
            Some(prev) => {
                self.forward.push(self.current);
                self.current = prev;
                true
            }
            None => false,
        }
    }

    pub fn forward(&mut self) -> bool {
        match self.forward.pop() {
            Some(next) => {
                self.back.push(self.current);
                self.current = next;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_back_forward() {
        let mut h = History::new(Route::Home);
        h.push(Route::Anime);
        h.push(Route::Books);
        assert_eq!(h.current(), Route::Books);
        assert!(h.back());
        assert_eq!(h.current(), Route::Anime);
        assert!(h.can_go_forward());
        assert!(h.forward());
        assert_eq!(h.current(), Route::Books);
        assert!(!h.forward());
    }

    #[test]
    fn new_navigation_clears_forward_and_ignores_same_page() {
        let mut h = History::new(Route::Home);
        h.push(Route::Anime);
        h.back();
        h.push(Route::Home); // aynı sayfa: değişmez
        assert!(h.can_go_forward());
        h.push(Route::Salon);
        assert!(!h.can_go_forward());
        assert_eq!(h.current(), Route::Salon);
    }

    #[test]
    fn history_is_bounded() {
        let mut h = History::new(Route::Home);
        for i in 0..200 {
            h.push(if i % 2 == 0 { Route::Anime } else { Route::Books });
        }
        let mut steps = 0;
        while h.back() {
            steps += 1;
        }
        assert_eq!(steps, MAX_HISTORY);
    }

    #[test]
    fn shortcuts_follow_sidebar_order() {
        assert_eq!(Route::by_shortcut(1), Some(Route::Home));
        assert_eq!(Route::by_shortcut(2), Some(Route::Anime));
        assert_eq!(Route::by_shortcut(0), None);
        assert_eq!(Route::by_shortcut(99), None);
    }
}
