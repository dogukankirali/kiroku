//! Form denetimleri: iki/çok seçenekli düğme grubu (web `Segmented`), yazarak süzülen seçim
//! kutusu (web MUI `Autocomplete`, tekli ve çoklu) ve takvimli tarih alanı (web `DatePicker`).
//!
//! Hepsi kendi çizimimiz. Açılır listeler kaydırma yerine yazarak daraltılır (en fazla
//! `COMBO_VISIBLE` seçenek gösterilir): Blitz isabet testi taşmayı hesaba katmadığından (L12)
//! kaydırılan bir listenin görünmeyen öğeleri tıklama yakalayabilir.

use std::rc::Rc;

use chrono::{Datelike, Local, NaiveDate};
use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use super::menu::MenuOption;
use super::table::GenreChips;
use crate::state::ui::use_ui;
use crate::utils::text::{fold, tr_upper};
use crate::utils::time::sleep_ms;

pub const COMBO_VISIBLE: usize = 8;

#[derive(Clone, PartialEq, Debug)]
pub struct SegmentOption {
    pub value: String,
    pub label: String,
    pub icon: Option<IconName>,
}

impl SegmentOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>, icon: Option<IconName>) -> Self {
        Self { value: value.into(), label: label.into(), icon }
    }
}

/// Yan yana seçenekler, biri seçili (web `FormControls.Segmented`)
#[component]
pub fn Segmented(
    options: Vec<SegmentOption>,
    value: String,
    on_change: EventHandler<String>,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
) -> Element {
    let base = id.clone().unwrap_or_else(|| "segmented".into());
    rsx! {
        div { class: if disabled { "segmented disabled" } else { "segmented" }, id, role: "radiogroup",
            for o in options {
                div {
                    key: "{o.value}",
                    id: "{base}-{o.value}",
                    class: if o.value == value { "segment active" } else { "segment" },
                    role: "radio",
                    aria_checked: if o.value == value { "true" } else { "false" },
                    onclick: {
                        let v = o.value.clone();
                        move |e: MouseEvent| { e.stop_propagation(); if !disabled { on_change.call(v.clone()) } }
                    },
                    if let Some(icon) = o.icon {
                        Icon { name: icon, class: "icon-s".to_string() }
                    }
                    span { "{o.label}" }
                }
            }
        }
    }
}

/// `query`'ye uyan seçenekler (Türkçe I/İ ve büyük/küçük harf farkı yok sayılır)
pub fn filter_options(options: &[MenuOption], query: &str) -> Vec<MenuOption> {
    let q = fold(query.trim());
    options.iter().filter(|o| q.is_empty() || fold(&o.label).contains(&q) || fold(&o.value).contains(&q)).cloned().collect()
}

