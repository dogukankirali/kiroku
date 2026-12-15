//! Prototipin yeniden kullanılabilir bileşenleri.
//!
//! Faz 2'de bu dosya `components/` altında bileşen başına bir modüle bölünecek. Faz 1'in amacı
//! her bileşen türünün (kabuk, gezinme, arama, açılır menü, kart, modal, sağ tık menüsü)
//! Blitz'te çizilip etkileşime girebildiğini göstermek.

use dioxus::prelude::*;

use crate::models::MediaItem;

// ------------------------------ İkonlar ------------------------------

/// Satır içi SVG ikonlar (24×24, 1.75 çizgi). Blitz `svg` özelliğiyle usvg üzerinden çizer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    Home,
    Anime,
    Watchlist,
    Waitlist,
    Series,
    Movie,
    Book,
    Salon,
    Stats,
    Settings,
    Search,
    Bell,
    Sort,
    Collapse,
    Cloud,
    Close,
}

#[component]
pub fn Icon(name: IconName, #[props(default = "icon".to_string())] class: String) -> Element {
    let body = match name {
        IconName::Home => rsx! { path { d: "M3 11.5 12 4l9 7.5" } path { d: "M5.5 10v9.5h13V10" } },
        IconName::Anime => rsx! { rect { x: "3", y: "5", width: "18", height: "13", rx: "2.5" } path { d: "M10 9.2v4.6l4-2.3z" } path { d: "M8 21h8" } },
        IconName::Watchlist => rsx! { path { d: "M6 3.5h12v17l-6-4-6 4z" } },
        IconName::Waitlist => rsx! { circle { cx: "12", cy: "12", r: "8.5" } path { d: "M12 7.5V12l3 2" } },
        IconName::Series => rsx! { rect { x: "3", y: "6", width: "18", height: "12", rx: "2" } path { d: "M8 3l4 3 4-3" } },
        IconName::Movie => rsx! { rect { x: "3.5", y: "4", width: "17", height: "16", rx: "2" } path { d: "M3.5 9h17M8 4v5M13 4v5M3.5 15h17" } },
        IconName::Book => rsx! { path { d: "M4 5.5c3-1.5 5.5-1.5 8 0v14c-2.5-1.5-5-1.5-8 0z" } path { d: "M12 5.5c2.5-1.5 5-1.5 8 0v14c-3-1.5-5.5-1.5-8 0" } },
        IconName::Salon => rsx! { circle { cx: "12", cy: "12", r: "8.5" } path { d: "M10.2 8.8v6.4l5-3.2z" } },
        IconName::Stats => rsx! { path { d: "M4 20V10M10 20V4M16 20v-7M21 20H3" } },
        IconName::Settings => rsx! { circle { cx: "12", cy: "12", r: "3" } path { d: "M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8" } },
        IconName::Search => rsx! { circle { cx: "11", cy: "11", r: "6.5" } path { d: "M16 16l4.5 4.5" } },
        IconName::Bell => rsx! { path { d: "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z" } path { d: "M10 20.5h4" } },
        IconName::Sort => rsx! { path { d: "M7 4v16M3.5 16.5 7 20l3.5-3.5M17 20V4M13.5 7.5 17 4l3.5 3.5" } },
        IconName::Collapse => rsx! { rect { x: "3.5", y: "4.5", width: "17", height: "15", rx: "2" } path { d: "M9.5 4.5v15" } },
        IconName::Cloud => rsx! { path { d: "M7 18.5h10.5a4 4 0 0 0 .5-7.97A6 6 0 0 0 6.3 9.6 4.5 4.5 0 0 0 7 18.5z" } },
        IconName::Close => rsx! { path { d: "M6 6l12 12M18 6 6 18" } },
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

// ------------------------------ Kenar çubuğu ------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Anime,
    Watchlist,
    Waitlist,
    Series,
    Movies,
    Books,
    Salon,
    Stats,
    Settings,
}

impl Page {
    pub const NAV: [(&'static str, &'static [Page]); 3] = [
        ("KÜTÜPHANE", &[Page::Home, Page::Anime, Page::Series, Page::Movies, Page::Books]),
        ("TAKİP", &[Page::Watchlist, Page::Waitlist, Page::Salon]),
        ("SEN", &[Page::Stats, Page::Settings]),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Ana Sayfa",
            Page::Anime => "Anime",
            Page::Watchlist => "Watchlist",
            Page::Waitlist => "Waitlist",
            Page::Series => "Diziler",
            Page::Movies => "Filmler",
            Page::Books => "Kitaplar",
            Page::Salon => "Salon",
            Page::Stats => "İstatistikler",
            Page::Settings => "Ayarlar",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Home => IconName::Home,
            Page::Anime => IconName::Anime,
            Page::Watchlist => IconName::Watchlist,
            Page::Waitlist => IconName::Waitlist,
            Page::Series => IconName::Series,
            Page::Movies => IconName::Movie,
            Page::Books => IconName::Book,
            Page::Salon => IconName::Salon,
            Page::Stats => IconName::Stats,
            Page::Settings => IconName::Settings,
        }
    }
}

