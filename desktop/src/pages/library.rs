//! Kitaplığım (web `components/library/ShelfLibrary.tsx`): elindeki fiziksel kitap ve manga
//! ciltlerini seri bazında takip eder. Seri kartları, tür sekmeleri, arama; seri penceresinde
//! ad/tür/toplam/kapak/not düzenleme, cilt ızgarası (tıkla: boş → sende var → istiyorum → boş),
//! aralıkla toplu ekleme ("1-12, 14") ve seriyi silme. Metinler web'dekiyle aynı.

use dioxus::prelude::*;

use crate::api::library::*;
use crate::components::button::is_activation_key;
use crate::components::*;
use crate::pages::screen::{LabeledDropdown, count_text, norm_count, parse_count};
use crate::state::session::use_auth;
use crate::state::ui::use_ui;
use crate::utils::time::sleep_ms;

/// Açık pencere: yeni seri ya da var olan bir seri
#[derive(Clone, Copy, PartialEq, Debug)]
enum Open {
    New,
    Series(i64),
}

#[component]
pub fn ShelfLibraryPage() -> Element {
    let auth = use_auth();
    let mut kind = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut q = use_signal(String::new);
    let mut items = use_signal(|| None::<Vec<ShelfSeries>>);
    let mut error = use_signal(|| None::<String>);
    let mut open = use_signal(|| None::<Open>);
    let mut reload = use_signal(|| 0u32);

    let mut search_gen = use_signal(|| 0u64);
    let on_search = move |v: String| {
        search.set(v.clone());
        let g = *search_gen.peek() + 1;
        search_gen.set(g);
        spawn(async move {
            sleep_ms(300).await;
            if *search_gen.peek() == g && *q.peek() != v {
                q.set(v);
            }
        });
    };

    let load_auth = auth.clone();
    use_effect(move || {
        let (k, text) = (kind(), q());
        let _ = reload();
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.library_list(&k, &text).await {
                Ok(list) => {
                    items.set(Some(list));
                    error.set(None);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    error.set(Some(e.user_message_or("Kitaplık alınamadı")));
                    items.set(Some(Vec::new()));
                }
            }
        });
    });

    let list = items();
    let count_label = match &list {
        None => "Yükleniyor…".to_string(),
        Some(l) => format!("{} seri · {} cilt", l.len(), l.iter().map(|s| s.owned_count).sum::<i64>()),
    };
    let tabs = vec![TabItem::new("", "Hepsi"), TabItem::new("manga", "Manga"), TabItem::new("book", "Kitap")];
    let on_open = use_callback(move |id: i64| open.set(Some(Open::Series(id))));

    rsx! {
        div { class: "anime-page", id: "library-page",
            div { class: "anime-head",
                div { class: "col",
                    span { class: "anime-title", "Kitaplığım" }
                    span { class: "t-meta muted", id: "library-count", "{count_label}" }
                }
                div { class: "grow" }
                Button { id: "library-add", label: "Yeni seri", icon: IconName::Plus, variant: ButtonVariant::Primary, onclick: move |_| open.set(Some(Open::New)) }
            }
            div { class: "screen-filters",
                TabBar { id: "library-kind", tabs, active: kind(), on_change: move |k: String| kind.set(k) }
                SearchInput { id: "library-search", value: search(), placeholder: "Seri ara…", on_input: on_search, width: 220.0 }
            }
            div { class: "screen-body",
                if let Some(msg) = error() {
                    div { class: "screen-error",
                        span { class: "grow", "{msg}" }
                        Button { label: "Tekrar dene", onclick: move |_| reload += 1 }
                    }
                }
                match list {
                    None => rsx! {
                        div { class: "screen-grid", for i in 0..8 { div { key: "{i}", class: "skeleton screen-card-sk" } } }
                    },
                    Some(l) if l.is_empty() && error().is_none() => rsx! {
                        div { class: "screen-empty", id: "library-empty",
                            span { class: "screen-empty-icon", Icon { name: IconName::Shelf, class: "icon-l".to_string() } }
                            span { class: "screen-empty-text", "Kitaplığın boş" }
                            span { class: "t-meta muted", "Bir seri ekle, sonra elindeki ciltleri işaretle." }
                            Button { label: "İlk seriyi ekle", variant: ButtonVariant::Primary, onclick: move |_| open.set(Some(Open::New)) }
                        }
                    },
                    Some(l) => rsx! {
                        div { class: "screen-grid", id: "library-grid",
                            for s in l {
                                SeriesCard { key: "{s.id}", s, on_open }
                            }
                        }
                    },
                }
            }
            if let Some(o) = open() {
                SeriesDialog { open: o, on_close: move |_| open.set(None), on_changed: move |_| reload += 1 }
            }
        }
    }
}