/// Yazarak süzülen seçim kutusu. `multiple` ise seçilenler çip olarak kutuda durur, liste
/// seçimden sonra açık kalır (web `disableCloseOnSelect`); çipe tıklamak ya da boş kutuda
/// geri silme son seçimi kaldırır.
#[component]
pub fn ComboBox(
    #[props(into)] label: String,
    options: Vec<MenuOption>,
    selected: Vec<String>,
    on_change: EventHandler<Vec<String>>,
    #[props(default)] multiple: bool,
    #[props(default, into)] placeholder: String,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
    /// Çoklu seçimde çipler tür renkleriyle gösterilir (web `GenreChip`)
    #[props(default)]
    genre_chips: bool,
) -> Element {
    let mut ui = use_ui();
    let mut query = use_signal(String::new);
    let mut focused = use_signal(|| false);
    let mut highlight = use_signal(|| None::<usize>);
    let mut input_el = use_signal(|| None::<Rc<MountedData>>);
    let base = id.clone().unwrap_or_else(|| "combo".into());

    let visible: Vec<MenuOption> = filter_options(&options, &query());
    let more = visible.len().saturating_sub(COMBO_VISIBLE);
    let shown: Vec<MenuOption> = visible.into_iter().take(COMBO_VISIBLE).collect();
    let open = focused() && !disabled;
    let single_label = if multiple {
        String::new()
    } else {
        selected.first().and_then(|v| options.iter().find(|o| &o.value == v)).map(|o| o.label.clone()).unwrap_or_default()
    };

    let sel = selected.clone();
    let choose = use_callback(move |value: String| {
        if multiple {
            let mut next = sel.clone();
            if let Some(i) = next.iter().position(|v| *v == value) {
                next.remove(i);
            } else {
                next.push(value);
            }
            on_change.call(next);
            query.set(String::new());
            // Seçenek tıklaması odağı girdiden alır: liste açık kalsın diye geri ver
            if let Some(el) = input_el.peek().clone() {
                ui.text_input_focused.set(true);
                spawn(async move {
                    let _ = el.set_focus(true).await;
                });
            }
        } else {
            on_change.call(vec![value]);
            query.set(String::new());
            focused.set(false);
            ui.focus_shell();
        }
    });

    let key_shown = shown.clone();
    let key_sel = selected.clone();
    let onkeydown = move |e: KeyboardEvent| {
        let n = key_shown.len();
        match e.key() {
            Key::Named(NamedKey::ArrowDown) if n > 0 => {
                e.prevent_default();
                e.stop_propagation();
                highlight.set(Some(highlight().map_or(0, |i| (i + 1) % n)));
            }
            Key::Named(NamedKey::ArrowUp) if n > 0 => {
                e.prevent_default();
                e.stop_propagation();
                highlight.set(Some(match highlight() {
                    None | Some(0) => n - 1,
                    Some(i) => i - 1,
                }));
            }
            Key::Named(NamedKey::Enter) => {
                e.prevent_default();
                e.stop_propagation();
                if let Some(o) = highlight().and_then(|i| key_shown.get(i)).or(if n == 1 { key_shown.first() } else { None }) {
                    choose(o.value.clone());
                }
            }
            Key::Named(NamedKey::Escape) => {
                e.stop_propagation();
                focused.set(false);
                query.set(String::new());
                ui.focus_shell();
            }
            Key::Named(NamedKey::Backspace) if multiple && query.peek().is_empty() && !key_sel.is_empty() => {
                let mut next = key_sel.clone();
                next.pop();
                on_change.call(next);
            }
            _ => {}
        }
    };

    let chips_sel = selected.clone();
    let remove = move |value: String| {
        if disabled {
            return;
        }
        let next: Vec<String> = chips_sel.iter().filter(|v| **v != value).cloned().collect();
        on_change.call(next);
    };
    let remove2 = remove.clone();
    let shown_placeholder = if multiple {
        if selected.is_empty() { placeholder.clone() } else { String::new() }
    } else if single_label.is_empty() {
        placeholder.clone()
    } else {
        single_label.clone()
    };
    // Tekli seçimde odak yokken seçili değer yazı olarak görünür; yazmaya başlayınca süzer
    let input_value = if !multiple && !focused() { single_label.clone() } else { query() };

    rsx! {
        div { class: if disabled { "combo disabled" } else { "combo" }, id: "{base}",
            span { class: "t-label faint", "{tr_upper(&label)}" }
            div {
                class: if open { "combo-box open" } else { "combo-box" },
                onclick: move |_| {
                    if let Some(el) = input_el.peek().clone() && !disabled {
                        spawn(async move { let _ = el.set_focus(true).await; });
                    }
                },
                if multiple && !selected.is_empty() {
                    if genre_chips {
                        GenreChips { genres: selected.join(", "), max: 40, align_start: true, on_genre: move |g: String| remove(g) }
                    } else {
                        for v in selected.clone() {
                            span { key: "{v}", class: "combo-chip", onclick: { let v = v.clone(); let r = remove2.clone(); move |e: MouseEvent| { e.stop_propagation(); r(v.clone()) } },
                                "{options.iter().find(|o| o.value == v).map(|o| o.label.clone()).unwrap_or(v.clone())}"
                                Icon { name: IconName::Close, class: "icon-xs".to_string() }
                            }
                        }
                    }
                }
                div { class: "field-wrap combo-input",
                    if input_value.is_empty() && !shown_placeholder.is_empty() {
                        span { class: if !multiple && !single_label.is_empty() { "field-placeholder strong" } else { "field-placeholder" }, aria_hidden: "true", "{shown_placeholder}" }
                    }
                    input {
                        id: "{base}-input",
                        class: "field-input",
                        r#type: "text",
                        role: "combobox",
                        aria_label: "{label}",
                        aria_expanded: if open { "true" } else { "false" },
                        disabled,
                        value: "{input_value}",
                        onmounted: move |e: MountedEvent| input_el.set(Some(e.data())),
                        oninput: move |e: FormEvent| { query.set(e.value()); highlight.set(None); },
                        onfocus: move |_| { ui.text_input_focused.set(true); focused.set(true); },
                        onblur: move |_| {
                            ui.text_input_focused.set(false);
                            spawn(async move {
                                sleep_ms(150).await;
                                if !*ui.text_input_focused.peek() {
                                    focused.set(false);
                                    query.set(String::new());
                                    highlight.set(None);
                                }
                            });
                        },
                        onkeydown,
                    }
                }
                if !multiple && !selected.is_empty() && !disabled {
                    div { class: "combo-clear", role: "button", aria_label: "Temizle", title: "Temizle",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); on_change.call(Vec::new()) },
                        Icon { name: IconName::Close, class: "icon-xs".to_string() }
                    }
                }
                Icon { name: IconName::ChevronDown, class: "icon-s faint".to_string() }
            }
            if open {
                div { class: "combo-pop", id: "{base}-list", role: "listbox",
                    for (i, o) in shown.iter().enumerate() {
                        div {
                            key: "{o.value}",
                            id: "{base}-opt-{i}",
                            role: "option",
                            class: format!(
                                "menu-item{}{}",
                                if selected.contains(&o.value) { " selected" } else { "" },
                                if highlight() == Some(i) { " highlighted" } else { "" }
                            ),
                            onmouseenter: move |_| highlight.set(Some(i)),
                            onclick: { let v = o.value.clone(); move |e: MouseEvent| { e.stop_propagation(); choose(v.clone()) } },
                            span { class: "grow ellipsis", "{o.label}" }
                            if selected.contains(&o.value) {
                                Icon { name: IconName::Check, class: "icon-s".to_string() }
                            }
                        }
                    }
                    if shown.is_empty() {
                        div { class: "combo-note", "Sonuç yok" }
                    } else if more > 0 {
                        div { class: "combo-note", "{more} seçenek daha · yazarak daralt" }
                    }
                }
            }
        }
    }
}