#[component]
pub fn Sidebar(collapsed: bool, active: Page, on_navigate: EventHandler<Page>) -> Element {
    rsx! {
        nav { class: if collapsed { "sidebar collapsed" } else { "sidebar" }, id: "sidebar",
            div { class: "brand",
                div { class: "brand-mark", "記" }
                if !collapsed {
                    div {
                        div { class: "brand-name", "Kiroku" }
                        div { class: "brand-sub", "記録 · ARŞİV" }
                    }
                }
            }
            for (section, pages) in Page::NAV {
                if !collapsed {
                    div { class: "nav-section", "{section}" }
                }
                for page in pages.iter().copied() {
                    div {
                        key: "{page:?}",
                        id: "nav-{page:?}",
                        class: if page == active { "nav-item active" } else { "nav-item" },
                        onclick: move |_| on_navigate.call(page),
                        Icon { name: page.icon(), class: "nav-icon".to_string() }
                        if !collapsed {
                            span { class: "nav-label", "{page.label()}" }
                        }
                    }
                }
            }
            div { class: "sidebar-spacer" }
            div { class: "profile-chip",
                div { class: "avatar", "D" }
                if !collapsed {
                    div {
                        div { class: "profile-name", "Prototip kullanıcısı" }
                        div { class: "profile-meta", "Giriş Faz 3'te" }
                    }
                }
            }
        }
    }
}

// ------------------------------ Açılır menü ------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Title,
    Score,
    Year,
    Progress,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [SortKey::Title, SortKey::Score, SortKey::Year, SortKey::Progress];
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Title => "Ada göre (A-Z)",
            SortKey::Score => "Puana göre",
            SortKey::Year => "Yıla göre (yeni)",
            SortKey::Progress => "İlerlemeye göre",
        }
    }
}

