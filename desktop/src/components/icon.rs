//! Satır içi SVG ikonlar (24×24, 1.75 çizgi). Blitz `svg` özelliğiyle usvg üzerinden çizer;
//! ikon fontu ya da harici dosya yok, renk `currentColor` ile yazı renginden gelir.

use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    Home,
    Anime,
    Watchlist,
    Waitlist,
    Series,
    Movie,
    Book,
    Manga,
    Shelf,
    Readlist,
    Salon,
    Stats,
    Settings,
    Palette,
    Search,
    Bell,
    Sort,
    Collapse,
    Cloud,
    Close,
    Back,
    Forward,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Check,
    Star,
    StarFilled,
    Plus,
    Minus,
    ArrowUp,
    ArrowDown,
    Filter,
    Grid,
    List,
    Grip,
    Info,
    Warning,
    Trash,
    Edit,
    Folder,
    ListAdd,
    Sync,
    Tv,
    External,
    ChevronsLeft,
    ChevronsRight,
    Columns,
    User,
    Logout,
    Eye,
    EyeOff,
    Upload,
    Image,
    Calendar,
    Hourglass,
    DoneAll,
    PlayCircle,
    CheckCircle,
    BookmarkAdd,
    Heart,
    BookmarkFilled,
    Trophy,
    Sparkle,
    Dice,
    Key,
    Copy,
    Moon,
    Sun,
    Shuffle,
    Camera,
    Play,
    Pause,
    SkipPrev,
    SkipNext,
    VolumeHigh,
    VolumeLow,
    VolumeMute,
    Captions,
    MiniPlayer,
    Theater,
    TheaterExit,
    Fullscreen,
    FullscreenExit,
}

