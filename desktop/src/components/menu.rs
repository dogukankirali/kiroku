//! Açılır menü (Dropdown) ve sağ tık menüsü (ContextMenu).
//!
//! İkisi de yerel denetim yerine kendi çizimimiz: görünüm, klavye (↑/↓, Enter, Esc) ve
//! dışarı tıklayınca kapanma tamamen bizim kontrolümüzde. Menü açılınca odak menüye geçer,
//! kapanınca kabuğa döner.

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::state::ui::use_ui;

#[derive(Clone, PartialEq, Debug)]
pub struct MenuOption {
    pub value: String,
    pub label: String,
}

impl MenuOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

/// Klavyeyle menüde gezinme: vurgulanan sıradan `delta` kadar ilerler (uçlarda durur)
pub fn step_highlight(current: Option<usize>, delta: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        None if delta < 0 => len - 1,
        None => 0,
        Some(i) => (i as isize + delta).clamp(0, len as isize - 1) as usize,
    })
}

const MENU_ITEM_H: f64 = 34.0;

/// Sabit konumlu açılır menünün yeri: tetikleyicinin altında (sığmazsa üstünde), sola ya da sağa
/// hizalı. En fazla 8 öğe yüksekliği varsayılır; daha uzun menü kendi içinde kayar.
#[allow(clippy::too_many_arguments)]
pub fn dropdown_menu_style(
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    align_end: bool,
    items: usize,
    window_w: f64,
    window_h: f64,
) -> String {
    let h = (items.min(8) as f64) * MENU_ITEM_H + 10.0;
    let y = if bottom + 6.0 + h > window_h - 8.0 && top - 6.0 - h > 8.0 { top - 6.0 - h } else { bottom + 6.0 };
    let min_w = (right - left).max(220.0);
    if align_end {
        format!("top: {y}px; right: {}px; min-width: {min_w}px;", (window_w - right).max(8.0))
    } else {
        format!("top: {y}px; left: {}px; min-width: {min_w}px;", left.max(8.0))
    }
}