#[component]
fn SeriesCard(s: ShelfSeries, on_open: Callback<i64>) -> Element {
    let total = s.total();
    let pct = s.owned_ratio() * 100.0;
    let id = s.id;
    let count = if total > 0 { format!("{} / {total} cilt", s.owned_count) } else { format!("{} cilt", s.owned_count) };
    rsx! {
        div { class: "screen-card lib-card", role: "button", tabindex: "0", onclick: move |_| on_open.call(id),
            onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { on_open.call(id) },
            div { class: "screen-cover",
                if !s.cover.is_empty() {
                    img { src: "{s.cover}", alt: "" }
                } else {
                    div { class: "screen-cover-empty", Icon { name: IconName::Shelf, class: "icon-l".to_string() } }
                }
            }
            div { class: "screen-card-body",
                span { class: "screen-card-name ellipsis", title: "{s.title}", "{s.title}" }
                div { class: "lib-card-meta",
                    span { class: "lib-kind", "{kind_label(&s.kind)}" }
                    span { class: "screen-card-sub", "{count}" }
                    if s.wanted_count > 0 {
                        span { class: "lib-wanted-chip", "{s.wanted_count} istek" }
                    }
                }
                if total > 0 {
                    div { class: "lib-bar", div { class: "screen-progress-fill", style: "width: {pct}%;" } }
                }
            }
        }
    }
}

fn input_of(s: &ShelfSeries) -> ShelfSeriesInput {
    ShelfSeriesInput {
        title: s.title.clone(),
        kind: s.kind.clone(),
        total_volumes: s.total_volumes,
        cover: s.cover.clone(),
        notes: s.notes.clone(),
    }
}

