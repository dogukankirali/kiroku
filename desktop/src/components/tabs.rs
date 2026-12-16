//! Sekme çubuğu. ←/→ ile sekmeler arasında geçilir.

use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub struct TabItem {
    pub id: String,
    pub label: String,
    pub count: Option<usize>,
}

impl TabItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), count: None }
    }
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }
}

#[component]
pub fn TabBar(tabs: Vec<TabItem>, active: String, on_change: EventHandler<String>, #[props(default, into)] id: Option<String>) -> Element {
    let ids: Vec<String> = tabs.iter().map(|t| t.id.clone()).collect();
    let pos = ids.iter().position(|t| *t == active);
    rsx! {
        div {
            id,
            class: "tabbar",
            role: "tablist",
            tabindex: "0",
            onkeydown: move |e: KeyboardEvent| {
                let next = match (e.key(), pos) {
                    (Key::Named(NamedKey::ArrowRight), Some(p)) => Some((p + 1).min(ids.len() - 1)),
                    (Key::Named(NamedKey::ArrowLeft), Some(p)) => Some(p.saturating_sub(1)),
                    _ => None,
                };
                if let Some(n) = next {
                    e.stop_propagation();
                    on_change.call(ids[n].clone());
                }
            },
            for t in tabs {
                div {
                    key: "{t.id}",
                    id: "tab-{t.id}",
                    role: "tab",
                    aria_selected: if t.id == active { "true" } else { "false" },
                    class: if t.id == active { "tab active" } else { "tab" },
                    onclick: {
                        let id = t.id.clone();
                        move |e: MouseEvent| { e.stop_propagation(); on_change.call(id.clone()) }
                    },
                    span { "{t.label}" }
                    if let Some(n) = t.count {
                        span { class: "chip-count", "{n}" }
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.tabbar { display: flex; gap: var(--space-1); border-bottom: 1px solid var(--hairline); flex-shrink: 0; }
.tabbar:focus { outline: none; }
.tabbar:focus .tab.active { color: var(--accent-soft); }
.tab {
  height: 38px; display: flex; align-items: center; gap: 6px; padding: 0 var(--space-3); cursor: pointer; white-space: nowrap;
  color: var(--text-muted); font-size: 13.5px; font-weight: 500; border-bottom: 2px solid transparent; margin-bottom: -1px;
}
.tab:hover { color: var(--text); }
.tab.active { color: var(--text); border-bottom-color: var(--accent); }
"#;