#[component]
pub fn Dropdown(
    #[props(into)] label: String,
    value: String,
    options: Vec<MenuOption>,
    on_change: EventHandler<String>,
    #[props(default)] icon: Option<IconName>,
    #[props(default, into)] id: Option<String>,
    #[props(default)] disabled: bool,
    /// Menü tetikleyicinin sağ kenarına hizalansın (sağ taraftaki açılır menüler için)
    #[props(default)]
    align_end: bool,
) -> Element {
    let mut open = use_signal(|| false);
    let mut highlight = use_signal(|| None::<usize>);
    // Menü `position: fixed`: Blitz isabet testinde sabit tıklama yakalayıcı, z-index'i daha düşük
    // olsa da mutlak konumlu kardeş menünün önüne geçiyordu (RENDERER_EVALUATION L16). Konum
    // tetikleyicinin ekran dikdörtgeninden hesaplanır.
    let mut trigger_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut menu_style = use_signal(String::new);
    let ui = use_ui();
    let window = try_use_context::<Signal<crate::state::prefs::LocalPrefs>>().map(|p| {
        let p = p.peek();
        (p.window_width, p.window_height)
    });
    let (window_w, window_h) = window.unwrap_or((1360.0, 860.0));
    let n_items = options.len();
    let in_modal = try_use_context::<crate::components::overlay::InModal>().is_some_and(|m| m.0);
    let open_menu = move |_: ()| {
        let el = trigger_el.peek().clone();
        spawn(async move {
            if in_modal {
                menu_style.set(String::new());
            } else if let Some(el) = el
                && let Ok(r) = el.get_client_rect().await
            {
                menu_style.set(dropdown_menu_style(r.min_x(), r.max_x(), r.min_y(), r.max_y(), align_end, n_items, window_w, window_h));
            }
            open.set(true);
        });
    };
    let current_label = options.iter().find(|o| o.value == value).map(|o| o.label.clone()).unwrap_or_else(|| label.clone());
    let base_id = id.clone().unwrap_or_else(|| "dropdown".to_string());
    let len = options.len();
    let selected_index = options.iter().position(|o| o.value == value);

    let mut close = move || {
        open.set(false);
        ui.focus_shell();
    };
    let opts = options.clone();
    let choose = use_callback(move |i: usize| {
        if let Some(o) = opts.get(i) {
            on_change.call(o.value.clone());
        }
        open.set(false);
        ui.focus_shell();
    });

    rsx! {
        div { class: "dropdown",
            div {
                id: "{base_id}-trigger",
                class: format!("dropdown-trigger{}{}", if open() { " open" } else { "" }, if disabled { " disabled" } else { "" }),
                onmounted: move |e: MountedEvent| trigger_el.set(Some(e.data())),
                role: "combobox",
                aria_expanded: if open() { "true" } else { "false" },
                aria_label: "{label}",
                tabindex: if disabled { "-1" } else { "0" },
                onclick: move |e: MouseEvent| {
                    e.stop_propagation();
                    if !disabled {
                        highlight.set(selected_index);
                        if open() { open.set(false) } else { open_menu(()) }
                    }
                },
                onkeydown: move |e: KeyboardEvent| {
                    if disabled { return; }
                    if matches!(e.key(), Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::Enter)) || matches!(e.key(), Key::Character(ref c) if c == " ") {
                        e.prevent_default();
                        e.stop_propagation();
                        highlight.set(selected_index.or(Some(0)));
                        open_menu(());
                    }
                },
                if let Some(icon) = icon {
                    Icon { name: icon, class: "icon-s".to_string() }
                }
                span { class: "ellipsis", "{current_label}" }
                Icon { name: IconName::ChevronDown, class: "icon-s faint".to_string() }
            }
            if open() {
                div { class: "click-catcher", onclick: move |e: MouseEvent| { e.stop_propagation(); close() } }
                div {
                    class: match (in_modal, align_end) {
                        (false, _) => "dropdown-menu",
                        (true, false) => "dropdown-menu in-modal",
                        (true, true) => "dropdown-menu in-modal end",
                    },
                    id: "{base_id}-menu",
                    style: "{menu_style}",
                    role: "listbox",
                    tabindex: "-1",
                    onmounted: move |e: MountedEvent| {
                        let el = e.data();
                        spawn(async move { let _ = el.set_focus(true).await; });
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        e.stop_propagation();
                        match e.key() {
                            Key::Named(NamedKey::ArrowDown) => { e.prevent_default(); highlight.set(step_highlight(highlight(), 1, len)) }
                            Key::Named(NamedKey::ArrowUp) => { e.prevent_default(); highlight.set(step_highlight(highlight(), -1, len)) }
                            Key::Named(NamedKey::Enter) => { if let Some(i) = highlight() { choose(i) } }
                            Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Tab) => close(),
                            _ => {}
                        }
                    },
                    for (i, o) in options.iter().enumerate() {
                        div {
                            key: "{o.value}",
                            id: "{base_id}-opt-{o.value}",
                            role: "option",
                            aria_selected: if o.value == value { "true" } else { "false" },
                            class: format!(
                                "menu-item{}{}",
                                if o.value == value { " selected" } else { "" },
                                if highlight() == Some(i) { " highlighted" } else { "" }
                            ),
                            onmouseenter: move |_| highlight.set(Some(i)),
                            onclick: move |e: MouseEvent| { e.stop_propagation(); choose(i) },
                            span { class: "grow ellipsis", "{o.label}" }
                            if o.value == value {
                                Icon { name: IconName::Check, class: "icon-s".to_string() }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ContextItem {
    pub id: &'static str,
    pub label: String,
    pub icon: Option<IconName>,
    pub danger: bool,
    pub disabled: bool,
    /// Bu öğeden önce ayraç çiz
    pub separated: bool,
}

impl ContextItem {
    pub fn new(id: &'static str, label: impl Into<String>) -> Self {
        Self { id, label: label.into(), icon: None, danger: false, disabled: false, separated: false }
    }
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn separated(mut self) -> Self {
        self.separated = true;
        self
    }
}

pub const CONTEXT_MENU_WIDTH: f64 = 232.0;
const CONTEXT_ITEM_HEIGHT: f64 = 34.0;

/// Menüyü pencere içinde tutar: sağa/alta sığmıyorsa imlecin soluna/üstüne açılır.
pub fn clamp_menu_position(x: f64, y: f64, items: usize, viewport: (f64, f64)) -> (f64, f64) {
    let height = items as f64 * CONTEXT_ITEM_HEIGHT + 10.0;
    let nx = if x + CONTEXT_MENU_WIDTH > viewport.0 - 4.0 { (x - CONTEXT_MENU_WIDTH).max(4.0) } else { x };
    let ny = if y + height > viewport.1 - 4.0 { (y - height).max(4.0) } else { y };
    (nx, ny)
}

#[component]
pub fn ContextMenu(
    x: f64,
    y: f64,
    items: Vec<ContextItem>,
    on_action: EventHandler<&'static str>,
    on_dismiss: EventHandler<()>,
    /// Pencerenin içerik boyutu (taşmayı önlemek için)
    #[props(default = (1360.0, 860.0))]
    viewport: (f64, f64),
) -> Element {
    let ui = use_ui();
    use_drop(move || ui.focus_shell());
    let mut highlight = use_signal(|| None::<usize>);
    let (left, top) = clamp_menu_position(x, y, items.len(), viewport);
    let enabled: Vec<usize> = items.iter().enumerate().filter(|(_, i)| !i.disabled).map(|(n, _)| n).collect();
    let actions: Vec<&'static str> = items.iter().map(|i| i.id).collect();
    rsx! {
        div {
            class: "click-catcher",
            id: "context-catcher",
            onclick: move |_| on_dismiss.call(()),
            oncontextmenu: move |e: MouseEvent| { e.prevent_default(); on_dismiss.call(()) },
        }
        div {
            class: "context-menu",
            id: "context-menu",
            role: "menu",
            tabindex: "-1",
            left: "{left}px",
            top: "{top}px",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                spawn(async move { let _ = el.set_focus(true).await; });
            },
            onkeydown: move |e: KeyboardEvent| {
                e.stop_propagation();
                let pos = highlight().and_then(|h| enabled.iter().position(|&n| n == h));
                match e.key() {
                    Key::Named(NamedKey::ArrowDown) => highlight.set(step_highlight(pos, 1, enabled.len()).map(|p| enabled[p])),
                    Key::Named(NamedKey::ArrowUp) => highlight.set(step_highlight(pos, -1, enabled.len()).map(|p| enabled[p])),
                    Key::Named(NamedKey::Enter) => if let Some(h) = highlight() { on_action.call(actions[h]) },
                    Key::Named(NamedKey::Escape) => on_dismiss.call(()),
                    _ => {}
                }
            },
            for (n, item) in items.into_iter().enumerate() {
                div { key: "{item.id}", class: "menu-group",
                if item.separated {
                    div { class: "menu-sep" }
                }
                div {
                    id: "ctx-{item.id}",
                    role: "menuitem",
                    aria_disabled: if item.disabled { "true" } else { "false" },
                    class: format!(
                        "menu-item{}{}{}",
                        if item.danger { " danger" } else { "" },
                        if item.disabled { " disabled" } else { "" },
                        if highlight() == Some(n) { " highlighted" } else { "" }
                    ),
                    onmouseenter: move |_| if !item.disabled { highlight.set(Some(n)) },
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        if !item.disabled { on_action.call(item.id) }
                    },
                    if let Some(icon) = item.icon {
                        Icon { name: icon, class: "icon-s".to_string() }
                    }
                    span { class: "grow ellipsis", "{item.label}" }
                }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.dropdown { position: relative; flex-shrink: 0; }
.dropdown-trigger {
  white-space: nowrap; height: 38px; display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  color: var(--text-muted); cursor: pointer; font-size: 13px; max-width: 260px;
}
.dropdown-trigger:hover { color: var(--text); border-color: var(--text-faint); }
.dropdown-trigger:focus { outline: 2px solid var(--accent); outline-offset: 1px; }
.dropdown-trigger.open { border-color: var(--accent); color: var(--text); }
.dropdown-trigger.disabled { opacity: 0.5; cursor: default; }
.dropdown-menu {
  position: fixed; min-width: 220px; max-height: 300px; overflow-y: auto; z-index: 30;
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  padding: var(--space-1); box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out;
}
.dropdown-menu.in-modal { position: absolute; top: 44px; left: 0; }
.dropdown-menu.in-modal.end { left: auto; right: 0; }
.dropdown-menu:focus, .context-menu:focus { outline: none; }
.menu-item {
  height: 34px; display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-3);
  border-radius: var(--radius-s); color: var(--text-muted); cursor: pointer; font-size: 13px; white-space: nowrap;
}
.menu-item.highlighted { background: var(--surface-3); color: var(--text); }
.menu-item.selected { color: var(--accent-soft); }
.menu-item.danger { color: var(--danger); }
.menu-item.disabled { opacity: 0.4; cursor: default; }
.menu-sep { height: 1px; background: var(--hairline); margin: var(--space-1) var(--space-2); }
.context-menu {
  position: fixed; z-index: 60; width: 232px; padding: var(--space-1);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-fast) ease-out;
}
.click-catcher { position: fixed; left: 0; top: 0; width: 100vw; height: 100vh; z-index: 25; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_menu_opens_below_or_flips_up() {
        // Altında yer var: tetikleyicinin 6 px altında, sola hizalı, en az 220 px
        assert_eq!(dropdown_menu_style(500.0, 600.0, 140.0, 178.0, false, 5, 1360.0, 860.0), "top: 184px; left: 500px; min-width: 220px;");
        // Sağa hizalı: pencerenin sağ kenarından uzaklık
        assert!(dropdown_menu_style(900.0, 1000.0, 86.0, 124.0, true, 7, 1360.0, 860.0).contains("right: 360px;"));
        // Pencerenin dibinde: üste açılır (8 öğe × 34 + 10 = 282)
        assert!(dropdown_menu_style(100.0, 300.0, 780.0, 818.0, false, 12, 1360.0, 860.0).starts_with("top: 492px;"));
    }

    #[test]
    fn highlight_steps_and_clamps() {
        assert_eq!(step_highlight(None, 1, 3), Some(0));
        assert_eq!(step_highlight(None, -1, 3), Some(2));
        assert_eq!(step_highlight(Some(2), 1, 3), Some(2));
        assert_eq!(step_highlight(Some(0), -1, 3), Some(0));
        assert_eq!(step_highlight(Some(1), 1, 0), None);
    }

    #[test]
    fn context_menu_flips_near_edges() {
        assert_eq!(clamp_menu_position(100.0, 100.0, 4, (1360.0, 860.0)), (100.0, 100.0));
        let (x, y) = clamp_menu_position(1300.0, 820.0, 4, (1360.0, 860.0));
        assert!(x + CONTEXT_MENU_WIDTH <= 1360.0 && y < 820.0);
    }
}
