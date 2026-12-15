//! Tasarım sistemi: bileşen kütüphanesinin tüm durumları ve Faz 2 denemeleri (sanal ızgara,
//! sanal tablo, sürükle-bırak, hareket). Buradaki bütün kayıtlar yapay **örnek veridir**
//! (`fixtures`), hiçbir şey sunucuya yazılmaz.

use dioxus::prelude::*;

use crate::components::table;
use crate::components::*;
use crate::fixtures;
use crate::models::{Anime, MediaItem, WatchState};
use crate::state::prefs::LocalPrefs;
use crate::state::ui::use_ui;
use crate::utils::list::move_item;

/// Galerinin başlangıç ayarları (headless testler farklı değerlerle başlatır)
#[derive(Clone, PartialEq, Debug)]
pub struct DemoConfig {
    pub grid_items: usize,
    pub table_items: usize,
    pub virtualize: bool,
    pub tab: &'static str,
}

impl Default for DemoConfig {
    fn default() -> Self {
        let grid_items = std::env::var("KIROKU_DEMO_ITEMS").ok().and_then(|v| v.parse().ok()).unwrap_or(240);
        Self { grid_items, table_items: 10_000, virtualize: true, tab: "components" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GridSort {
    Title,
    Score,
    Year,
    Progress,
}

impl GridSort {
    const ALL: [GridSort; 4] = [Self::Title, Self::Score, Self::Year, Self::Progress];
    fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Score => "score",
            Self::Year => "year",
            Self::Progress => "progress",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Title => "Ada göre (A-Z)",
            Self::Score => "Puana göre",
            Self::Year => "Yıla göre (yeni)",
            Self::Progress => "İlerlemeye göre",
        }
    }
    fn from_key(k: &str) -> Self {
        Self::ALL.into_iter().find(|s| s.key() == k).unwrap_or(Self::Title)
    }
}

pub fn sort_grid(items: &mut [MediaItem], key: GridSort) {
    match key {
        GridSort::Title => items.sort_by_key(|a| a.title.to_lowercase()),
        GridSort::Score => items.sort_by(|a, b| b.score.total_cmp(&a.score)),
        GridSort::Year => items.sort_by(|a, b| b.year.cmp(&a.year)),
        GridSort::Progress => items.sort_by(|a, b| media::progress_percent(b).total_cmp(&media::progress_percent(a))),
    }
}

#[component]
pub fn DesignSystemPage() -> Element {
    let demo = try_use_context::<DemoConfig>().unwrap_or_default();
    let mut tab = use_signal(move || demo.tab.to_string());
    let tabs = vec![
        TabItem::new("components", "Bileşenler"),
        TabItem::new("grid", "Kart ızgarası").count(demo.grid_items),
        TabItem::new("table", "Tablo").count(demo.table_items),
        TabItem::new("sortable", "Sürükle-bırak"),
        TabItem::new("motion", "Hareket"),
    ];
    rsx! {
        div { class: "ds-page",
            div { class: "ds-head",
                PageHeader { title: "Bileşenler ve denemeler", description: "Bileşenlerin tüm durumları ve masaüstü denemeleri. Buradaki kayıtlar yapay örnek veridir; sunucuya hiçbir şey yazılmaz." }
                div { class: "ds-tabs", TabBar { id: "ds-tabs", tabs, active: tab(), on_change: move |t| tab.set(t) } }
            }
            match tab().as_str() {
                "grid" => rsx! { GridDemo { count: demo.grid_items, virtualize: demo.virtualize } },
                "table" => rsx! { TableDemo { count: demo.table_items } },
                "sortable" => rsx! { SortableDemo {} },
                "motion" => rsx! { MotionDemo {} },
                _ => rsx! { ComponentGallery {} },
            }
        }
    }
}

#[component]
fn Section(#[props(into)] title: String, children: Element) -> Element {
    rsx! {
        section { class: "ds-section",
            div { class: "t-label faint ds-section-title", "{crate::utils::text::tr_upper(&title)}" }
            div { class: "ds-row", {children} }
        }
    }
}

#[component]
fn ComponentGallery() -> Element {
    let mut ui = use_ui();
    let mut query = use_signal(String::new);
    let mut name = use_signal(|| "Mushishi".to_string());
    let mut dropdown = use_signal(|| "score".to_string());
    let mut chips = use_signal(|| vec![WatchState::Watching]);
    let mut page = use_signal(|| 4usize);
    let mut rating = use_signal(|| 72u32);
    let mut toggle = use_signal(|| true);
    let mut sub_tab = use_signal(|| "all".to_string());
    let mut modal = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let mut confirm_busy = use_signal(|| false);
    let mut menu = use_signal(|| None::<(f64, f64)>);
    let options: Vec<MenuOption> = GridSort::ALL.iter().map(|s| MenuOption::new(s.key(), s.label())).collect();
    let mut episodes = use_signal(|| "-3".to_string());
    let name_error = if name().trim().is_empty() { Some("Ad boş bırakılamaz".to_string()) } else { None };
    let episodes_error = match episodes().trim().parse::<i64>() {
        Ok(n) if n >= 0 => None,
        Ok(_) => Some("0 ya da daha büyük olmalı".to_string()),
        Err(_) => Some("Sayı olmalı".to_string()),
    };
    let sample = fixtures::sample_items(3);

    rsx! {
        div { class: "content ds-gallery", id: "content",
            Section { title: "Düğmeler",
                Button { label: "Kaydet", variant: ButtonVariant::Primary, icon: IconName::Check, id: "btn-primary", onclick: move |_| ui.success("Kaydedildi (örnek)") }
                Button { label: "İptal", onclick: move |_| ui.info("İkincil düğme") }
                Button { label: "Ayrıntılar", variant: ButtonVariant::Ghost }
                Button { label: "Sil", variant: ButtonVariant::Danger, icon: IconName::Trash, onclick: move |_| confirm.set(true) }
                Button { label: "Devre dışı", disabled: true }
                Button { label: "Kaydediliyor", variant: ButtonVariant::Primary, loading: true }
                IconButton { icon: IconName::Edit, label: "Düzenle" }
                IconButton { icon: IconName::Grid, label: "Izgara görünümü", active: true }
                IconButton { icon: IconName::Trash, label: "Devre dışı", disabled: true }
            }
            Section { title: "Girdiler",
                SearchInput { value: query(), placeholder: "Arşivde ara", shortcut: "Ctrl K", on_input: move |v| query.set(v), width: 280.0 }
                div { class: "ds-field", TextField { label: "Ad", value: name(), on_input: move |v| name.set(v), error: name_error, placeholder: "Anime adı" } }
                div { class: "ds-field", TextField { label: "Bölüm sayısı", value: episodes(), on_input: move |v| episodes.set(v), error: episodes_error } }
                div { class: "ds-field", TextField { label: "Not", value: String::new(), on_input: |_| {}, placeholder: "İsteğe bağlı", hint: "Yalnızca sen görürsün" } }
                div { class: "ds-field", TextField { label: "Kaynak", value: "AniList".to_string(), on_input: |_| {}, disabled: true } }
            }
            Section { title: "Seçim",
                Dropdown { id: "ds-sort", label: "Sırala", icon: IconName::Sort, value: dropdown(), options: options.clone(), on_change: move |v| dropdown.set(v) }
                Dropdown { label: "Devre dışı", value: String::new(), options: options.clone(), on_change: |_| {}, disabled: true }
                Toggle { label: "Anahtar", checked: toggle(), on_change: move |v| toggle.set(v) }
                Toggle { label: "Devre dışı anahtar", checked: false, on_change: |_| {}, disabled: true }
                RatingControl { id: "ds-rating", value: rating(), on_change: move |v| rating.set(v) }
            }
            Section { title: "Filtreler",
                FilterPanel { title: "Durum", active_count: chips().len(), on_clear: move |_| chips.set(Vec::new()),
                    for state in WatchState::ALL {
                        FilterChip {
                            key: "{state:?}",
                            label: state.label(),
                            selected: chips().contains(&state),
                            count: 12,
                            on_toggle: move |_| {
                                let mut c = chips.write();
                                if let Some(i) = c.iter().position(|s| *s == state) { c.remove(i); } else { c.push(state); }
                            },
                        }
                    }
                    FilterChip { label: "Devre dışı", selected: false, disabled: true, on_toggle: |_| {} }
                }
            }
            Section { title: "Sekmeler ve sayfalama",
                div { class: "ds-wide",
                    TabBar { tabs: vec![TabItem::new("all", "Tümü").count(240), TabItem::new("tv", "TV").count(180), TabItem::new("movie", "Film").count(60)], active: sub_tab(), on_change: move |t| sub_tab.set(t) }
                    Pagination { page: page(), total_pages: 20, on_change: move |p| page.set(p) }
                }
            }
            Section { title: "Rozet, avatar, istatistik",
                for state in WatchState::ALL {
                    StatusBadge { key: "{state:?}", state }
                }
                UserAvatar { name: "Doğukan" }
                UserAvatar { name: "Kiroku", size: 44.0 }
                div { class: "ds-stats",
                    StatCard { label: "Tamamlanan", value: "128", detail: "Bu yıl 34", progress: 0.64 }
                    StatCard { label: "İzlenen bölüm", value: "3.412", detail: "≈ 1.180 saat" }
                    StatCard { label: "Ortalama puan", value: "78", detail: "100 üzerinden" }
                }
            }
            Section { title: "İpucu ve kartlar",
                Tooltip { text: "Bu bir ipucu (üzerine gel ya da odaklan)",
                    Button { label: "Üzerime gel" }
                }
                for item in sample {
                    MediaCard {
                        key: "{item.id}",
                        selected: item.id == 2,
                        item,
                        on_open: move |_| modal.set(true),
                        on_select: |_| {},
                        on_context: move |(_, x, y)| menu.set(Some((x, y))),
                    }
                }
            }
            Section { title: "Yükleniyor, boş, hata",
                div { class: "ds-wide ds-states",
                    div { class: "ds-state-cell", CardSkeleton { count: 1 } }
                    div { class: "ds-state-cell", EmptyState { icon: IconName::Search, title: "Sonuç yok", message: "Aramayı ya da filtreleri değiştir.", action_label: "Filtreleri temizle", on_action: |_| {} } }
                    div { class: "ds-state-cell", ErrorState { title: "Liste yüklenemedi", message: "Sunucuya ulaşılamadı. İnternet bağlantını kontrol edip tekrar dene.", on_retry: move |_| ui.info("Yeniden deneniyor (örnek)") } }
                }
            }
            Section { title: "Katmanlar",
                Button { label: "Modal aç", id: "open-modal", onclick: move |_| modal.set(true) }
                Button { label: "Onay iste", id: "open-confirm", onclick: move |_| confirm.set(true) }
                Button { label: "Bilgi bildirimi", onclick: move |_| ui.info("Liste güncellendi") }
                Button { label: "Başarı bildirimi", id: "toast-success", onclick: move |_| ui.success("Kaydedildi") }
                Button { label: "Hata bildirimi", id: "toast-error", onclick: move |_| ui.error("Kaydedilemedi: sunucu yanıt vermedi") }
            }
            if modal() {
                Modal {
                    title: "Mushishi",
                    id: "ds-modal",
                    on_close: move |_| modal.set(false),
                    footer: rsx! {
                        Button { label: "Kapat", variant: ButtonVariant::Ghost, id: "modal-close", onclick: move |_| modal.set(false) }
                        Button { label: "Kaydet", variant: ButtonVariant::Primary, onclick: move |_| { modal.set(false); ui.success("Kaydedildi (örnek)") } }
                    },
                    div { class: "col gap-4",
                        span { class: "muted", "Modal içeriği: form alanları, ayrıntılar ya da önizleme. Esc ya da arka plana tıklamak kapatır." }
                        RatingControl { value: rating(), on_change: move |v| rating.set(v) }
                    }
                }
            }
            if confirm() {
                ConfirmationDialog {
                    title: "Kayıt silinsin mi?",
                    message: "Bu işlem geri alınamaz. (Örnek: gerçekte hiçbir şey silinmez.)",
                    confirm_label: "Sil",
                    destructive: true,
                    busy: confirm_busy(),
                    on_confirm: move |_| {
                        confirm_busy.set(true);
                        spawn(async move {
                            crate::utils::time::sleep_ms(700).await;
                            confirm_busy.set(false);
                            confirm.set(false);
                            ui.success("Silindi (örnek)");
                        });
                    },
                    on_cancel: move |_| confirm.set(false),
                }
            }
            if let Some((x, y)) = menu() {
                ContextMenu {
                    x, y,
                    items: vec![
                        ContextItem::new("open", "Ayrıntıları aç").icon(IconName::Info),
                        ContextItem::new("edit", "Düzenle").icon(IconName::Edit),
                        ContextItem::new("later", "Sonra (devre dışı örnek)").disabled(true),
                        ContextItem::new("remove", "Listeden çıkar").icon(IconName::Trash).danger().separated(),
                    ],
                    on_action: move |a: &'static str| { menu.set(None); if a == "open" { modal.set(true) } else { ui.info(format!("Seçilen: {a}")) } },
                    on_dismiss: move |_| menu.set(None),
                }
            }
        }
    }
}

/// Sanal kart ızgarası denemesi: arama (üst çubuk), durum filtresi, sıralama, sağ tık, ayrıntı.
#[component]
fn GridDemo(count: usize, virtualize: bool) -> Element {
    let mut ui = use_ui();
    let mut items = use_signal(move || fixtures::sample_items(count));
    let mut status = use_signal(|| None::<WatchState>);
    let mut sort = use_signal(|| GridSort::Title);
    let mut selected = use_signal(|| None::<i64>);
    let mut detail = use_signal(|| None::<i64>);
    let mut menu = use_signal(|| None::<(i64, f64, f64)>);
    let mut virt = use_signal(move || virtualize);
    let mut stats = use_signal(|| (0usize, 0usize));

    let list = use_memo(move || {
        let q = ui.search_query.read().trim().to_lowercase();
        let s = status();
        let mut v: Vec<MediaItem> = items
            .read()
            .iter()
            .filter(|i| s.is_none_or(|st| i.status == st))
            .filter(|i| q.is_empty() || i.title.to_lowercase().contains(&q) || i.subtitle.to_lowercase().contains(&q))
            .cloned()
            .collect();
        sort_grid(&mut v, sort());
        v
    });
    let shown = list.read().len();
    let total = items.read().len();
    let detail_item = detail().and_then(|id| items.read().iter().find(|i| i.id == id).cloned());
    let (rendered, columns) = stats();

    rsx! {
        div { class: "toolbar",
            FilterChip { id: "chip-all", label: "Tümü", selected: status().is_none(), on_toggle: move |_| status.set(None) }
            for st in WatchState::ALL {
                FilterChip { key: "{st:?}", id: "chip-{st:?}", label: st.label(), selected: status() == Some(st), on_toggle: move |_| status.set(Some(st)) }
            }
            span { class: "toolbar-count", id: "grid-count", "{shown} / {total} örnek kayıt" }
            div { class: "grow" }
            FilterChip { id: "chip-virtual", label: "Sanallaştırma", selected: virt(), on_toggle: move |_| virt.toggle() }
            Dropdown {
                id: "sort",
                label: "Sırala",
                align_end: true,
                icon: IconName::Sort,
                value: sort().key().to_string(),
                options: GridSort::ALL.iter().map(|s| MenuOption::new(s.key(), s.label())).collect::<Vec<_>>(),
                on_change: move |k: String| sort.set(GridSort::from_key(&k)),
            }
        }
        if shown == 0 {
            div { class: "content", id: "content",
                EmptyState { icon: IconName::Search, title: "Sonuç yok", message: "Aramayı ya da filtreyi değiştir.", action_label: "Filtreyi temizle", on_action: move |_| status.set(None) }
            }
        } else {
            MediaGrid {
                items: list(),
                selected: selected(),
                virtualize: virt(),
                on_select: move |id| selected.set(Some(id)),
                on_open: move |id| detail.set(Some(id)),
                on_context: move |c| menu.set(Some(c)),
                on_rendered: move |s| stats.set(s),
            }
        }
        div { class: "ds-measure", id: "grid-measure", "Çizilen kart: {rendered} · Sütun: {columns}" }
        if let Some((id, x, y)) = menu() {
            ContextMenu {
                x, y,
                items: vec![
                    ContextItem::new("open", "Ayrıntıları aç").icon(IconName::Info),
                    ContextItem::new("watching", "İzleniyor olarak işaretle"),
                    ContextItem::new("completed", "Tamamlandı olarak işaretle").icon(IconName::Check),
                    ContextItem::new("remove", "Listeden çıkar").icon(IconName::Trash).danger().separated(),
                ],
                on_action: move |a: &'static str| {
                    menu.set(None);
                    match a {
                        "open" => detail.set(Some(id)),
                        "watching" | "completed" => {
                            let st = if a == "watching" { WatchState::Watching } else { WatchState::Completed };
                            if let Some(i) = items.write().iter_mut().find(|i| i.id == id) {
                                i.status = st;
                                if st == WatchState::Completed { i.watched = i.episodes; }
                            }
                            ui.info(format!("Örnek kayıt güncellendi: {}", st.label()));
                        }
                        _ => {
                            items.write().retain(|i| i.id != id);
                            ui.info("Örnek kayıt listeden çıkarıldı");
                        }
                    }
                },
                on_dismiss: move |_| menu.set(None),
            }
        }
        if let Some(item) = detail_item {
            DetailModal { item, on_close: move |_| detail.set(None) }
        }
    }
}