/// "YYYY-MM-DD" ↔ "GG.AA.YYYY"
pub fn display_date(iso: &str) -> String {
    NaiveDate::parse_from_str(iso, "%Y-%m-%d").map(|d| d.format("%d.%m.%Y").to_string()).unwrap_or_default()
}

/// Kullanıcının yazdığı tarihi okur: "7.10.2026", "07.10.2026", "07/10/2026", "2026-10-07"
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    let t = text.trim();
    NaiveDate::parse_from_str(t, "%Y-%m-%d").ok().or_else(|| {
        let parts: Vec<&str> = t.split(['.', '/', '-']).collect();
        if parts.len() != 3 {
            return None;
        }
        let d = parts[0].parse().ok()?;
        let m = parts[1].parse().ok()?;
        let y: i32 = parts[2].parse().ok()?;
        if !(1900..=9999).contains(&y) {
            return None;
        }
        NaiveDate::from_ymd_opt(y, m, d)
    })
}

/// Tarih alanı kuralları (web `WatchDateFields`): ileri tarih yok, `min`den önce olamaz
pub fn check_date(date: NaiveDate, min: Option<NaiveDate>, today: NaiveDate) -> Result<(), &'static str> {
    if date > today {
        return Err("İleri bir tarih seçilemez");
    }
    if let Some(m) = min
        && date < m
    {
        return Err("Bitiş tarihi başlamadan önce olamaz");
    }
    Ok(())
}

pub const MONTHS_TR: [&str; 12] =
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/// Ay takvimi: pazartesiyle başlayan 6 haftalık ızgaranın ilk günü
pub fn calendar_start(year: i32, month: u32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    first - chrono::Duration::days(first.weekday().num_days_from_monday() as i64)
}

pub const CALENDAR_HEIGHT: f64 = 336.0;

/// Takvimin pencere içindeki yeri: alanın altı, sığmıyorsa üstü
pub fn calendar_position(left: f64, field_top: f64, field_bottom: f64, window_h: f64) -> (f64, f64) {
    let below = field_bottom + 6.0;
    let top = if below + CALENDAR_HEIGHT > window_h - 8.0 { (field_top - CALENDAR_HEIGHT - 6.0).max(8.0) } else { below };
    (left, top)
}

fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let idx = year * 12 + month as i32 - 1 + delta;
    (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
}