/// Özel açılır menü: yerel `<select>` yerine kendi çizimimiz (tasarım kontrolü ve klavye için).
#[component]
pub fn SortDropdown(value: SortKey, open: bool, on_toggle: EventHandler<()>, on_select: EventHandler<SortKey>) -> Element {
    rsx! {
        div { class: "dropdown",
            div {
                id: "sort-trigger",
                class: if open { "dropdown-trigger open" } else { "dropdown-trigger" },
                onclick: move |_| on_toggle.call(()),
                Icon { name: IconName::Sort, class: "icon".to_string() }
                span { "{value.label()}" }
            }
            if open {
                div { class: "dropdown-menu", id: "sort-menu",
                    for key in SortKey::ALL {
                        div {
                            key: "{key:?}",
                            id: "sort-{key:?}",
                            class: if key == value { "menu-item selected" } else { "menu-item" },
                            onclick: move |_| on_select.call(key),
                            "{key.label()}"
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------ Kart ------------------------------

#[component]
pub fn MediaCard(
    item: MediaItem,
    selected: bool,
    on_open: EventHandler<i64>,
    on_select: EventHandler<i64>,
    on_context: EventHandler<(i64, f64, f64)>,
) -> Element {
    let id = item.id;
    let progress = if item.episodes > 0 { (item.watched as f64 / item.episodes as f64 * 100.0).min(100.0) } else { 0.0 };
    let meta = [item.year.as_str(), item.format.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
    rsx! {
        div {
            id: "card-{id}",
            class: if selected { "card selected" } else { "card" },
            onclick: move |_| on_select.call(id),
            ondoubleclick: move |_| on_open.call(id),
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                let p = e.client_coordinates();
                on_context.call((id, p.x, p.y));
            },
            div { class: "poster",
                if !item.poster.is_empty() {
                    img { src: "{item.poster}", alt: "{item.title}" }
                }
                div { class: "poster-badge {item.status.class()}", "{item.status.label()}" }
                if item.score > 0.0 {
                    div { class: "poster-score", "{item.score:.1}" }
                }
                if progress > 0.0 {
                    div { class: "progress", div { class: "progress-fill", width: "{progress}%" } }
                }
            }
            div { class: "card-title", "{item.title}" }
            div { class: "card-meta", "{meta} · {item.watched}/{item.episodes} bölüm" }
        }
    }
}

// ------------------------------ Modal ------------------------------

#[component]
pub fn DetailModal(item: MediaItem, on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "overlay", id: "modal-overlay", onclick: move |_| on_close.call(()),
            div {
                class: "modal",
                id: "detail-modal",
                // Modalın içine tıklamak arka plana ulaşıp onu kapatmasın
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "modal-poster",
                    if !item.poster.is_empty() {
                        img { src: "{item.poster}" }
                    }
                }
                div { class: "modal-body",
                    div { class: "page-kicker", "{item.format} · {item.year}" }
                    div { class: "modal-title", "{item.title}" }
                    if !item.subtitle.is_empty() {
                        div { class: "modal-sub", "{item.subtitle}" }
                    }
                    div { class: "meta-row",
                        div { div { class: "meta-label", "DURUM" } div { class: "meta-value {item.status.class()}", "{item.status.label()}" } }
                        div { div { class: "meta-label", "İLERLEME" } div { class: "meta-value", "{item.watched} / {item.episodes}" } }
                        div { div { class: "meta-label", "PUAN" } div { class: "meta-value", if item.score > 0.0 { "{item.score:.1}" } else { "—" } } }
                    }
                    div { class: "genres",
                        for g in item.genres.iter() {
                            span { key: "{g}", class: "genre", "{g}" }
                        }
                    }
                    div { class: "modal-actions",
                        div { class: "button", id: "modal-close", onclick: move |_| on_close.call(()), "Kapat" }
                        div { class: "button primary", onclick: move |_| on_close.call(()), "Düzenle (Faz 4)" }
                    }
                }
            }
        }
    }
}

// ------------------------------ Sağ tık menüsü ------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContextAction {
    Open,
    MarkWatching,
    MarkCompleted,
    Remove,
}

#[component]
pub fn ContextMenu(x: f64, y: f64, on_action: EventHandler<ContextAction>, on_dismiss: EventHandler<()>) -> Element {
    rsx! {
        div { class: "click-catcher", id: "context-catcher", onclick: move |_| on_dismiss.call(()),
            oncontextmenu: move |e: MouseEvent| { e.prevent_default(); on_dismiss.call(()) },
        }
        div { class: "context-menu", id: "context-menu", left: "{x}px", top: "{y}px",
            div { class: "menu-item", id: "ctx-open", onclick: move |_| on_action.call(ContextAction::Open), "Ayrıntıları aç" }
            div { class: "menu-item", onclick: move |_| on_action.call(ContextAction::MarkWatching), "İzleniyor olarak işaretle" }
            div { class: "menu-item", onclick: move |_| on_action.call(ContextAction::MarkCompleted), "Tamamlandı olarak işaretle" }
            div { class: "menu-sep" }
            div { class: "menu-item danger", onclick: move |_| on_action.call(ContextAction::Remove), "Listeden çıkar" }
        }
    }
}