#[component]
fn DetailModal(item: MediaItem, on_close: EventHandler<()>) -> Element {
    let mut score = use_signal(move || item.score.round() as u32);
    rsx! {
        Modal { title: item.title.clone(), id: "detail-modal", size: ModalSize::Large, on_close,
            footer: rsx! { Button { label: "Kapat", id: "modal-close", onclick: move |_| on_close.call(()) } },
            div { class: "detail",
                MediaPoster { src: item.poster.clone(), alt: item.title.clone(), width: 200.0, height: 300.0 }
                div { class: "col gap-3 grow",
                    if !item.subtitle.is_empty() {
                        div { class: "muted jp", "{item.subtitle}" }
                    }
                    div { class: "row gap-5",
                        div { class: "col gap-1", span { class: "t-label faint", "Durum" } StatusBadge { state: item.status } }
                        div { class: "col gap-1", span { class: "t-label faint", "İlerleme" } span { class: "t-strong", "{item.watched} / {item.episodes}" } }
                        div { class: "col gap-1", span { class: "t-label faint", "Yıl" } span { class: "t-strong", "{item.year}" } }
                    }
                    div { class: "col gap-2", span { class: "t-label faint", "Puanın" } RatingControl { value: score(), on_change: move |v| score.set(v) } }
                    div { class: "row gap-2 wrap",
                        for g in item.genres.iter() {
                            span { key: "{g}", class: "genre", "{g}" }
                        }
                    }
                    span { class: "t-meta faint", "Örnek veri: değişiklikler kaydedilmez." }
                }
            }
        }
    }
}