/// Takvimli tarih alanı. Değer "YYYY-MM-DD" ya da boş; yazarak (GG.AA.YYYY) ya da takvimden seçilir.
#[component]
pub fn DateField(
    #[props(into)] label: String,
    value: String,
    on_change: EventHandler<String>,
    #[props(default)] min: Option<String>,
    #[props(default, into)] hint: String,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
) -> Element {
    let mut ui = use_ui();
    let today = Local::now().date_naive();
    let mut text = use_signal(|| display_date(&value));
    let mut error = use_signal(|| None::<&'static str>);
    let mut open = use_signal(|| false);
    // Takvim `position: fixed` ile alanın altına (sığmazsa üstüne) açılır: modal içeriğinin
    // kaydırma kutusunda kırpılmasın
    let mut pop_pos = use_signal(|| (0.0_f64, 0.0_f64));
    let mut box_el = use_signal(|| None::<Rc<MountedData>>);
    let window_h = try_use_context::<Signal<crate::state::prefs::LocalPrefs>>().map(|p| p.peek().window_height).unwrap_or(860.0);
    let current = NaiveDate::parse_from_str(&value, "%Y-%m-%d").ok();
    let initial = current.unwrap_or(today);
    let mut view = use_signal(|| (initial.year(), initial.month()));
    let base = id.clone().unwrap_or_else(|| "date".into());
    let min_date = min.as_deref().and_then(|m| NaiveDate::parse_from_str(m, "%Y-%m-%d").ok());

    // Dışarıdan değişen değer (takvim, temizle) yazıyı günceller
    let v = value.clone();
    use_effect(use_reactive!(|v| {
        text.set(display_date(&v));
        error.set(None);
    }));

    let mut commit = move |t: String| {
        if t.trim().is_empty() {
            error.set(None);
            on_change.call(String::new());
            return;
        }
        match parse_date(&t) {
            None => error.set(Some("GG.AA.YYYY biçiminde gir")),
            Some(d) => match check_date(d, min_date, today) {
                Err(msg) => error.set(Some(msg)),
                Ok(()) => {
                    error.set(None);
                    text.set(d.format("%d.%m.%Y").to_string());
                    on_change.call(d.format("%Y-%m-%d").to_string());
                }
            },
        }
    };

    let (vy, vm) = view();
    let start = calendar_start(vy, vm);
    let days: Vec<NaiveDate> = (0..42).map(|i| start + chrono::Duration::days(i)).collect();
    let class =
        format!("textfield date-field{}{}", if error().is_some() { " invalid" } else { "" }, if disabled { " disabled" } else { "" });
    let empty = text().is_empty();

    rsx! {
        div { class: "{class}", id: "{base}",
            div { class: "textfield-label", span { class: "t-label faint", "{tr_upper(&label)}" } }
            div { class: "textfield-box", onmounted: move |e: MountedEvent| box_el.set(Some(e.data())),
                div { class: "field-wrap",
                    if empty {
                        span { class: "field-placeholder", aria_hidden: "true", "GG.AA.YYYY" }
                    }
                    input {
                        id: "{base}-input",
                        class: "field-input",
                        r#type: "text",
                        aria_label: "{label}",
                        disabled,
                        value: "{text}",
                        oninput: move |e: FormEvent| text.set(e.value()),
                        onfocus: move |_| ui.text_input_focused.set(true),
                        onblur: move |_| { ui.text_input_focused.set(false); commit(text.peek().clone()) },
                        onkeydown: move |e: KeyboardEvent| if matches!(e.key(), Key::Named(NamedKey::Enter)) {
                            e.prevent_default();
                            e.stop_propagation();
                            commit(text.peek().clone());
                        },
                    }
                }
                if !value.is_empty() && !disabled {
                    div { class: "combo-clear", role: "button", id: "{base}-clear", aria_label: "Tarihi sil", title: "Tarihi sil",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); text.set(String::new()); error.set(None); on_change.call(String::new()) },
                        Icon { name: IconName::Close, class: "icon-xs".to_string() }
                    }
                }
                div {
                    class: if disabled { "date-toggle disabled" } else { "date-toggle" },
                    role: "button",
                    id: "{base}-calendar",
                    aria_label: "Takvimi aç",
                    title: "Takvimi aç",
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        if !disabled {
                            let d = NaiveDate::parse_from_str(&value, "%Y-%m-%d").unwrap_or(today);
                            view.set((d.year(), d.month()));
                            if open() {
                                open.set(false);
                                return;
                            }
                            let el = box_el.peek().clone();
                            spawn(async move {
                                if let Some(el) = el
                                    && let Ok(r) = el.get_client_rect().await
                                {
                                    pop_pos.set(calendar_position(r.min_x(), r.min_y(), r.max_y(), window_h));
                                }
                                open.set(true);
                            });
                        }
                    },
                    Icon { name: IconName::Calendar, class: "icon-s".to_string() }
                }
            }
            if let Some(err) = error() {
                span { class: "field-error", role: "alert", "{err}" }
            } else if !hint.is_empty() {
                span { class: "field-hint", "{hint}" }
            }
            if open() {
                div { class: "click-catcher", onclick: move |e: MouseEvent| { e.stop_propagation(); open.set(false); ui.focus_shell(); } }
                div { class: "calendar-pop", id: "{base}-pop", style: "left: {pop_pos().0}px; top: {pop_pos().1}px;", onclick: move |e: MouseEvent| e.stop_propagation(),
                    div { class: "calendar-head",
                        div { class: "date-toggle", role: "button", id: "{base}-prev", aria_label: "Önceki ay",
                            onclick: move |_| { let (y, m) = view(); view.set(shift_month(y, m, -1)); },
                            Icon { name: IconName::ChevronLeft, class: "icon-s".to_string() }
                        }
                        span { class: "grow calendar-title", "{MONTHS_TR[(vm - 1) as usize]} {vy}" }
                        div { class: "date-toggle", role: "button", id: "{base}-next", aria_label: "Sonraki ay",
                            onclick: move |_| { let (y, m) = view(); view.set(shift_month(y, m, 1)); },
                            Icon { name: IconName::ChevronRight, class: "icon-s".to_string() }
                        }
                    }
                    div { class: "calendar-grid",
                        for w in ["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pa"] {
                            span { key: "{w}", class: "calendar-wd", "{w}" }
                        }
                        for d in days {
                            {
                                let blocked = check_date(d, min_date, today).is_err();
                                let cls = format!(
                                    "calendar-day{}{}{}{}",
                                    if d.month() != vm { " other" } else { "" },
                                    if Some(d) == current { " selected" } else { "" },
                                    if d == today { " today" } else { "" },
                                    if blocked { " blocked" } else { "" },
                                );
                                rsx! {
                                    div {
                                        key: "{d}",
                                        class: "{cls}",
                                        id: "{base}-day-{d}",
                                        role: "button",
                                        onclick: move |_| {
                                            if !blocked {
                                                open.set(false);
                                                error.set(None);
                                                on_change.call(d.format("%Y-%m-%d").to_string());
                                                ui.focus_shell();
                                            }
                                        },
                                        "{d.day()}"
                                    }
                                }
                            }
                        }
                    }
                    div { class: "calendar-foot",
                        div { class: "calendar-link", role: "button", id: "{base}-today",
                            onclick: move |_| {
                                if check_date(today, min_date, today).is_ok() {
                                    open.set(false);
                                    on_change.call(today.format("%Y-%m-%d").to_string());
                                    ui.focus_shell();
                                }
                            },
                            "Bugün"
                        }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.segmented { display: flex; gap: 2px; padding: 3px; border-radius: var(--radius-m); background: var(--surface-2); border: 1px solid var(--hairline); min-height: 38px; flex-wrap: wrap; }
.segmented.disabled { opacity: 0.5; }
.segment { flex: 1 1 0px; display: flex; align-items: center; justify-content: center; gap: 6px; padding: 6px 10px; border-radius: 7px; color: var(--text-muted); cursor: pointer; font-size: 13px; white-space: nowrap; }
.segmented.disabled .segment { cursor: default; }
.segment:hover { color: var(--text); }
.segment.active { background: var(--accent-wash); color: var(--accent-soft); font-weight: 600; }

.combo { position: relative; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.combo-box {
  min-height: 38px; display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding: 3px var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m); cursor: text;
}
.combo-box:hover { border-color: var(--text-faint); }
.combo-box.open { border-color: var(--accent); }
.combo.disabled .combo-box { opacity: 0.55; cursor: default; }
.combo-input { min-width: 80px; flex: 1 1 80px; }
.field-placeholder.strong { color: var(--text); }
.combo-chip { display: flex; align-items: center; gap: 4px; padding: 2px 8px; border-radius: 999px; background: var(--surface-3); font-size: 12px; color: var(--text); cursor: pointer; }
.combo-clear { width: 22px; height: 22px; border-radius: 11px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-faint); flex-shrink: 0; }
.combo-clear:hover { background: var(--surface-3); color: var(--text); }
.combo-pop {
  position: absolute; top: 100%; margin-top: 4px; left: 0; right: 0; z-index: 30;
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  padding: var(--space-1); box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out;
}
.combo-note { padding: 6px var(--space-3); font-size: 12px; color: var(--text-faint); }

.date-field { position: relative; }
.date-toggle { width: 28px; height: 28px; border-radius: 7px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-muted); flex-shrink: 0; }
.date-toggle:hover { background: var(--surface-3); color: var(--text); }
.date-toggle.disabled { opacity: 0.4; cursor: default; }
.calendar-pop {
  position: fixed; z-index: 70; width: 280px; padding: var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-l);
  box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out;
}
.calendar-head { display: flex; align-items: center; gap: var(--space-2); margin-bottom: var(--space-2); }
.calendar-title { text-align: center; font-weight: 600; font-size: 13.5px; color: var(--text); }
.calendar-grid { display: flex; flex-wrap: wrap; }
.calendar-wd, .calendar-day { width: 36px; height: 32px; display: flex; align-items: center; justify-content: center; font-size: 12.5px; }
.calendar-wd { color: var(--text-faint); font-size: 11px; font-weight: 600; }
.calendar-day { border-radius: 8px; cursor: pointer; color: var(--text); }
.calendar-day:hover { background: var(--surface-3); }
.calendar-day.other { color: var(--text-faint); }
.calendar-day.today { border: 1px solid var(--accent); }
.calendar-day.selected { background: var(--accent); color: var(--on-accent); font-weight: 700; }
.calendar-day.blocked { opacity: 0.3; cursor: default; }
.calendar-day.blocked:hover { background: transparent; }
.calendar-foot { display: flex; justify-content: flex-end; margin-top: var(--space-2); }
.calendar-link { font-size: 12.5px; color: var(--accent-soft); cursor: pointer; padding: 4px 6px; border-radius: 6px; }
.calendar-link:hover { background: var(--surface-3); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn parses_turkish_and_iso_dates() {
        assert_eq!(parse_date("07.10.2026"), Some(d(2026, 10, 7)));
        assert_eq!(parse_date("7.1.2026"), Some(d(2026, 1, 7)));
        assert_eq!(parse_date("2026-10-07"), Some(d(2026, 10, 7)));
        assert_eq!(parse_date("31.02.2026"), None);
        assert_eq!(parse_date("abc"), None);
        assert_eq!(display_date("2026-10-07"), "07.10.2026");
        assert_eq!(display_date(""), "");
    }

    #[test]
    fn date_rules_match_web() {
        let today = d(2026, 12, 15);
        assert!(check_date(d(2026, 12, 15), None, today).is_ok());
        assert!(check_date(d(2026, 12, 16), None, today).is_err());
        assert_eq!(check_date(d(2026, 1, 1), Some(d(2026, 2, 1)), today), Err("Bitiş tarihi başlamadan önce olamaz"));
    }

    #[test]
    fn calendar_opens_above_near_window_bottom() {
        assert_eq!(calendar_position(100.0, 200.0, 240.0, 860.0), (100.0, 246.0));
        assert_eq!(calendar_position(100.0, 600.0, 640.0, 860.0), (100.0, 600.0 - CALENDAR_HEIGHT - 6.0));
    }

    #[test]
    fn calendar_starts_on_monday() {
        // 1 Aralık 2026 salı: ızgara 30 Kasım pazartesi ile başlar
        assert_eq!(calendar_start(2026, 12), d(2026, 11, 30));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
    }

    #[test]
    fn combo_filter_is_case_and_i_insensitive() {
        let opts = vec![MenuOption::new("Action", "Aksiyon"), MenuOption::new("Sci-Fi", "Bilim Kurgu")];
        assert_eq!(filter_options(&opts, "BİLİM").len(), 1);
        assert_eq!(filter_options(&opts, "act").len(), 1);
        assert_eq!(filter_options(&opts, "").len(), 2);
    }
}
