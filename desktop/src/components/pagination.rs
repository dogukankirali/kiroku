//! Sayfalama (sunucu tarafı sayfalı listeler için; web'deki `?page=` ile aynı mantık).

use dioxus::prelude::*;

use super::button::IconButton;
use super::icon::IconName;
use crate::utils::list::page_buttons;

#[component]
pub fn Pagination(
    page: usize,
    total_pages: usize,
    on_change: EventHandler<usize>,
    #[props(default)] disabled: bool,
    /// İlk/son sayfa düğmeleri (web tablosundaki `showFirstButton`/`showLastButton`)
    #[props(default)]
    first_last: bool,
) -> Element {
    if total_pages <= 1 {
        return rsx! {};
    }
    let page = page.clamp(1, total_pages);
    rsx! {
        nav { class: "pagination", aria_label: "Sayfalar",
            if first_last {
                IconButton { icon: IconName::ChevronsLeft, label: "İlk sayfa", disabled: disabled || page == 1, id: "page-first", onclick: move |_| on_change.call(1) }
            }
            IconButton { icon: IconName::ChevronLeft, label: "Önceki sayfa", disabled: disabled || page == 1, id: "page-prev", onclick: move |_| on_change.call(page - 1) }
            for (n, b) in page_buttons(page, total_pages).into_iter().enumerate() {
                match b {
                    Some(p) => rsx! {
                        div {
                            key: "p{p}",
                            id: "page-{p}",
                            role: "button",
                            aria_current: if p == page { "page" } else { "false" },
                            class: if p == page { "page-button current" } else { "page-button" },
                            onclick: move |e: MouseEvent| { e.stop_propagation(); if !disabled { on_change.call(p) } },
                            "{p}"
                        }
                    },
                    None => rsx! { span { key: "gap{n}", class: "page-gap", "…" } },
                }
            }
            IconButton { icon: IconName::ChevronRight, label: "Sonraki sayfa", disabled: disabled || page == total_pages, id: "page-next", onclick: move |_| on_change.call(page + 1) }
            if first_last {
                IconButton { icon: IconName::ChevronsRight, label: "Son sayfa", disabled: disabled || page == total_pages, id: "page-last", onclick: move |_| on_change.call(total_pages) }
            }
        }
    }
}

pub const CSS: &str = r#"
.pagination { display: flex; align-items: center; gap: var(--space-1); justify-content: center; padding: var(--space-4) 0; }
.page-button {
  min-width: 34px; height: 34px; padding: 0 var(--space-2); border-radius: var(--radius-s); display: flex; align-items: center; justify-content: center;
  color: var(--text-muted); cursor: pointer; font-size: 13px; font-weight: 500;
}
.page-button:hover { background: var(--surface-2); color: var(--text); }
.page-button.current { background: var(--accent-wash); color: var(--accent-soft); font-weight: 650; }
.page-gap { color: var(--text-faint); width: 24px; text-align: center; }
"#;