/// Anime tablosu denemesi: web'deki `/anime` tablo görünümüyle aynı sütunlar ve davranış.
/// Sayfalama, sıralama, tür filtresi ve arama burada örnek veri üzerinde istemcide yapılır;
/// gerçek sayfada (Faz 4) aynı parametreler `get-anime-table` isteğine gider.
#[component]
fn TableDemo(count: usize) -> Element {
    let mut ui = use_ui();
    let mut prefs = use_context::<Signal<LocalPrefs>>();
    let mut items = use_signal(move || fixtures::sample_anime(count));
    let mut order = use_signal(|| AnimeColumn::ALL.to_vec());
    let mut sort = use_signal(AnimeSort::default);
    let mut page = use_signal(|| 1usize);
    let mut genres = use_signal(Vec::<String>::new);
    let mut show_view = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let mut syncing = use_signal(|| None::<i64>);
    let mut editing = use_signal(|| None::<Anime>);
    let mut deleting = use_signal(|| None::<i64>);
    let mut detail = use_signal(|| None::<i64>);

    let hidden = prefs.read().table_hidden_columns.clone();
    let rpp = prefs.read().table_rows_per_page;
    let filtered = use_memo(move || {
        let q = ui.search_query.read().trim().to_lowercase();
        let g = genres();
        let mut v: Vec<Anime> = items
            .read()
            .iter()
            .filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q) || a.english_name.to_lowercase().contains(&q))
            .filter(|a| g.iter().all(|want| a.genres().contains(&want.as_str())))
            .cloned()
            .collect();
        table::sort_anime(&mut v, sort());
        v
    });
    // Filtre ya da arama değişince ilk sayfaya dön (web: filtre değişince setPage(1))
    let filter_key = (ui.search_query.read().clone(), genres());
    use_effect(use_reactive!(|filter_key| {
        let _ = filter_key;
        page.set(1);
    }));
    let total = filtered.read().len();
    let pages = table::page_count(total, rpp).max(1);
    let current = page().min(pages);
    let rows: Vec<Anime> = filtered.read().iter().skip((current - 1) * rpp).take(rpp).cloned().collect();
    let visible = table::visible_columns(&order(), &hidden);
    let hidden_for_merge = hidden.clone();
    let detail_item = detail().and_then(|id| items.read().iter().find(|a| a.id == id).cloned());

    rsx! {
        div { class: "toolbar",
            span { class: "toolbar-count", id: "table-count", "{total} örnek anime" }
            for g in genres() {
                FilterChip {
                    key: "{g}",
                    label: format!("Tür: {}", crate::utils::genres::genre_label(&g)),
                    selected: true,
                    on_toggle: move |_| genres.write().retain(|x| *x != g),
                }
            }
            div { class: "grow" }
            FilterChip { id: "chip-loading", label: "Yükleniyor durumu", selected: loading(), on_toggle: move |_| loading.toggle() }
            Button { label: "Tablo görünümü", id: "btn-view", icon: IconName::Columns, onclick: move |_| show_view.toggle() }
        }
        if show_view() {
            TableViewSettings {
                columns: order(),
                hidden: hidden.clone(),
                on_hidden: move |h: Vec<String>| prefs.write().table_hidden_columns = h,
                rows_per_page: rpp,
                on_rows_per_page: move |n| { prefs.write().table_rows_per_page = n; page.set(1); },
            }
        }
        AnimeTable {
            rows,
            total,
            page: current,
            rows_per_page: rpp,
            on_page: move |p| page.set(p),
            loading: loading(),
            columns: visible,
            on_columns: move |next: Vec<AnimeColumn>| {
                let merged = table::merge_order(&next, &order(), &hidden_for_merge);
                order.set(merged);
            },
            sort: sort(),
            on_sort: move |s| sort.set(s),
            access: ActionAccess { logged_in: true, admin: true, syncing: syncing(), sync: true },
            on_action: move |(action, id): (AnimeAction, i64)| match action {
                AnimeAction::AddToWatchlist => {
                    if let Some(a) = items.write().iter_mut().find(|a| a.id == id) { a.plan_to_watch = true; }
                    ui.success("Watchlist'e eklendi (örnek kayıt)");
                }
                AnimeAction::Edit => editing.set(items.read().iter().find(|a| a.id == id).cloned()),
                AnimeAction::Sync => {
                    syncing.set(Some(id));
                    spawn(async move {
                        crate::utils::time::sleep_ms(900).await;
                        syncing.set(None);
                        ui.info("Örnek kayıt: AniList senkronu gerçek sayfada (Faz 4) yapılır");
                    });
                }
                AnimeAction::Delete => deleting.set(Some(id)),
            },
            on_genre: move |g: String| {
                let mut v = genres.write();
                if let Some(p) = v.iter().position(|x| *x == g) { v.remove(p); } else { v.push(g); }
            },
            on_open: move |id| detail.set(Some(id)),
        }
        if let Some(a) = editing() {
            EditAnimeModal {
                anime: a,
                on_close: move |_| editing.set(None),
                on_save: move |a: Anime| {
                    if let Some(x) = items.write().iter_mut().find(|x| x.id == a.id) { *x = a; }
                    editing.set(None);
                    ui.success("Anime güncellendi (örnek kayıt)");
                },
            }
        }
        if let Some(id) = deleting() {
            ConfirmationDialog {
                title: "Anime silinsin mi?",
                message: "Örnek kayıt listeden kaldırılır; sunucuya hiçbir şey gönderilmez.",
                confirm_label: "Sil",
                destructive: true,
                on_confirm: move |_| {
                    items.write().retain(|a| a.id != id);
                    deleting.set(None);
                    ui.success("Anime silindi (örnek kayıt)");
                },
                on_cancel: move |_| deleting.set(None),
            }
        }
        if let Some(a) = detail_item {
            Modal { title: a.name.clone(), id: "anime-detail", size: ModalSize::Large, on_close: move |_| detail.set(None),
                footer: rsx! { Button { label: "Kapat", onclick: move |_| detail.set(None) } },
                AnimeDetailPanel { anime: a.clone(), cover_origin: String::new(), on_open: |_| {}, on_genre: |_| {} }
                span { class: "t-meta faint", "Anime detay sayfası Faz 4'te; burada aynı özet gösteriliyor." }
            }
        }
    }
}