#[component]
pub fn Icon(name: IconName, #[props(default = "icon".to_string())] class: String) -> Element {
    let body = match name {
        IconName::Home => rsx! { path { d: "M3 11.5 12 4l9 7.5" } path { d: "M5.5 10v9.5h13V10" } },
        IconName::Anime => {
            rsx! { rect { x: "3", y: "5", width: "18", height: "13", rx: "2.5" } path { d: "M10 9.2v4.6l4-2.3z" } path { d: "M8 21h8" } }
        }
        IconName::Watchlist => rsx! { path { d: "M6 3.5h12v17l-6-4-6 4z" } },
        IconName::Waitlist => rsx! { circle { cx: "12", cy: "12", r: "8.5" } path { d: "M12 7.5V12l3 2" } },
        IconName::Series => rsx! { rect { x: "3", y: "6", width: "18", height: "12", rx: "2" } path { d: "M8 3l4 3 4-3" } },
        IconName::Movie => {
            rsx! { rect { x: "3.5", y: "4", width: "17", height: "16", rx: "2" } path { d: "M3.5 9h17M8 4v5M13 4v5M3.5 15h17" } }
        }
        IconName::Book => {
            rsx! { path { d: "M4 5.5c3-1.5 5.5-1.5 8 0v14c-2.5-1.5-5-1.5-8 0z" } path { d: "M12 5.5c2.5-1.5 5-1.5 8 0v14c-3-1.5-5.5-1.5-8 0" } }
        }
        IconName::Manga => rsx! { rect { x: "4", y: "3.5", width: "16", height: "17", rx: "2" } path { d: "M12 3.5v17M4 10h8M12 14h8" } },
        IconName::Shelf => {
            rsx! { path { d: "M3.5 20.5h17" } rect { x: "5", y: "5", width: "3.5", height: "15.5", rx: "0.8" } rect { x: "10", y: "7", width: "3.5", height: "13.5", rx: "0.8" } path { d: "M15.5 8.5l3.2-.9 3 12.1-3.2.8z" } }
        }
        IconName::Readlist => rsx! { path { d: "M6 3.5h12v17l-6-4-6 4z" } path { d: "M9 10l2 2 4-4" } },
        IconName::Salon => rsx! { circle { cx: "12", cy: "12", r: "8.5" } path { d: "M10.2 8.8v6.4l5-3.2z" } },
        IconName::Stats => rsx! { path { d: "M4 20V10M10 20V4M16 20v-7M21 20H3" } },
        IconName::Settings => {
            rsx! { circle { cx: "12", cy: "12", r: "3" } path { d: "M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8" } }
        }
        IconName::Palette => {
            rsx! { path { d: "M12 3.5a8.5 8.5 0 1 0 0 17c1.2 0 1.8-.9 1.4-1.9-.5-1.2.3-2.3 1.5-2.3h1.6a4 4 0 0 0 4-4C20.5 7.2 16.7 3.5 12 3.5z" } circle { cx: "7.8", cy: "11", r: "1" } circle { cx: "10.5", cy: "7.4", r: "1" } circle { cx: "15", cy: "7.8", r: "1" } }
        }
        IconName::Search => rsx! { circle { cx: "11", cy: "11", r: "6.5" } path { d: "M16 16l4.5 4.5" } },
        IconName::Bell => rsx! { path { d: "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z" } path { d: "M10 20.5h4" } },
        IconName::Sort => rsx! { path { d: "M7 4v16M3.5 16.5 7 20l3.5-3.5M17 20V4M13.5 7.5 17 4l3.5 3.5" } },
        IconName::Collapse => rsx! { rect { x: "3.5", y: "4.5", width: "17", height: "15", rx: "2" } path { d: "M9.5 4.5v15" } },
        IconName::Cloud => rsx! { path { d: "M7 18.5h10.5a4 4 0 0 0 .5-7.97A6 6 0 0 0 6.3 9.6 4.5 4.5 0 0 0 7 18.5z" } },
        IconName::Close => rsx! { path { d: "M6 6l12 12M18 6 6 18" } },
        IconName::Back => rsx! { path { d: "M19 12H5M11 6l-6 6 6 6" } },
        IconName::Forward => rsx! { path { d: "M5 12h14M13 6l6 6-6 6" } },
        IconName::ChevronDown => rsx! { path { d: "M6 9.5l6 6 6-6" } },
        IconName::ChevronLeft => rsx! { path { d: "M14.5 6l-6 6 6 6" } },
        IconName::ChevronRight => rsx! { path { d: "M9.5 6l6 6-6 6" } },
        IconName::Check => rsx! { path { d: "M5 12.5l4.5 4.5L19 7.5" } },
        IconName::Star => rsx! { path { d: "M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.6L12 16.7l-5.1 2.7 1-5.6-4.1-4 5.7-.8z" } },
        IconName::StarFilled => {
            rsx! { path { d: "M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.6L12 16.7l-5.1 2.7 1-5.6-4.1-4 5.7-.8z", fill: "currentColor" } }
        }
        IconName::Plus => rsx! { path { d: "M12 5v14M5 12h14" } },
        IconName::Minus => rsx! { path { d: "M5 12h14" } },
        IconName::ArrowUp => rsx! { path { d: "M12 19V5M6 11l6-6 6 6" } },
        IconName::ArrowDown => rsx! { path { d: "M12 5v14M6 13l6 6 6-6" } },
        IconName::Filter => rsx! { path { d: "M4 6h16M7 12h10M10 18h4" } },
        IconName::Grid => {
            rsx! { rect { x: "4", y: "4", width: "6.5", height: "6.5", rx: "1.5" } rect { x: "13.5", y: "4", width: "6.5", height: "6.5", rx: "1.5" } rect { x: "4", y: "13.5", width: "6.5", height: "6.5", rx: "1.5" } rect { x: "13.5", y: "13.5", width: "6.5", height: "6.5", rx: "1.5" } }
        }
        IconName::List => rsx! { path { d: "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01" } },
        IconName::Grip => rsx! { path { d: "M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01", stroke_width: "3" } },
        IconName::Info => rsx! { circle { cx: "12", cy: "12", r: "8.5" } path { d: "M12 11v5.5M12 7.8h.01" } },
        IconName::Warning => rsx! { path { d: "M12 4 21 19.5H3z" } path { d: "M12 10v4.5M12 17h.01" } },
        IconName::Trash => rsx! { path { d: "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13" } },
        IconName::Edit => rsx! { path { d: "M4.5 19.5l1-4.5L15.5 5l3.5 3.5-10 10z" } path { d: "M13 7.5l3.5 3.5" } },
        IconName::ListAdd => rsx! { path { d: "M4 6h11M4 11h11M4 16h7M17 13v7M13.5 16.5h7" } },
        IconName::Sync => {
            rsx! { path { d: "M19.5 9A7.5 7.5 0 0 0 6 6.8L4.5 8.5M4.5 15A7.5 7.5 0 0 0 18 17.2l1.5-1.7" } path { d: "M4.5 4v4.5H9M19.5 20v-4.5H15" } }
        }
        IconName::Tv => rsx! { rect { x: "3", y: "6.5", width: "18", height: "12", rx: "2" } path { d: "M8.5 3l3.5 3.5L15.5 3" } },
        IconName::External => {
            rsx! { path { d: "M13.5 4.5h6v6M19.5 4.5 11 13" } path { d: "M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10" } }
        }
        IconName::ChevronsLeft => rsx! { path { d: "M12 6l-6 6 6 6M18 6l-6 6 6 6" } },
        IconName::ChevronsRight => rsx! { path { d: "M6 6l6 6-6 6M12 6l6 6-6 6" } },
        IconName::Columns => rsx! { rect { x: "3.5", y: "4.5", width: "17", height: "15", rx: "2" } path { d: "M9.5 4.5v15M14.5 4.5v15" } },
        IconName::User => rsx! { circle { cx: "12", cy: "8.5", r: "3.8" } path { d: "M4.5 20c1.2-3.6 4-5.5 7.5-5.5s6.3 1.9 7.5 5.5" } },
        IconName::Logout => {
            rsx! { path { d: "M14 4.5H6.5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2H14" } path { d: "M10 12h10M16.5 8.5 20 12l-3.5 3.5" } }
        }
        IconName::Eye => {
            rsx! { path { d: "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" } circle { cx: "12", cy: "12", r: "3" } }
        }
        IconName::Upload => {
            rsx! { path { d: "M12 15.5V4.5M7.5 9 12 4.5 16.5 9" } path { d: "M4.5 15v3a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3" } }
        }
        IconName::Image => {
            rsx! { rect { x: "3.5", y: "4.5", width: "17", height: "15", rx: "2" } circle { cx: "9", cy: "10", r: "1.6" } path { d: "M4 17.5l5-4.5 3.5 3 3-2.5 4.5 4" } }
        }
        IconName::Calendar => {
            rsx! { rect { x: "3.5", y: "5", width: "17", height: "15", rx: "2" } path { d: "M3.5 10h17M8 3v4M16 3v4" } }
        }
        IconName::Hourglass => {
            rsx! { path { d: "M6.5 3.5h11M6.5 20.5h11M7.5 3.5c0 5 9 5 9 8.5s-9 3.5-9 8.5M16.5 3.5c0 5-9 5-9 8.5s9 3.5 9 8.5" } }
        }
        IconName::DoneAll => rsx! { path { d: "M2.5 12.5l4.5 4.5L16.5 7.5M12 16.5l.5.5L22 7.5" } },
        IconName::PlayCircle => rsx! { path { d: "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM10 8.5v7l5.5-3.5z" } },
        IconName::CheckCircle => rsx! { path { d: "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM8 12.5l2.7 2.7L16 9.5" } },
        IconName::Heart => {
            rsx! { path { d: "M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z", fill: "currentColor" } }
        }
        IconName::BookmarkFilled => rsx! { path { d: "M6 3.5h12v17l-6-4-6 4z", fill: "currentColor" } },
        IconName::Trophy => {
            rsx! { path { d: "M8 4h8v5a4 4 0 0 1-8 0z" } path { d: "M8 6H5v1.5A3 3 0 0 0 8 10.5M16 6h3v1.5a3 3 0 0 1-3 3" } path { d: "M12 13v4M8.5 20.5h7M9.5 20.5l.5-3.5h4l.5 3.5" } }
        }
        IconName::Sparkle => {
            rsx! { path { d: "M10 3.5l1.6 4.4L16 9.5l-4.4 1.6L10 15.5l-1.6-4.4L4 9.5l4.4-1.6z" } path { d: "M17.5 14l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z" } }
        }
        IconName::Dice => {
            rsx! { rect { x: "4", y: "4", width: "16", height: "16", rx: "3.5" } circle { cx: "8.5", cy: "8.5", r: "1.1", fill: "currentColor" } circle { cx: "15.5", cy: "15.5", r: "1.1", fill: "currentColor" } circle { cx: "12", cy: "12", r: "1.1", fill: "currentColor" } circle { cx: "15.5", cy: "8.5", r: "1.1", fill: "currentColor" } circle { cx: "8.5", cy: "15.5", r: "1.1", fill: "currentColor" } }
        }
        IconName::Key => rsx! { circle { cx: "8", cy: "14", r: "4" } path { d: "M11 11l8.5-8.5M16 6l2.5 2.5M14 8l2 2" } },
        IconName::Copy => {
            rsx! { rect { x: "8.5", y: "8.5", width: "11", height: "11", rx: "2" } path { d: "M15.5 8.5V6a1.5 1.5 0 0 0-1.5-1.5H6A1.5 1.5 0 0 0 4.5 6v8A1.5 1.5 0 0 0 6 15.5h2.5" } }
        }
        IconName::Moon => rsx! { path { d: "M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z" } },
        IconName::Sun => {
            rsx! { circle { cx: "12", cy: "12", r: "4" } path { d: "M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" } }
        }
        IconName::Shuffle => {
            rsx! { path { d: "M3.5 7h3.5c4 0 6 10 10 10h3.5M3.5 17h3.5c1.6 0 2.8-1.6 3.8-3.6M13.2 9.6C14.2 8.2 15.3 7 17 7h3.5M18 4.5L20.5 7 18 9.5M18 14.5l2.5 2.5-2.5 2.5" } }
        }
        IconName::Camera => {
            rsx! { path { d: "M4 8.5A1.5 1.5 0 0 1 5.5 7h2.5l1.5-2h5l1.5 2h2.5A1.5 1.5 0 0 1 20 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5z" } circle { cx: "12", cy: "13", r: "3.5" } }
        }
        IconName::Play => rsx! { path { d: "M8 5.5v13l10.5-6.5z", fill: "currentColor" } },
        IconName::Pause => rsx! { path { d: "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z", fill: "currentColor" } },
        IconName::SkipPrev => rsx! { path { d: "M6.5 6v12" } path { d: "M18 6v12l-9-6z", fill: "currentColor" } },
        IconName::SkipNext => rsx! { path { d: "M17.5 6v12" } path { d: "M6 6v12l9-6z", fill: "currentColor" } },
        IconName::VolumeHigh => {
            rsx! { path { d: "M4 9.5h3.5L12 5.5v13l-4.5-4H4z" } path { d: "M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11" } }
        }
        IconName::VolumeLow => rsx! { path { d: "M4 9.5h3.5L12 5.5v13l-4.5-4H4z" } path { d: "M15.5 9a4 4 0 0 1 0 6" } },
        IconName::VolumeMute => rsx! { path { d: "M4 9.5h3.5L12 5.5v13l-4.5-4H4z" } path { d: "M15.5 9.5l5 5M20.5 9.5l-5 5" } },
        IconName::Captions => {
            rsx! { rect { x: "3", y: "5.5", width: "18", height: "13", rx: "2.5" } path { d: "M10.5 10.2a2.2 2.2 0 1 0 0 3.6M17 10.2a2.2 2.2 0 1 0 0 3.6" } }
        }
        IconName::MiniPlayer => {
            rsx! { rect { x: "3", y: "5", width: "18", height: "14", rx: "2" } rect { x: "12", y: "11.5", width: "6.5", height: "5", rx: "1" } }
        }
        IconName::Theater => rsx! { rect { x: "3", y: "6.5", width: "18", height: "11", rx: "2" } },
        IconName::TheaterExit => rsx! { rect { x: "5", y: "7.5", width: "14", height: "9", rx: "1.5" } },
        IconName::Fullscreen => rsx! { path { d: "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" } },
        IconName::FullscreenExit => rsx! { path { d: "M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5" } },
        IconName::BookmarkAdd => rsx! { path { d: "M6 3.5h7M6 3.5v17l6-4 6 4v-8M18 2.5v6M15 5.5h6" } },
        IconName::EyeOff => {
            rsx! { path { d: "M4 4l16 16M10.6 6A9.6 9.6 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-2.9 3.7M6.6 7.5A16.6 16.6 0 0 0 2.5 12S6 18.5 12 18.5c1.6 0 3-.4 4.2-1" } path { d: "M9.9 9.9a3 3 0 0 0 4.2 4.2" } }
        }
        IconName::Folder => rsx! { path { d: "M3.5 6.5a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2v8.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" } },
    };
    rsx! {
        svg {
            class: "{class}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.75",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            {body}
        }
    }
}
