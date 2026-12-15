//! Modal pencereler ve onay iletişim kutusu.
//!
//! Açıldığında odak modala geçer (Esc onu kapatır), kapanınca kabuğa geri döner. Arka plan
//! karartmasına tıklamak kapatır; modal içindeki tıklamalar arka plana ulaşmaz.

use dioxus::prelude::*;

use super::button::IconButton;
use super::button::{Button, ButtonVariant};
use super::icon::IconName;
use crate::state::ui::use_ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModalSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// Bir `Modal`ın içinde olunduğunu bildirir. Pencerenin açılış animasyonundaki `transform`, sabit
/// konumlu torunların kapsayıcısı olduğundan oradaki açılır menüler `position: absolute` kalır.
#[derive(Clone, Copy, PartialEq)]
pub struct InModal(pub bool);

#[component]
pub fn Modal(
    #[props(into)] title: String,
    on_close: EventHandler<()>,
    #[props(default)] size: ModalSize,
    #[props(default, into)] id: Option<String>,
    children: Element,
    #[props(default)] footer: Option<Element>,
) -> Element {
    let ui = use_ui();
    use_drop(move || ui.focus_shell());
    // İçerideki açılır menüler bunu görüp mutlak konuma döner (bkz. `Dropdown`)
    use_context_provider(|| InModal(true));
    let size_class = match size {
        ModalSize::Small => "modal small",
        ModalSize::Medium => "modal",
        ModalSize::Large => "modal large",
    };
    rsx! {
        div { class: "overlay", onclick: move |_| on_close.call(()),
            div {
                id,
                class: "{size_class}",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{title}",
                tabindex: "-1",
                onmounted: move |e: MountedEvent| {
                    let el = e.data();
                    spawn(async move { let _ = el.set_focus(true).await; });
                },
                onclick: move |e: MouseEvent| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Named(NamedKey::Escape) {
                        e.stop_propagation();
                        on_close.call(());
                    }
                },
                div { class: "modal-header",
                    div { class: "t-title grow ellipsis", "{title}" }
                    IconButton { icon: IconName::Close, label: "Kapat", onclick: move |_| on_close.call(()) }
                }
                div { class: "modal-content", {children} }
                if let Some(footer) = footer {
                    div { class: "modal-footer", {footer} }
                }
            }
        }
    }
}

/// Geri alınamayan işlemler (silme gibi) için onay. Enter onaylar, Esc vazgeçer.
#[component]
pub fn ConfirmationDialog(
    #[props(into)] title: String,
    #[props(into)] message: String,
    #[props(default = "Onayla".to_string(), into)] confirm_label: String,
    #[props(default)] destructive: bool,
    #[props(default)] busy: bool,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let ui = use_ui();
    use_drop(move || ui.focus_shell());
    rsx! {
        div { class: "overlay", onclick: move |_| if !busy { on_cancel.call(()) },
            div {
                class: "modal small",
                id: "confirm-dialog",
                role: "alertdialog",
                aria_modal: "true",
                aria_label: "{title}",
                tabindex: "-1",
                onmounted: move |e: MountedEvent| {
                    let el = e.data();
                    spawn(async move { let _ = el.set_focus(true).await; });
                },
                onclick: move |e: MouseEvent| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    match e.key() {
                        Key::Named(NamedKey::Escape) if !busy => { e.stop_propagation(); on_cancel.call(()) }
                        Key::Named(NamedKey::Enter) if !busy => { e.stop_propagation(); on_confirm.call(()) }
                        _ => {}
                    }
                },
                div { class: "modal-header", div { class: "t-title", "{title}" } }
                div { class: "modal-content muted", "{message}" }
                div { class: "modal-footer",
                    Button { label: "Vazgeç", variant: ButtonVariant::Ghost, disabled: busy, id: "confirm-cancel", onclick: move |_| on_cancel.call(()) }
                    Button {
                        label: confirm_label,
                        variant: if destructive { ButtonVariant::Danger } else { ButtonVariant::Primary },
                        loading: busy,
                        id: "confirm-ok",
                        onclick: move |_| on_confirm.call(()),
                    }
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.overlay {
  position: fixed; left: 0; top: 0; width: 100vw; height: 100vh; z-index: 50;
  background: var(--scrim); display: flex; align-items: center; justify-content: center;
  animation: k-fade-in var(--motion-fast) ease-out;
}
.modal {
  width: 640px; max-width: 92vw; max-height: 88vh; display: flex; flex-direction: column;
  background: var(--surface-1); border: 1px solid var(--hairline); border-radius: var(--radius-l);
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55); animation: k-rise-in var(--motion-base) ease-out;
}
.modal:focus { outline: none; }
.modal.small { width: 440px; }
.modal.large { width: 880px; }
.modal-header { position: relative; z-index: 1; display: flex; align-items: center; gap: var(--space-3); padding: var(--space-4) var(--space-4) var(--space-2) var(--space-5); }
.modal-content { padding: var(--space-2) var(--space-5) var(--space-4); overflow-y: auto; min-height: 0; line-height: 1.5; }
.modal-footer { position: relative; z-index: 1; display: flex; justify-content: flex-end; gap: var(--space-2); padding: var(--space-3) var(--space-5) var(--space-5); }
"#;