/// Puan ve izlenen bölüm düzenleme (örnek kayıt üzerinde)
#[component]
fn EditAnimeModal(anime: Anime, on_close: EventHandler<()>, on_save: EventHandler<Anime>) -> Element {
    let initial = anime.clone();
    let mut score = use_signal(move || initial.score.max(0.0).round() as u32);
    let mut watched = use_signal(move || anime.watch_status.max(0).to_string());
    let a = anime.clone();
    let parsed = watched().trim().parse::<i64>();
    let error = match parsed {
        Ok(n) if n < 0 => Some("0 ya da daha büyük olmalı".to_string()),
        Ok(n) if a.total_episodes > 0 && n > a.total_episodes => Some(format!("En fazla {}", a.total_episodes)),
        Ok(_) => None,
        Err(_) => Some("Sayı olmalı".to_string()),
    };
    let can_save = error.is_none();
    rsx! {
        Modal { title: format!("{} · düzenle", a.name), id: "edit-modal", on_close,
            footer: rsx! {
                Button { label: "İptal", onclick: move |_| on_close.call(()) }
                Button { label: "Kaydet", id: "edit-save", variant: ButtonVariant::Primary, disabled: !can_save,
                    onclick: move |_| {
                        let mut next = a.clone();
                        next.score = score() as f64;
                        next.watch_status = watched().trim().parse().unwrap_or(next.watch_status);
                        on_save.call(next);
                    },
                }
            },
            div { class: "col gap-4",
                div { class: "col gap-2", span { class: "t-label faint", "Puan" } RatingControl { value: score(), on_change: move |v| score.set(v) } }
                TextField { label: "İzlenen bölüm", value: watched(), on_input: move |v| watched.set(v), error }
            }
        }
    }
}