#[component]
fn SeriesDialog(open: Open, on_close: EventHandler<()>, on_changed: EventHandler<()>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut series = use_signal(|| None::<ShelfSeries>);
    let mut form = use_signal(|| ShelfSeriesInput { kind: "manga".into(), ..Default::default() });
    let mut range = use_signal(String::new);
    let mut busy = use_signal(|| false);
    // Bir kutuda istek sürerken ikinci tıklama yeni istek açmaz
    let mut pending = use_signal(|| None::<i64>);
    let mut confirm = use_signal(|| false);
    let mut deleting = use_signal(|| false);
    let loaded = use_memo(move || matches!(open, Open::New) || series.read().is_some());

    let mut apply = move |s: ShelfSeries| {
        form.set(input_of(&s));
        series.set(Some(s));
    };

    let get_auth = auth.clone();
    use_hook(move || {
        if let Open::Series(id) = open {
            let auth = get_auth.clone();
            spawn(async move {
                match auth.api.library_get(id).await {
                    Ok(s) => apply(s),
                    Err(e) => {
                        auth.handle_error(&e);
                        ui.error(e.user_message_or("İşlem başarısız"));
                        on_close.call(());
                    }
                }
            });
        }
    });

    let save_auth = auth.clone();
    let save = move |_| {
        if *busy.peek() {
            return;
        }
        let auth = save_auth.clone();
        let payload = form.peek().clone();
        let current = series.peek().as_ref().map(|s| s.id);
        busy.set(true);
        spawn(async move {
            let res = match current {
                Some(id) => auth.api.library_update(id, &payload).await,
                None => auth.api.library_create(&payload).await,
            };
            match res {
                Ok(s) => {
                    apply(s);
                    on_changed.call(());
                    if current.is_none() {
                        ui.success("Seri eklendi, şimdi ciltlerini işaretleyebilirsin");
                    }
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("İşlem başarısız"));
                }
            }
            busy.set(false);
        });
    };

    let set_auth = auth.clone();
    let set_numbers = use_callback(move |(numbers, wanted, clear_range): (Vec<i64>, bool, bool)| {
        let Some(id) = series.peek().as_ref().map(|s| s.id) else { return };
        if numbers.is_empty() {
            return;
        }
        let auth = set_auth.clone();
        spawn(async move {
            match auth.api.library_set_volumes(id, &numbers, wanted).await {
                Ok(s) => {
                    apply(s);
                    on_changed.call(());
                    if clear_range {
                        range.set(String::new());
                    }
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("İşlem başarısız"));
                }
            }
            pending.set(None);
        });
    });

    let cycle_auth = auth.clone();
    let cycle = use_callback(move |n: i64| {
        if pending.peek().is_some() {
            return;
        }
        let Some(s) = series.peek().clone() else { return };
        pending.set(Some(n));
        match s.state_of(n) {
            VolumeState::None => set_numbers.call((vec![n], false, false)),
            VolumeState::Owned => set_numbers.call((vec![n], true, false)),
            VolumeState::Wanted => {
                let auth = cycle_auth.clone();
                let ids = s.volume_ids(n);
                spawn(async move {
                    let mut result = Ok(());
                    for id in ids {
                        if let Err(e) = auth.api.library_remove_volume(id).await {
                            result = Err(e);
                            break;
                        }
                    }
                    let result = match result {
                        Ok(()) => auth.api.library_get(s.id).await,
                        Err(e) => Err(e),
                    };
                    match result {
                        Ok(s) => {
                            apply(s);
                            on_changed.call(());
                        }
                        Err(e) => {
                            auth.handle_error(&e);
                            ui.error(e.user_message_or("İşlem başarısız"));
                        }
                    }
                    pending.set(None);
                });
            }
        }
    });

    let del_auth = auth.clone();
    let remove = move |_| {
        let Some(id) = series.peek().as_ref().map(|s| s.id) else { return };
        let auth = del_auth.clone();
        deleting.set(true);
        spawn(async move {
            match auth.api.library_remove(id).await {
                Ok(()) => {
                    on_changed.call(());
                    on_close.call(());
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("İşlem başarısız"));
                    deleting.set(false);
                    confirm.set(false);
                }
            }
        });
    };

    let f = form();
    let current = series();
    let title = match &current {
        None if matches!(open, Open::New) => "Yeni seri".to_string(),
        _ if !f.title.is_empty() => f.title.clone(),
        _ => "Seri".to_string(),
    };
    let numbers = parse_volume_range(&range());
    let range_hint = if numbers.is_empty() { "Örn. 1-12, 14".to_string() } else { format!("{} cilt", numbers.len()) };
    let kind_options: Vec<MenuOption> = KINDS.iter().map(|(k, v)| MenuOption::new(*k, *v)).collect();
    let can_save = !busy() && !f.title.trim().is_empty();
    let has_series = current.is_some();
    let series_title = current.as_ref().map(|s| s.title.clone()).unwrap_or_default();
    let pend = pending();

    rsx! {
        Modal { title, id: "library-series", size: ModalSize::Large, on_close: move |_| on_close.call(()),
            footer: rsx! {
                if has_series {
                    IconButton { id: "library-series-delete", icon: IconName::Trash, label: "Seriyi sil", onclick: move |_| confirm.set(true) }
                }
                div { class: "grow" }
                Button { label: "Kapat", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "library-series-save", label: if has_series { "Kaydet" } else { "Ekle" }, variant: ButtonVariant::Primary,
                    loading: busy(), disabled: !can_save, onclick: save }
            },
            if !loaded() {
                RowSkeleton { rows: 4 }
            } else {
                div { class: "col gap-4",
                    div { class: "lib-form",
                        TextField { id: "lib-title", label: "Seri adı", value: f.title.clone(), autofocus: !has_series,
                            on_input: move |v: String| form.write().title = v }
                        LabeledDropdown { label: "Tür",
                            Dropdown { id: "lib-kind", label: "—", value: f.kind.clone(), options: kind_options, on_change: move |v| form.write().kind = v }
                        }
                        DraftField { id: "lib-total", label: "Toplam cilt", value: count_text(f.total_volumes), normalize: Normalizer(norm_count),
                            placeholder: "Bilinmiyorsa boş", on_input: move |v: String| form.write().total_volumes = parse_count(&v) }
                        div { class: "lib-cover",
                            TextField { id: "lib-cover", label: "Kapak bağlantısı", value: f.cover.clone(), on_input: move |v: String| form.write().cover = v }
                        }
                        TextField { id: "lib-notes", label: "Not", value: f.notes.clone(), on_input: move |v: String| form.write().notes = v }
                    }
                    if let Some(s) = current {
                        div { class: "col gap-2",
                            span { class: "t-heading", "Ciltler" }
                            span { class: "t-meta muted", id: "lib-vol-summary",
                                {format!(
                                    "Kutuya tıkla: boş → sende var → istiyorum → boş. {} cilt sende{}.",
                                    s.owned_count,
                                    if s.wanted_count > 0 { format!(", {} cilt istek listesinde", s.wanted_count) } else { String::new() }
                                )}
                            }
                            if s.slots() > 0 {
                                div { class: "lib-vols", id: "lib-vols",
                                    for n in 1..=s.slots() {
                                        {
                                            let st = s.state_of(n);
                                            let class = match st {
                                                VolumeState::Owned => "lib-vol owned",
                                                VolumeState::Wanted => "lib-vol wanted",
                                                VolumeState::None => "lib-vol",
                                            };
                                            let class = if pend == Some(n) { format!("{class} busy") } else { class.to_string() };
                                            rsx! {
                                                div { key: "{n}", class: "{class}", role: "button", tabindex: "0", aria_label: "Cilt {n}",
                                                    onclick: move |_| cycle.call(n),
                                                    onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { e.prevent_default(); cycle.call(n) },
                                                    "{n}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "lib-range",
                            div { class: "lib-range-field",
                                TextField { id: "lib-range", label: "Cilt aralığı", value: range(), placeholder: "1-12, 14", hint: range_hint,
                                    on_input: move |v: String| range.set(v) }
                            }
                            {
                                let (a, b) = (numbers.clone(), numbers.clone());
                                rsx! {
                                    Button { id: "lib-range-owned", label: "Sende var olarak ekle", disabled: numbers.is_empty(),
                                        onclick: move |_| set_numbers.call((a.clone(), false, true)) }
                                    div { class: "lib-warn",
                                        Button { id: "lib-range-wanted", label: "İstek listesine ekle", disabled: numbers.is_empty(),
                                            onclick: move |_| set_numbers.call((b.clone(), true, true)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if confirm() {
            ConfirmationDialog {
                title: "Seriyi sil",
                message: format!("“{series_title}” ve ciltleri silinsin mi?"),
                confirm_label: "Sil",
                destructive: true,
                busy: deleting(),
                on_confirm: remove,
                on_cancel: move |_| confirm.set(false),
            }
        }
    }
}

pub const CSS: &str = r#"
.lib-card { cursor: pointer; }
.lib-card:hover { background: var(--surface-2); }
.lib-card-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 2px 0; }
.lib-kind { height: 20px; padding: 0 8px; border-radius: 10px; display: inline-flex; align-items: center; font-size: 11px; font-weight: 500; color: var(--text); background: rgba(255, 255, 255, 0.08); }
.lib-wanted-chip { height: 20px; padding: 0 8px; border-radius: 10px; display: inline-flex; align-items: center; font-size: 11px; font-weight: 500; color: var(--warning); background: rgba(183, 121, 31, 0.18); }
.lib-bar { height: 4px; border-radius: 2px; overflow: hidden; background: rgba(255, 255, 255, 0.06); margin-top: auto; }
.lib-form { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: 12px; }
.lib-cover { grid-column: 1 / 3; }
.lib-vols { display: grid; grid-template-columns: repeat(auto-fill, minmax(46px, 1fr)); gap: 6px; }
.lib-vol { cursor: pointer; text-align: center; padding: 7px 0; border-radius: 8px; font-weight: 600; font-size: 13px; color: var(--text-faint); border: 1px solid rgba(255, 255, 255, 0.12); }
.lib-vol:hover { border-color: var(--text-muted); }
.lib-vol.owned { color: #fff; background: rgba(31, 157, 99, 0.55); border-color: var(--success); }
.lib-vol.wanted { color: var(--warning); border: 1px dashed var(--warning); }
.lib-vol.busy { opacity: 0.5; }
.lib-range { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 8px; }
.lib-range-field { flex: 1 1 200px; min-width: 200px; }
.lib-range .button { margin-top: 22px; }
.lib-warn .button { color: var(--warning); border-color: rgba(183, 121, 31, 0.6); }
"#;
