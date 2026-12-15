//! Anime tablosu: web'deki `/anime` tablo görünümünün (CollapsibleTableV2) masaüstü karşılığı.
//!
//! Davranış web ile birebir (bkz. docs/desktop/FEATURE_PARITY.md):
//! - Sütunlar ve sırası: Kapak, İsim, Durum, İlerleme, Bölüm, Puan, Format, Türler, İşlemler
//!   (`frontend/src/constants/Constants.tsx` → `outerColumns`).
//! - Hücreler `CustomTableRowV2.tsx` ile aynı kurallarla çizilir (`utils::anime`).
//! - Başlığa tıklamak sıralar: aynı sütun yönü çevirir, yeni sütun artan başlar.
//! - Başlıklar sürüklenerek yeniden sıralanır (10 px eşik), aradaki tutamaçla genişlik ayarlanır.
//! - Satırın solundaki ok satırı açar; açılan panelde özet bilgiler (`AnimeDetailPanel`).
//! - Sayfalama alttadır: "1–10 / 311 anime", ilk/son sayfa düğmeleri, sayfa başına 10/20/50/100.
//! - Görünen sütunlar ve sayfa başına satır `TableViewSettings` ile seçilir ve yerelde saklanır.
//!
//! Masaüstüne özgü ek: gövdeye odaklanınca ↑/↓ satır seçer, Enter/Boşluk ya da →/← satırı açar/kapatır.

use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;

use super::anime_panel::AnimeDetailPanel;
use super::icon::{Icon, IconName};
use super::pagination::Pagination;
use super::tooltip::{Tooltip, TooltipPlacement};
use crate::models::Anime;
use crate::state::prefs::LocalPrefs;
use crate::state::ui::use_ui;
use crate::utils::anime::{EpisodeCell, alpha, episode_cell, genre_hue, genre_list, score_color};
use crate::utils::text::tr_upper;

/// Web'deki `ROWS_PER_PAGE_OPTIONS`
pub const ROWS_PER_PAGE_OPTIONS: [usize; 4] = [10, 20, 50, 100];
pub use crate::theme::tokens::layout::TABLE_ROW_HEIGHT;
const EXPAND_WIDTH: f64 = 48.0;
const DRAG_THRESHOLD: f64 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum AnimeColumn {
    Cover,
    Name,
    AnimeStatus,
    WatchStatus,
    TotalEpisodes,
    Score,
    IsMovie,
    Genre,
    Actions,
}

impl AnimeColumn {
    /// Web'deki varsayılan sıra
    pub const ALL: [AnimeColumn; 9] = [
        Self::Cover,
        Self::Name,
        Self::AnimeStatus,
        Self::WatchStatus,
        Self::TotalEpisodes,
        Self::Score,
        Self::IsMovie,
        Self::Genre,
        Self::Actions,
    ];

    /// Web'deki `columnId`: alan adı; işlemler sütunu için `__button`. Gizli sütun tercihinde saklanır.
    pub fn id(self) -> &'static str {
        match self {
            Self::Cover => "Cover",
            Self::Name => "Name",
            Self::AnimeStatus => "AnimeStatus",
            Self::WatchStatus => "WatchStatus",
            Self::TotalEpisodes => "TotalNumberOfEpisodes",
            Self::Score => "Score",
            Self::IsMovie => "IsMovie",
            Self::Genre => "Genre",
            Self::Actions => "__button",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cover => "Kapak",
            Self::Name => "İsim",
            Self::AnimeStatus => "Durum",
            Self::WatchStatus => "İlerleme",
            Self::TotalEpisodes => "Bölüm",
            Self::Score => "Puan",
            Self::IsMovie => "Format",
            Self::Genre => "Türler",
            Self::Actions => "İşlemler",
        }
    }

    /// Sunucuya giden `orderBy` (worker `ORDER_COLUMNS`). İşlemler sütunu sıralanmaz.
    pub fn order_key(self) -> Option<&'static str> {
        match self {
            Self::Actions => None,
            other => Some(other.id()),
        }
    }

    /// Web'deki yüzde genişlikler esneme oranı olarak kullanılır
    fn grow(self) -> f64 {
        match self {
            Self::Cover => 0.0,
            Self::Name => 28.0,
            Self::AnimeStatus | Self::WatchStatus | Self::TotalEpisodes | Self::Actions => 10.0,
            Self::Score | Self::IsMovie => 5.0,
            Self::Genre => 24.0,
        }
    }

    pub fn min_width(self) -> f64 {
        match self {
            Self::Cover => 64.0,
            Self::Name => 140.0,
            Self::AnimeStatus => 100.0,
            Self::WatchStatus => 90.0,
            Self::TotalEpisodes => 60.0,
            Self::Score => 56.0,
            Self::IsMovie => 70.0,
            Self::Genre => 150.0,
            Self::Actions => 136.0,
        }
    }
}

/// Görünen sütunlar: tam sıradan gizlenenler çıkarılır
pub fn visible_columns(order: &[AnimeColumn], hidden: &[String]) -> Vec<AnimeColumn> {
    order.iter().copied().filter(|c| !hidden.iter().any(|h| h == c.id())).collect()
}

/// Görünen sütunlar yeniden sıralanınca gizliler kaybolmasın: yeni sıra + gizliler (web `sortVisibleColumns`)
pub fn merge_order(visible_next: &[AnimeColumn], previous: &[AnimeColumn], hidden: &[String]) -> Vec<AnimeColumn> {
    let mut out = visible_next.to_vec();
    out.extend(previous.iter().copied().filter(|c| hidden.iter().any(|h| h == c.id())));
    out
}