#[component]
fn SortableDemo() -> Element {
    let mut items = use_signal(|| {
        fixtures::sample_items(10)
            .into_iter()
            .map(|i| SortableItem { id: i.id, title: i.title, meta: format!("{} · {} bölüm", i.format, i.episodes) })
            .collect::<Vec<_>>()
    });
    let mut last = use_signal(|| None::<(usize, usize)>);
    rsx! {
        div { class: "content", id: "content",
            div { class: "ds-narrow col gap-3",
                span { class: "muted", "Satırı tutup sürükle ya da listeye odaklanıp ↑/↓ ile seç, Alt+↑/↓ ile taşı. (Watchlist sırası Faz 5'te bununla yapılacak.)" }
                SortableList { id: "sortable", items: items(), on_reorder: move |(from, to)| { move_item(&mut items.write(), from, to); last.set(Some((from, to))); } }
                span { class: "t-meta faint", id: "sortable-last",
                    match last() { Some((f, t)) => format!("Son taşıma: {} → {}", f + 1, t + 1), None => "Henüz taşıma yok".to_string() }
                }
            }
        }
    }
}

#[component]
fn MotionDemo() -> Element {
    let mut replay = use_signal(|| 0u32);
    let mut wide = use_signal(|| false);
    rsx! {
        div { class: "content", id: "content",
            div { class: "ds-narrow col gap-5",
                span { class: "muted", "Stylo CSS animasyonları (@keyframes) ve geçişleri (transition). Ayarlar → Hareketi azalt hepsini kapatır." }
                div { class: "row gap-3",
                    Button { label: "Girişi yeniden oynat", id: "motion-replay", onclick: move |_| replay += 1 }
                    Button { label: "Geçişi tetikle", id: "motion-toggle", onclick: move |_| wide.toggle() }
                }
                div { class: "row gap-4",
                    div { key: "{replay}", class: "motion-box rise", id: "motion-rise", "k-rise-in" }
                    div { key: "f{replay}", class: "motion-box fade", "k-fade-in" }
                    div { class: "motion-box skeleton", "k-shimmer" }
                }
                div { class: if wide() { "motion-bar wide" } else { "motion-bar" }, id: "motion-bar" }
            }
        }
    }
}

