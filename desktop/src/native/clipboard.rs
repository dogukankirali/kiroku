//! Panoya metin yazma. Dioxus Native kök bağlamda Blitz'in `ShellProvider`'ını verir; o da
//! winit'in sistem panosunu kullanır (Windows'ta Win32 panosu). Headless testte bağlam yoktur.

use std::sync::Arc;

use blitz_traits::shell::ShellProvider;
use dioxus::prelude::*;

/// Başarılıysa `true`
pub fn copy_text(text: &str) -> bool {
    match try_consume_context::<Arc<dyn ShellProvider>>() {
        Some(shell) => shell.set_clipboard_text(text.to_string()).is_ok(),
        None => false,
    }
}