/// Sütun gizle/göster; en az iki sütun görünür kalır (web `TableViewSettings.toggle`)
pub fn toggle_hidden(hidden: &[String], id: &str, total: usize) -> Option<Vec<String>> {
    let mut next: Vec<String> = hidden.to_vec();
    if let Some(p) = next.iter().position(|h| h == id) {
        next.remove(p);
    } else {
        next.push(id.to_string());
    }
    if total.saturating_sub(next.len()) < 2 { None } else { Some(next) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnimeSort {
    pub column: AnimeColumn,
    pub descending: bool,
}

impl Default for AnimeSort {
    /// Web'deki ilk istek: `orderBy: "Name", order: "asc"`
    fn default() -> Self {
        Self { column: AnimeColumn::Name, descending: false }
    }
}

impl AnimeSort {
    /// Aynı sütun yönü çevirir, yeni sütun artan başlar (web `TableHeader` onClick)
    pub fn toggled(self, column: AnimeColumn) -> Self {
        if self.column == column { Self { column, descending: !self.descending } } else { Self { column, descending: false } }
    }
}

/// Sunucunun sıralamasının istemci tarafı karşılığı (örnek veri ve testler için). Worker'daki
/// gibi eşitlikte kimliğe göre artan; tanımsız sütunlar (Kapak) isme göre sıralanır.
pub fn sort_anime(rows: &mut [Anime], sort: AnimeSort) {
    use std::cmp::Ordering;
    let key = |a: &Anime, b: &Anime| -> Ordering {
        match sort.column {
            AnimeColumn::AnimeStatus => a.anime_status.cmp(&b.anime_status),
            AnimeColumn::WatchStatus => a.watch_status.cmp(&b.watch_status),
            AnimeColumn::TotalEpisodes => a.total_episodes.cmp(&b.total_episodes),
            AnimeColumn::Score => a.score.total_cmp(&b.score),
            AnimeColumn::IsMovie => a.is_movie.cmp(&b.is_movie),
            AnimeColumn::Genre => a.genre.cmp(&b.genre),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    };
    rows.sort_by(|a, b| {
        let o = key(a, b);
        let o = if sort.descending { o.reverse() } else { o };
        o.then(a.id.cmp(&b.id))
    });
}

/// "1–10 / 311 anime" (web sayfalama satırı)
pub fn range_label(page: usize, per_page: usize, total: usize) -> String {
    if total == 0 {
        return "Kayıt yok".into();
    }
    let from = (page.max(1) - 1) * per_page + 1;
    let to = (page.max(1) * per_page).min(total);
    format!("{from}–{to} / {total} anime")
}

pub fn page_count(total: usize, per_page: usize) -> usize {
    total.div_ceil(per_page.max(1))
}

/// Sürüklenen başlığın bırakılacağı sıra: imlecin altındaki sütun
pub fn header_drop_index(local_x: f64, widths: &[f64]) -> usize {
    let mut edge = 0.0;
    for (i, w) in widths.iter().enumerate() {
        edge += w;
        if local_x < edge {
            return i;
        }
    }
    widths.len().saturating_sub(1)
}

/// Genişlik tutamacı sürüklenince hangi sütun büyür, hangisi küçülür (web `TableHeader.mouseMove`):
/// sağa çekince tutamacın solundaki sütun büyür ve sağda payı olan ilk sütun küçülür; sola çekince
/// sağdaki sütun büyür ve solda payı olan ilk sütun küçülür. Pay yoksa `None`.
pub fn resize_pair(index: usize, dx: f64, widths: &[f64], cols: &[AnimeColumn]) -> Option<(usize, usize)> {
    if dx == 0.0 || index + 1 >= widths.len() {
        return None;
    }
    let has_room = |j: usize| widths[j] - dx.abs() >= cols[j].min_width();
    if dx > 0.0 {
        ((index + 1)..widths.len()).find(|&j| has_room(j)).map(|j| (index, j))
    } else {
        (0..=index).rev().find(|&j| has_room(j)).map(|j| (index + 1, j))
    }
}

/// Satır işlemleri (web `SettingsButtons`)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimeAction {
    AddToWatchlist,
    Edit,
    Sync,
    Delete,
}

/// İşlem düğmelerinin hangi kullanıcıya açık olduğu (web: giriş yapan izleme listesine ekler ve
/// düzenler; senkron yalnızca yöneticiye görünür; silme yöneticiye açıktır)
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ActionAccess {
    pub logged_in: bool,
    pub admin: bool,
    /// Senkronize edilmekte olan kaydın kimliği (düğmede dönen simge)
    pub syncing: Option<i64>,
    /// Senkron düğmesi gösterilsin mi (yönetici + özellik hazır)
    pub sync: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum HeadDrag {
    Move { from: usize, start_x: f64, x: f64, origin: f64 },
    Resize { index: usize, last_x: f64 },
}

fn col_style(col: AnimeColumn, fixed: &HashMap<AnimeColumn, f64>) -> String {
    match fixed.get(&col) {
        Some(w) => format!("flex: 0 0 {w}px; width: {w}px; min-width: {}px;", col.min_width().min(*w)),
        None if col.grow() == 0.0 => format!("flex: 0 0 {w}px; width: {w}px;", w = col.min_width()),
        None => format!("flex: {} 1 0px; min-width: {}px;", col.grow(), col.min_width()),
    }
}

#[component]
pub fn AnimeTable(
    /// Geçerli sayfanın kayıtları (sunucu sayfalar)
    rows: Vec<Anime>,
    total: usize,
    page: usize,
    rows_per_page: usize,
    on_page: EventHandler<usize>,
    #[props(default)] loading: bool,
    columns: Vec<AnimeColumn>,
    on_columns: EventHandler<Vec<AnimeColumn>>,
    sort: AnimeSort,
    on_sort: EventHandler<AnimeSort>,
    #[props(default)] access: ActionAccess,
    on_action: EventHandler<(AnimeAction, i64)>,
    /// Türe tıklamak tür filtresine ekler/çıkarır
    on_genre: EventHandler<String>,
    /// Açılan paneldeki "Detay sayfası"
    on_open: EventHandler<i64>,
    /// Göreli kapak adreslerinin (`/api/anime-cover?id=…`) çözüleceği sunucu
    #[props(default, into)]
    cover_origin: String,
) -> Element {
    let mut ui = use_ui();
    let mut expanded = use_signal(Vec::<i64>::new);
    let mut selected = use_signal(|| None::<i64>);
    let mut widths = use_signal(HashMap::<AnimeColumn, f64>::new);
    let mut fixed = use_signal(HashMap::<AnimeColumn, f64>::new);
    let mut drag = use_signal(|| None::<HeadDrag>);
    let mut cover_pop = use_signal(|| None::<(String, f64, f64)>);
    let mut body = use_signal(|| None::<Rc<MountedData>>);
    // Satıra tıklayınca klavye gövdeye geçsin (Blitz tıklanan odaklanamaz öğenin atasını odaklamıyor)
    let focus_body = move || {
        if let Some(el) = body() {
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    };
    let prefs = try_use_context::<Signal<LocalPrefs>>();
    let viewport_h = prefs.map(|p| p.read().window_height).unwrap_or(860.0);

    use_drop(move || {
        ui.register_content(None);
        ui.focus_shell();
    });
    // Sayfa değişince açık satırlar kapanır (web'de satırlar yeniden oluşturulur)
    let first_id = rows.first().map(|a| a.id);
    use_effect(use_reactive!(|first_id, page| {
        let _ = (first_id, page);
        expanded.write().clear();
    }));

    let fixed_now = fixed.read().clone();
    let styles: Vec<(AnimeColumn, String)> = columns.iter().map(|&c| (c, col_style(c, &fixed_now))).collect();
    let cols_for_drag = columns.clone();
    let measured = move |cols: &[AnimeColumn]| -> Vec<f64> {
        let w = widths.read();
        cols.iter().map(|c| w.get(c).copied().unwrap_or(c.min_width())).collect()
    };

    let current = drag();
    let (drag_from, drag_dx, drop_at) = match current {
        Some(HeadDrag::Move { from, start_x, x, origin }) if (x - start_x).abs() >= DRAG_THRESHOLD => {
            (Some(from), x - start_x, Some(header_drop_index(x - origin, &measured(&cols_for_drag))))
        }
        _ => (None, 0.0, None),
    };

    let ids: Vec<i64> = rows.iter().map(|a| a.id).collect();
    let pages = page_count(total, rows_per_page);
    let finish_cols = columns.clone();

    let cols_for_move = columns.clone();
    let finish = use_callback(move |commit: bool| {
        let Some(d) = drag() else { return };
        drag.set(None);
        if let HeadDrag::Move { from, start_x, x, origin } = d {
            if (x - start_x).abs() < DRAG_THRESHOLD {
                if commit && let Some(col) = finish_cols.get(from).copied().filter(|c| c.order_key().is_some()) {
                    on_sort.call(sort.toggled(col));
                }
            } else if commit {
                let to = header_drop_index(x - origin, &measured(&finish_cols));
                if to != from {
                    let mut next = finish_cols.clone();
                    let c = next.remove(from);
                    next.insert(to, c);
                    on_columns.call(next);
                }
            }
        }
    });

    rsx! {
        div {
            class: if current.is_some() { "atable dragging" } else { "atable" },
            onmousemove: move |e: MouseEvent| {
                let x = e.client_coordinates().x;
                match drag() {
                    Some(HeadDrag::Move { from, start_x, origin, .. }) => drag.set(Some(HeadDrag::Move { from, start_x, x, origin })),
                    Some(HeadDrag::Resize { index, last_x }) => {
                        let current: Vec<f64> = {
                            let f = fixed.read();
                            let m = measured(&cols_for_move);
                            cols_for_move.iter().zip(m).map(|(c, w)| f.get(c).copied().unwrap_or(w)).collect()
                        };
                        if let Some((grow, shrink)) = resize_pair(index, x - last_x, &current, &cols_for_move) {
                            let dx = (x - last_x).abs();
                            let mut f = fixed.write();
                            f.insert(cols_for_move[grow], current[grow] + dx);
                            f.insert(cols_for_move[shrink], current[shrink] - dx);
                            drop(f);
                            drag.set(Some(HeadDrag::Resize { index, last_x: x }));
                        }
                    }
                    None => {}
                }
            },
            onmouseup: move |_| finish(true),
            onmouseleave: move |_| finish(false),
            div { class: "atable-scroll", id: "atable-scroll",
                div { class: "atable-head", role: "row",
                    div { class: "ath ath-expand", style: "flex: 0 0 {EXPAND_WIDTH}px;" }
                    for (i, (col, style)) in styles.iter().cloned().enumerate() {
                        {
                            let sortable = col.order_key().is_some();
                            let sorted = sort.column == col && sortable;
                            let last = i + 1 == styles.len();
                            let lift = if drag_from == Some(i) { format!(" transform: translateX({drag_dx}px);") } else { String::new() };
                            let class = format!(
                                "ath{}{}{}",
                                if sorted { " sorted" } else { "" },
                                if drag_from == Some(i) { " lifted" } else { "" },
                                if drop_at == Some(i) && drag_from != Some(i) { " drop-target" } else { "" },
                            );
                            let cols_down = columns.clone();
                            rsx! {
                                div {
                                    key: "{col:?}",
                                    id: "th-{col.id()}",
                                    role: "columnheader",
                                    tabindex: if sortable { "0" } else { "-1" },
                                    aria_sort: if sorted { if sort.descending { "descending" } else { "ascending" } } else { "none" },
                                    class: "{class}",
                                    style: "{style}{lift}",
                                    onresize: move |e: ResizeEvent| if let Ok(s) = e.get_border_box_size() { widths.write().insert(col, s.width); },
                                    onmousedown: move |e: MouseEvent| {
                                        e.prevent_default();
                                        let x = e.client_coordinates().x;
                                        let before: f64 = measured(&cols_down[..i]).iter().sum();
                                        let origin = x - e.element_coordinates().x - before;
                                        drag.set(Some(HeadDrag::Move { from: i, start_x: x, x, origin }));
                                    },
                                    onkeydown: move |e: KeyboardEvent| {
                                        if sortable && matches!(e.key(), Key::Named(NamedKey::Enter)) || sortable && e.key() == Key::Character(" ".into()) {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            on_sort.call(sort.toggled(col));
                                        }
                                    },
                                    span { class: "ath-label", "{tr_upper(col.label())}" }
                                    if sorted {
                                        Icon { name: IconName::ChevronDown, class: if sort.descending { "icon-s ath-arrow".to_string() } else { "icon-s ath-arrow flip".to_string() } }
                                    }
                                    if !last {
                                        div {
                                            class: "col-resize",
                                            id: "resize-{col.id()}",
                                            onmousedown: move |e: MouseEvent| {
                                                e.prevent_default();
                                                e.stop_propagation();
                                                drag.set(Some(HeadDrag::Resize { index: i, last_x: e.client_coordinates().x }));
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div {
                    class: "atable-body",
                    id: "atable-body",
                    role: "rowgroup",
                    tabindex: "0",
                    aria_busy: if loading { "true" } else { "false" },
                    onmounted: move |e: MountedEvent| {
                        let el: Rc<MountedData> = e.data();
                        body.set(Some(el.clone()));
                        ui.register_content(Some(el));
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        if ids.is_empty() { return; }
                        let pos = selected().and_then(|id| ids.iter().position(|&x| x == id));
                        let mut toggle = |open: Option<bool>| {
                            if let Some(id) = selected() {
                                let mut ex = expanded.write();
                                let is_open = ex.contains(&id);
                                match open {
                                    Some(true) if !is_open => ex.push(id),
                                    Some(false) if is_open => ex.retain(|x| *x != id),
                                    None if is_open => ex.retain(|x| *x != id),
                                    None => ex.push(id),
                                    _ => {}
                                }
                            }
                        };
                        match e.key() {
                            Key::Named(NamedKey::ArrowDown) => selected.set(Some(ids[pos.map(|p| (p + 1).min(ids.len() - 1)).unwrap_or(0)])),
                            Key::Named(NamedKey::ArrowUp) => selected.set(Some(ids[pos.map(|p| p.saturating_sub(1)).unwrap_or(0)])),
                            Key::Named(NamedKey::Enter) => toggle(None),
                            Key::Character(c) if c == " " => toggle(None),
                            Key::Named(NamedKey::ArrowRight) => toggle(Some(true)),
                            Key::Named(NamedKey::ArrowLeft) => toggle(Some(false)),
                            _ => return,
                        }
                        e.prevent_default();
                        e.stop_propagation();
                    },
                    if loading {
                        for i in 0..rows_per_page {
                            div { key: "sk{i}", class: "atr", role: "row",
                                div { class: "atd", style: "flex: 0 0 {EXPAND_WIDTH}px;", div { class: "skeleton sk-chevron" } }
                                for (col, style) in styles.iter().cloned() {
                                    div { key: "{col:?}", class: "atd", style: "{style}",
                                        div { class: if col == AnimeColumn::Cover { "skeleton sk-cover" } else { "skeleton sk-text" } }
                                    }
                                }
                            }
                        }
                    } else if rows.is_empty() {
                        div { class: "atable-empty", role: "status",
                            Icon { name: IconName::Search, class: "icon-l".to_string() }
                            b { class: "t-strong", "Sonuç yok" }
                            span { class: "muted", "Filtreleri değiştirip tekrar dene." }
                        }
                    } else {
                        for (index, anime) in rows.iter().cloned().enumerate() {
                            AnimeRow {
                                key: "{anime.id}",
                                index,
                                open: expanded.read().contains(&anime.id),
                                selected: selected() == Some(anime.id),
                                styles: styles.clone(),
                                anime,
                                access,
                                cover_origin: cover_origin.clone(),
                                on_toggle: move |id: i64| {
                                    selected.set(Some(id));
                                    focus_body();
                                    let mut ex = expanded.write();
                                    if ex.contains(&id) { ex.retain(|x| *x != id) } else { ex.push(id) }
                                },
                                on_select: move |id| {
                                    selected.set(Some(id));
                                    focus_body();
                                },
                                on_action,
                                on_genre,
                                on_open,
                                on_cover: move |c| cover_pop.set(c),
                            }
                        }
                    }
                }
            }
            div { class: "atable-foot",
                span { class: "t-meta muted", id: "atable-range", "{range_label(page, rows_per_page, total)}" }
                Pagination { page, total_pages: pages, on_change: on_page, disabled: loading, first_last: true }
            }
            if let Some((src, x, y)) = cover_pop() {
                {
                    let top = if y + 8.0 + 450.0 > viewport_h { (y - 56.0 - 8.0 - 450.0).max(8.0) } else { y + 8.0 };
                    rsx! { div { class: "cover-pop", left: "{x}px", top: "{top}px", img { src: "{src}", alt: "", width: "300px", height: "450px" } } }
                }
            }
        }
    }
}

#[component]
fn AnimeRow(
    anime: Anime,
    index: usize,
    open: bool,
    selected: bool,
    styles: Vec<(AnimeColumn, String)>,
    access: ActionAccess,
    cover_origin: String,
    on_toggle: EventHandler<i64>,
    on_select: EventHandler<i64>,
    on_action: EventHandler<(AnimeAction, i64)>,
    on_genre: EventHandler<String>,
    on_open: EventHandler<i64>,
    on_cover: EventHandler<Option<(String, f64, f64)>>,
) -> Element {
    let id = anime.id;
    let class = format!(
        "atr{}{}{}",
        if index % 2 == 0 { " even" } else { "" },
        if open { " open" } else { "" },
        if selected { " selected" } else { "" }
    );
    rsx! {
        div { class: "arow", id: "arow-{id}",
            div {
                class: "{class}",
                role: "row",
                aria_expanded: if open { "true" } else { "false" },
                onclick: move |_| on_select.call(id),
                div {
                    class: "atd atd-expand",
                    style: "flex: 0 0 {EXPAND_WIDTH}px;",
                    id: "expand-{id}",
                    role: "button",
                    aria_label: if open { "Satırı kapat" } else { "Satırı aç" },
                    onclick: move |e: MouseEvent| { e.stop_propagation(); on_toggle.call(id) },
                    div { class: if open { "expand-chevron open" } else { "expand-chevron" }, Icon { name: IconName::ChevronDown, class: "icon-m".to_string() } }
                }
                for (col, style) in styles {
                    div { key: "{col:?}", class: "atd", style: "{style}",
                        Cell { col, anime: anime.clone(), index, access, cover_origin: cover_origin.clone(), on_action, on_genre, on_cover }
                    }
                }
            }
            if open {
                div { class: "arow-panel", AnimeDetailPanel { anime: anime.clone(), cover_origin: cover_origin.clone(), on_open, on_genre } }
            }
        }
    }
}

#[component]
fn Cell(
    col: AnimeColumn,
    anime: Anime,
    index: usize,
    access: ActionAccess,
    cover_origin: String,
    on_action: EventHandler<(AnimeAction, i64)>,
    on_genre: EventHandler<String>,
    on_cover: EventHandler<Option<(String, f64, f64)>>,
) -> Element {
    let id = anime.id;
    match col {
        AnimeColumn::Cover => {
            let src = if anime.cover.is_empty() { String::new() } else { anime.cover_url(&cover_origin) };
            let pop = src.clone();
            rsx! {
                div { class: "cell-cover",
                    if !src.is_empty() {
                        img {
                            src: "{src}", alt: "", width: "40px", height: "56px",
                            onmouseenter: move |e: MouseEvent| {
                                let c = e.client_coordinates();
                                let el = e.element_coordinates();
                                on_cover.call(Some((pop.clone(), c.x - el.x, c.y - el.y + 56.0)));
                            },
                            onmouseleave: move |_| on_cover.call(None),
                        }
                    }
                    if anime.plan_to_watch { div { class: "cover-plan", "P" } }
                }
            }
        }
        AnimeColumn::Name => {
            let english = (!anime.english_name.is_empty() && anime.english_name != anime.name).then(|| anime.english_name.clone());
            match english {
                Some(en) => rsx! {
                    Tooltip { text: en, placement: if index == 0 { TooltipPlacement::Bottom } else { TooltipPlacement::Top },
                        span { class: "cell-name has-english", "{anime.name}" }
                    }
                },
                None => rsx! { span { class: "cell-name", "{anime.name}" } },
            }
        }
        AnimeColumn::AnimeStatus => {
            if anime.anime_status.is_empty() {
                return rsx! {};
            }
            let finished = anime.anime_status == "Finished";
            rsx! { span { class: if finished { "chip chip-finished" } else { "chip chip-airing" }, "{anime.anime_status}" } }
        }
        AnimeColumn::WatchStatus => match episode_cell(&anime) {
            EpisodeCell::PlanToWatch => rsx! { span { class: "chip chip-plan", "Plan To Watch" } },
            EpisodeCell::Completed => rsx! { span { class: "chip chip-done", "Completed" } },
            EpisodeCell::Progress { watched, total, percent } => rsx! {
                div { class: "cell-progress",
                    span { class: "cell-progress-text", if total > 0 { "{watched} / {total}" } else { "{watched}" } }
                    if total > 0 {
                        div { class: "cell-bar", div { class: "cell-bar-fill", width: "{percent}%" } }
                    }
                }
            },
        },
        AnimeColumn::TotalEpisodes => rsx! { span { class: "cell-number", "{anime.total_episodes}" } },
        AnimeColumn::Score => {
            if anime.score == -1.0 {
                return rsx! { span { class: "cell-unrated", "Unrated" } };
            }
            let color = score_color(anime.score);
            let circumference = 2.0 * std::f64::consts::PI * 20.2;
            let arc = circumference * anime.score.clamp(0.0, 100.0) / 100.0;
            let text = if anime.score.fract() == 0.0 { format!("{:.0}", anime.score) } else { format!("{}", anime.score) };
            rsx! {
                div { class: "score-ring", aria_label: "Puan {text}",
                    svg { width: "40", height: "40", view_box: "0 0 44 44",
                        circle {
                            cx: "22", cy: "22", r: "20.2", fill: "none", stroke: "{color}", stroke_width: "3.6",
                            stroke_dasharray: "{arc} 200", transform: "rotate(-90 22 22)",
                        }
                    }
                    span { class: "score-ring-value", color: "{color}", "{text}" }
                }
            }
        }
        AnimeColumn::IsMovie => {
            let movie = anime.is_movie;
            rsx! {
                span { class: if movie { "chip chip-format movie" } else { "chip chip-format tv" },
                    Icon { name: if movie { IconName::Movie } else { IconName::Tv }, class: "icon-xs".to_string() }
                    if movie { "Film" } else { "TV" }
                }
            }
        }
        AnimeColumn::Genre => rsx! { GenreChips { genres: anime.genre.clone(), max: 3, on_genre } },
        AnimeColumn::Actions => {
            let in_watchlist = anime.plan_to_watch;
            let syncing = access.syncing == Some(id);
            let act = move |a: AnimeAction| move |_: MouseEvent| on_action.call((a, id));
            let wl_disabled = !access.logged_in || in_watchlist;
            rsx! {
                // Düğmelerin tıklaması satıra gitmez (satırı açıp kapamasın); odaklanamayan bir öğeye
                // tıklanınca odak boşa düşer, kısayollar çalışsın diye kabuğa geri verilir
                div { class: "cell-actions",
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        if let Some(ui) = try_consume_context::<crate::state::ui::Ui>() { ui.focus_shell(); }
                    },
                    Tooltip { text: if in_watchlist { "Already in Watchlist" } else { "Add to Watchlist" }, placement: TooltipPlacement::Top,
                        div { class: if wl_disabled { "act act-watchlist disabled" } else { "act act-watchlist" }, role: "button", id: "act-watchlist-{id}",
                            aria_disabled: if wl_disabled { "true" } else { "false" },
                            onclick: move |_: MouseEvent| { if !wl_disabled { on_action.call((AnimeAction::AddToWatchlist, id)) } },
                            Icon { name: IconName::ListAdd, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "Update Anime", placement: TooltipPlacement::Top,
                        div { class: if access.logged_in { "act act-edit" } else { "act act-edit disabled" }, role: "button", id: "act-edit-{id}",
                            onclick: move |_: MouseEvent| { if access.logged_in { on_action.call((AnimeAction::Edit, id)) } },
                            Icon { name: IconName::Edit, class: "icon-s".to_string() }
                        }
                    }
                    if access.admin && access.sync {
                        Tooltip { text: "AniList ile senkronize et", placement: TooltipPlacement::Top,
                            div { class: if syncing { "act act-sync disabled" } else { "act act-sync" }, role: "button", id: "act-sync-{id}",
                                onclick: move |e: MouseEvent| { if !syncing { act(AnimeAction::Sync)(e) } },
                                Icon { name: IconName::Sync, class: if syncing { "icon-s spin".to_string() } else { "icon-s".to_string() } }
                            }
                        }
                    }
                    Tooltip { text: "Delete Anime", placement: TooltipPlacement::Top,
                        div { class: if access.admin { "act act-delete" } else { "act act-delete disabled" }, role: "button", id: "act-delete-{id}",
                            onclick: move |_: MouseEvent| { if access.admin { on_action.call((AnimeAction::Delete, id)) } },
                            Icon { name: IconName::Trash, class: "icon-s".to_string() }
                        }
                    }
                }
            }
        }
    }
}

/// Tür çipleri: ilk `max` tanesi, kalanı "+N" (üzerine gelince tam liste). Web `GenreChips`.
#[component]
pub fn GenreChips(
    genres: String,
    max: usize,
    #[props(default)] align_start: bool,
    #[props(default)] on_genre: Option<EventHandler<String>>,
) -> Element {
    let list = genre_list(&genres);
    let rest: Vec<String> = list.iter().skip(max).map(|(_, l)| l.clone()).collect();
    rsx! {
        div { class: if align_start { "genre-chips start" } else { "genre-chips" },
            for (raw, label) in list.into_iter().take(max) {
                {
                    let hue = genre_hue(&label);
                    let style = format!("color: {hue}; background: {}; border-color: {};", alpha(hue, 0.12), alpha(hue, 0.22));
                    rsx! {
                        span {
                            key: "{raw}",
                            class: if on_genre.is_some() { "genre-chip clickable" } else { "genre-chip" },
                            style: "{style}",
                            onclick: move |e: MouseEvent| {
                                if let Some(h) = on_genre {
                                    e.stop_propagation();
                                    h.call(raw.clone());
                                }
                            },
                            "{label}"
                        }
                    }
                }
            }
            if !rest.is_empty() {
                Tooltip { text: rest.join(", "), placement: TooltipPlacement::Top,
                    span { class: "genre-chip more", "+{rest.len()}" }
                }
            }
        }
    }
}

/// "Tablo görünümü": sayfa başına satır ve görünen sütunlar (web `TableViewSettings`)
#[component]
pub fn TableViewSettings(
    columns: Vec<AnimeColumn>,
    hidden: Vec<String>,
    on_hidden: EventHandler<Vec<String>>,
    rows_per_page: usize,
    on_rows_per_page: EventHandler<usize>,
) -> Element {
    let total = columns.len();
    rsx! {
        div { class: "view-settings", id: "view-settings",
            div { class: "col gap-2",
                span { class: "t-label faint", "Sayfa başına satır" }
                div { class: "row gap-2 wrap",
                    for n in ROWS_PER_PAGE_OPTIONS {
                        div {
                            key: "{n}",
                            id: "rpp-{n}",
                            role: "button",
                            aria_pressed: if rows_per_page == n { "true" } else { "false" },
                            class: if rows_per_page == n { "view-chip active" } else { "view-chip" },
                            onclick: move |_| on_rows_per_page.call(n),
                            "{n}"
                        }
                    }
                }
            }
            div { class: "col gap-2",
                span { class: "t-label faint", "Görünen sütunlar" }
                div { class: "row gap-2 wrap",
                    for col in columns {
                        {
                            let visible = !hidden.iter().any(|h| h == col.id());
                            let hidden_now = hidden.clone();
                            rsx! {
                                div {
                                    key: "{col:?}",
                                    id: "colchip-{col.id()}",
                                    role: "button",
                                    aria_pressed: if visible { "true" } else { "false" },
                                    class: if visible { "view-chip active" } else { "view-chip" },
                                    onclick: move |_| if let Some(next) = toggle_hidden(&hidden_now, col.id(), total) { on_hidden.call(next) },
                                    "{col.label()}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn css() -> String {
    format!(
        r#"
.atable {{ display: flex; flex-direction: column; flex-grow: 1; min-height: 0; margin: 0 var(--space-6) var(--space-4); border: 1px solid var(--hairline); border-radius: var(--radius-l); overflow: hidden; background: var(--bg); }}
.atable.dragging {{ cursor: grabbing; }}
.atable-scroll {{ flex-grow: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; display: flex; flex-direction: column; }}
.atable-head {{ position: sticky; top: 0; z-index: 2; display: flex; flex-shrink: 0; height: 40px; background: var(--surface-1); border-bottom: 1px solid var(--hairline); }}
.ath {{ position: relative; display: flex; align-items: center; justify-content: center; gap: 4px; padding: 0 var(--space-3); font-size: 11.5px; font-weight: 600; letter-spacing: 0.5px; text-transform: uppercase; color: var(--text-muted); white-space: nowrap; cursor: pointer; background: var(--surface-1); }}
.ath > span, .ath > svg {{ pointer-events: none; }}
.ath:hover {{ color: var(--text); }}
.ath.sorted {{ color: var(--text); }}
.ath-arrow {{ color: var(--accent); }}
.ath.lifted {{ z-index: 3; background: var(--surface-3); border-radius: var(--radius-s); box-shadow: var(--shadow-float); cursor: grabbing; }}
.ath.drop-target {{ box-shadow: inset 2px 0 0 var(--accent); }}
.col-resize {{ position: absolute; right: -4px; top: 8px; bottom: 8px; width: 8px; z-index: 4; cursor: col-resize; }}
.col-resize:hover {{ background: linear-gradient(90deg, transparent 3px, var(--accent) 3px, var(--accent) 5px, transparent 5px); }}
.flip {{ transform: rotate(180deg); }}
.atable-body {{ display: flex; flex-direction: column; flex-shrink: 0; }}
.atable-body:focus {{ outline: none; }}
.arow {{ display: flex; flex-direction: column; border-bottom: 1px solid rgba(255, 255, 255, 0.03); }}
.atr {{ display: flex; min-height: {rh}px; align-items: center; }}
.atr:hover {{ background: rgba(255, 255, 255, 0.03); }}
.atr.selected {{ background: var(--accent-wash); }}
.atable-body:focus .atr.selected {{ box-shadow: inset 3px 0 0 var(--accent); }}
.atd {{ min-width: 0; padding: 8px 12px; display: flex; align-items: center; justify-content: center; text-align: center; font-size: 13px; color: var(--text); }}
.atd-expand {{ padding: 8px 6px; cursor: pointer; }}
.expand-chevron {{ display: flex; align-items: center; justify-content: center; width: 30px; height: 30px; border-radius: 15px; color: var(--text-muted); transition: transform 250ms cubic-bezier(0.4, 0, 0.2, 1); }}
.atd-expand:hover .expand-chevron {{ background: var(--surface-2); color: var(--text); }}
.expand-chevron.open {{ transform: rotate(180deg); color: var(--text); }}
.arow-panel {{ padding: 4px 8px 12px; animation: k-rise-in var(--motion-base) ease-out; }}
.cell-cover {{ position: relative; width: 40px; height: 56px; border-radius: 6px; background: rgba(255, 255, 255, 0.05); box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35); flex-shrink: 0; }}
.cell-cover img {{ width: 40px; height: 56px; border-radius: 6px; object-fit: cover; display: block; }}
.cover-plan {{ position: absolute; top: -4px; right: -4px; width: 16px; height: 16px; border-radius: 8px; background: #FFD700; color: #000; font-size: 8px; font-weight: 700; display: flex; align-items: center; justify-content: center; box-shadow: 0 2px 4px rgba(0, 0, 0, 0.5); pointer-events: none; }}
.cover-pop {{ position: fixed; z-index: 60; width: 300px; pointer-events: none; border-radius: 12px; overflow: hidden; box-shadow: 0 16px 32px rgba(0, 0, 0, 0.8); animation: k-fade-in var(--motion-fast) ease-out; }}
.cover-pop img {{ display: block; width: 300px; height: 450px; object-fit: cover; }}
.cell-name {{ font-size: 13px; line-height: 1.35; }}
.cell-name.has-english {{ cursor: help; border-bottom: 1px solid rgba(255, 255, 255, 0.25); }}
.atd .tooltip-host {{ flex-shrink: 1; min-width: 0; }}
.atd .tooltip.top, .atd .tooltip.bottom {{ left: 50%; transform: translateX(-50%); }}
.chip {{ display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 8px; border-radius: 11px; font-size: 11px; font-weight: 700; white-space: nowrap; }}
.chip-finished {{ color: #00B0F0; background: rgba(0, 176, 240, 0.15); border: 1px solid #00B0F0; }}
.chip-airing {{ color: #FF4D4D; background: rgba(255, 0, 0, 0.15); border: 1px solid #FF4D4D; }}
.chip-plan {{ color: #FFD700; background: rgba(255, 215, 0, 0.15); }}
.chip-done {{ color: #10B981; background: rgba(16, 185, 129, 0.15); }}
.chip-format {{ border-radius: 6px; font-weight: 600; }}
.chip-format.movie {{ color: #22D3EE; background: rgba(34, 211, 238, 0.12); }}
.chip-format.tv {{ color: #FFA585; background: var(--accent-wash); }}
.icon-xs {{ width: 14px; height: 14px; }}
.cell-progress {{ display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 70px; }}
.cell-progress-text {{ font-size: 12px; font-weight: 700; }}
.cell-bar {{ width: 100%; height: 4px; border-radius: 2px; background: rgba(255, 255, 255, 0.1); overflow: hidden; }}
.cell-bar-fill {{ height: 4px; background: var(--accent); }}
.cell-number {{ font-weight: 600; font-size: 13px; }}
.cell-unrated {{ color: #D3D3D3; font-size: 13px; }}
.score-ring {{ position: relative; width: 40px; height: 40px; flex-shrink: 0; }}
.score-ring svg {{ position: absolute; left: 0; top: 0; }}
.score-ring-value {{ position: absolute; left: 0; top: 0; width: 40px; height: 40px; display: flex; align-items: center; justify-content: center; font-size: 13px; font-weight: 600; }}
.genre-chips {{ display: flex; flex-wrap: wrap; gap: 4px; justify-content: center; }}
.genre-chips.start {{ justify-content: flex-start; }}
.genre-chip {{ display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: 6px; border: 1px solid transparent; font-size: 11px; font-weight: 600; white-space: nowrap; }}
.genre-chip.clickable {{ cursor: pointer; }}
.genre-chip.clickable:hover {{ filter: brightness(1.2); }}
.genre-chip.more {{ color: var(--text-muted); background: rgba(255, 255, 255, 0.06); padding: 0 6px; }}
.cell-actions {{ display: flex; align-items: center; justify-content: center; gap: 4px; }}
.act {{ width: 30px; height: 30px; border-radius: 15px; display: flex; align-items: center; justify-content: center; cursor: pointer; }}
.act-watchlist {{ color: #34D399; }}
.act-watchlist:hover {{ background: rgba(16, 185, 129, 0.15); }}
.act-edit, .act-sync {{ color: var(--accent); }}
.act-edit:hover, .act-sync:hover {{ background: var(--accent-wash); }}
.act-delete {{ color: var(--danger); }}
.act-delete:hover {{ background: rgba(255, 0, 0, 0.15); }}
.act.disabled {{ opacity: 0.4; cursor: default; }}
.act.disabled:hover {{ background: transparent; }}
.spin {{ animation: k-spin 1s linear infinite; }}
@keyframes k-spin {{ from {{ transform: rotate(0deg); }} to {{ transform: rotate(360deg); }} }}
.skeleton.sk-cover {{ width: 40px; height: 56px; border-radius: 6px; }}
.skeleton.sk-text {{ width: 80%; height: 14px; border-radius: 4px; }}
.skeleton.sk-chevron {{ width: 24px; height: 24px; border-radius: 6px; }}
.atable-empty {{ height: 320px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; color: var(--text-muted); }}
.atable-foot {{ display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); padding: 4px var(--space-4); border-top: 1px solid rgba(255, 255, 255, 0.06); flex-shrink: 0; background: var(--surface-1); }}
.atable-foot .pagination {{ padding: var(--space-1) 0; }}
.view-settings {{ display: flex; gap: var(--space-6); flex-wrap: wrap; padding: var(--space-4); margin: 0 var(--space-6) var(--space-3); border: 1px solid var(--hairline); border-radius: var(--radius-l); background: var(--surface-1); }}
.view-chip {{ height: 30px; padding: 0 10px; display: flex; align-items: center; border-radius: 8px; border: 1px solid var(--hairline); background: rgba(255, 255, 255, 0.03); color: var(--text-muted); font-size: 12.5px; cursor: pointer; }}
.view-chip:hover {{ border-color: var(--accent); color: var(--text); }}
.view-chip.active {{ border-color: rgba(139, 124, 246, 0.6); background: rgba(139, 124, 246, 0.18); color: var(--text); font-weight: 600; }}
"#,
        rh = TABLE_ROW_HEIGHT
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_match_web_order_and_ids() {
        let ids: Vec<&str> = AnimeColumn::ALL.iter().map(|c| c.id()).collect();
        assert_eq!(ids, ["Cover", "Name", "AnimeStatus", "WatchStatus", "TotalNumberOfEpisodes", "Score", "IsMovie", "Genre", "__button"]);
        let labels: Vec<&str> = AnimeColumn::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["Kapak", "İsim", "Durum", "İlerleme", "Bölüm", "Puan", "Format", "Türler", "İşlemler"]);
        assert_eq!(AnimeColumn::from_id("__button"), Some(AnimeColumn::Actions));
        assert_eq!(AnimeColumn::Actions.order_key(), None);
    }

    #[test]
    fn sort_toggle_like_web() {
        let s = AnimeSort::default();
        assert_eq!(s, AnimeSort { column: AnimeColumn::Name, descending: false });
        assert!(s.toggled(AnimeColumn::Name).descending);
        // Yeni sütun her zaman artan başlar
        assert!(!s.toggled(AnimeColumn::Score).descending);
    }

    #[test]
    fn hidden_columns_keep_two_visible() {
        let all = AnimeColumn::ALL.len();
        let mut hidden: Vec<String> = Vec::new();
        for id in ["Cover", "AnimeStatus", "WatchStatus", "TotalNumberOfEpisodes", "Score", "IsMovie", "Genre"] {
            hidden = toggle_hidden(&hidden, id, all).unwrap();
        }
        // 2 sütun kaldı: biri daha gizlenemez
        assert_eq!(toggle_hidden(&hidden, "Name", all), None);
        // Gizli olanı açmak her zaman serbest
        assert!(toggle_hidden(&hidden, "Cover", all).is_some());
    }

    #[test]
    fn reorder_keeps_hidden_columns() {
        let hidden = vec!["Genre".to_string()];
        let order = AnimeColumn::ALL.to_vec();
        let mut visible = visible_columns(&order, &hidden);
        assert!(!visible.contains(&AnimeColumn::Genre));
        visible.swap(0, 1);
        let merged = merge_order(&visible, &order, &hidden);
        assert_eq!(merged.len(), 9);
        assert_eq!(merged[0], AnimeColumn::Name);
        assert_eq!(*merged.last().unwrap(), AnimeColumn::Genre);
    }

    #[test]
    fn resize_takes_room_from_nearest_neighbor_with_slack() {
        let cols = [AnimeColumn::Name, AnimeColumn::AnimeStatus, AnimeColumn::Genre];
        // Durum en küçük genişlikte: pay Türler'den alınır
        let w = [200.0, 100.0, 300.0];
        assert_eq!(resize_pair(0, 20.0, &w, &cols), Some((0, 2)));
        // Sola çekmek: Durum büyür, İsim küçülür
        assert_eq!(resize_pair(0, -20.0, &w, &cols), Some((1, 0)));
        // Hiçbir yerde pay yok
        let tight = [140.0, 100.0, 150.0];
        assert_eq!(resize_pair(0, 20.0, &tight, &cols), None);
        assert_eq!(resize_pair(2, 20.0, &w, &cols), None);
    }

    #[test]
    fn range_and_pages() {
        assert_eq!(range_label(1, 10, 311), "1–10 / 311 anime");
        assert_eq!(range_label(32, 10, 311), "311–311 / 311 anime");
        assert_eq!(range_label(1, 10, 0), "Kayıt yok");
        assert_eq!(page_count(311, 10), 32);
        assert_eq!(page_count(0, 10), 0);
    }

    #[test]
    fn drop_index_from_pointer() {
        let w = [64.0, 200.0, 100.0];
        assert_eq!(header_drop_index(10.0, &w), 0);
        assert_eq!(header_drop_index(64.0, &w), 1);
        assert_eq!(header_drop_index(300.0, &w), 2);
        assert_eq!(header_drop_index(9999.0, &w), 2);
    }

    #[test]
    fn sorting_with_id_tiebreak() {
        let mut rows = crate::fixtures::sample_anime(40);
        sort_anime(&mut rows, AnimeSort { column: AnimeColumn::Score, descending: true });
        assert!(rows.windows(2).all(|p| p[0].score >= p[1].score));
        assert!(rows.windows(2).all(|p| p[0].score != p[1].score || p[0].id < p[1].id));
        sort_anime(&mut rows, AnimeSort { column: AnimeColumn::Name, descending: false });
        assert!(rows.windows(2).all(|p| p[0].name.to_lowercase() <= p[1].name.to_lowercase()));
        // Kapak sunucuda tanımsız: isme göre
        let mut by_cover = rows.clone();
        sort_anime(&mut by_cover, AnimeSort { column: AnimeColumn::Cover, descending: false });
        assert_eq!(by_cover, rows);
    }
}