pub const CSS: &str = r#"
.ds-page { display: flex; flex-direction: column; flex-grow: 1; min-height: 0; }
.ds-head { flex-shrink: 0; position: relative; z-index: 2; background: var(--bg); }
.ds-tabs { padding: 0 var(--space-6); }
.ds-gallery { display: flex; flex-direction: column; gap: var(--space-5); }
.ds-section { display: flex; flex-direction: column; gap: var(--space-3); }
.ds-section-title { padding-bottom: 2px; border-bottom: 1px solid var(--hairline); }
.ds-row { display: flex; flex-wrap: wrap; align-items: flex-start; gap: var(--space-3); }
.ds-wide { width: 100%; display: flex; flex-direction: column; gap: var(--space-2); }
.ds-field { width: 220px; }
.ds-stats { display: flex; gap: var(--space-3); flex-grow: 1; }
.ds-stats .stat-card { flex-grow: 1; flex-basis: 0; }
.ds-states { flex-direction: row; align-items: stretch; }
.ds-state-cell { flex-grow: 1; flex-basis: 0; min-width: 0; border: 1px dashed var(--hairline); border-radius: var(--radius-l); padding: var(--space-3); overflow: hidden; }
.ds-state-cell .state-box { padding: var(--space-5) var(--space-3); }
.ds-narrow { max-width: 620px; }
.ds-measure { position: relative; z-index: 2; background: var(--bg); flex-shrink: 0; padding: 6px var(--space-6); font-size: 11.5px; color: var(--text-faint); border-top: 1px solid var(--hairline); white-space: nowrap; }
.toolbar { position: relative; z-index: 2; background: var(--bg); display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-6) var(--space-2); flex-shrink: 0; }
.toolbar-count { white-space: nowrap; font-size: 12.5px; color: var(--text-faint); margin-left: var(--space-2); }
.detail { display: flex; gap: var(--space-5); }
.genre { font-size: 12px; color: var(--text-muted); background: var(--surface-2); border-radius: 12px; padding: 3px 10px; }
.wrap { flex-wrap: wrap; }
.motion-box {
  width: 140px; height: 90px; border-radius: var(--radius-m); background: var(--surface-2); border: 1px solid var(--hairline);
  display: flex; align-items: center; justify-content: center; font-size: 12px; color: var(--text-muted);
}
.motion-box.rise { animation: k-rise-in 600ms ease-out; }
.motion-box.fade { animation: k-fade-in 900ms ease-out; }
.motion-bar { width: 120px; height: 10px; border-radius: 5px; background: var(--surface-3); transition: width 400ms ease-in-out, background-color 400ms ease-in-out; }
.motion-bar.wide { width: 520px; background: var(--accent); }
"#;
