//! Kabuk düzeyindeki arayüz durumu: bildirimler, odak ve gezinme.
//!
//! Bileşenler bunlara `use_ui()` / `use_nav()` ile ulaşır; değerler `Copy` sinyal tutamaçlarıdır.

use std::rc::Rc;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use crate::router::{History, Route};
use crate::utils::time::sleep_ms;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
}

/// Aynı anda en fazla bu kadar bildirim gösterilir (eskiler düşer)
pub const MAX_TOASTS: usize = 3;
pub const TOAST_MS: u64 = 3200;
pub const ERROR_TOAST_MS: u64 = 6000;

#[derive(Clone, Copy)]
pub struct Ui {
    pub toasts: Signal<Vec<Toast>>,
    next_toast: Signal<u64>,
    shell: Signal<Option<Rc<MountedData>>>,
    /// Sayfanın ana odak öğesi (ör. kart ızgarası); varsa odak kabuk yerine buraya döner
    content: Signal<Option<Rc<MountedData>>>,
    search: Signal<Option<Rc<MountedData>>>,
    /// Bir metin girdisi odaktayken yön tuşları ve tek tuş kısayolları kabuğa gitmez
    pub text_input_focused: Signal<bool>,
    /// Üst çubuktaki arama metni; her sayfa kendi listesine uygular
    pub search_query: Signal<String>,
    /// Anime sayfasına uygulanan arama (web `/anime?q=`): Enter ya da "Tüm sonuçları göster"
    pub anime_query: Signal<String>,
    /// Aramadan seçilen anime; Anime sayfası ayrıntısını açar (web `/anime/detail?id=`)
    pub open_anime: Signal<Option<i64>>,
    /// Watchlist'teki "İzledim, tamamla": Anime sayfası düzenleyiciyi bu kayıtla açar
    /// (web `/anime?id=&edit=true&fromWatchList=true`)
    pub complete_from_watchlist: Signal<Option<i64>>,
    /// Pencere her odak kazandığında artar; listeler sessizce yenilenir (web `focus` olayı)
    pub window_focus: Signal<u64>,
    /// Komut paleti açık mı (Ctrl+K, web `CommandPalette`)
    pub palette_open: Signal<bool>,
    /// Paletten "Yeni anime ekle": Anime sayfası ekleme penceresini açar (web `/anime?new=1`)
    pub create_anime: Signal<bool>,
}

impl Ui {
    /// Sinyaller kök kapsamda oluşturulur: zamanlayıcılar (`spawn_forever`) da kökte çalışır ve
    /// değerler uygulama boyunca yaşar.
    pub fn new() -> Self {
        let root = ScopeId::ROOT;
        Self {
            toasts: Signal::new_in_scope(Vec::new(), root),
            next_toast: Signal::new_in_scope(1, root),
            shell: Signal::new_in_scope(None, root),
            content: Signal::new_in_scope(None, root),
            search: Signal::new_in_scope(None, root),
            text_input_focused: Signal::new_in_scope(false, root),
            search_query: Signal::new_in_scope(String::new(), root),
            anime_query: Signal::new_in_scope(String::new(), root),
            open_anime: Signal::new_in_scope(None, root),
            complete_from_watchlist: Signal::new_in_scope(None, root),
            window_focus: Signal::new_in_scope(0, root),
            palette_open: Signal::new_in_scope(false, root),
            create_anime: Signal::new_in_scope(false, root),
        }
    }

    pub fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        let text = text.into();
        match kind {
            ToastKind::Error => tracing::warn!(toast = %text, "hata bildirimi"),
            _ => tracing::debug!(toast = %text, "bildirim"),
        }
        let mut toasts = self.toasts;
        {
            let mut list = toasts.write();
            list.push(Toast { id, kind, text });
            let overflow = list.len().saturating_sub(MAX_TOASTS);
            list.drain(..overflow);
        }
        let ms = if kind == ToastKind::Error { ERROR_TOAST_MS } else { TOAST_MS };
        spawn_forever(async move {
            sleep_ms(ms).await;
            toasts.write().retain(|t| t.id != id);
        });
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.toast(ToastKind::Info, text)
    }

    pub fn success(&mut self, text: impl Into<String>) {
        self.toast(ToastKind::Success, text)
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.toast(ToastKind::Error, text)
    }

    pub fn dismiss(&mut self, id: u64) {
        self.toasts.write().retain(|t| t.id != id);
    }

    pub fn register_shell(&mut self, el: Rc<MountedData>) {
        self.shell.set(Some(el));
    }

    pub fn register_content(&mut self, el: Option<Rc<MountedData>>) {
        self.content.set(el);
    }

    pub fn register_search(&mut self, el: Rc<MountedData>) {
        self.search.set(Some(el));
    }

    /// Odak hiçbir öğede değilken klavye olayları kök `<html>`'e gider ve kabuğun kısayolları
    /// çalışmaz. Kapanan modal/menüler ve boş alana tıklamalar odağı kabuğa geri verir.
    ///
    /// Not: Blitz 0.3 programla verilen odakta `focus`/`blur` olayı üretmiyor; bu yüzden metin
    /// girdisi bayrağı burada elle güncellenir.
    pub fn focus_shell(&self) {
        let mut flag = self.text_input_focused;
        if *flag.peek() {
            flag.set(false);
        }
        let target = self.content.peek().clone().or_else(|| self.shell.peek().clone());
        if let Some(el) = target {
            // Kapanan bileşenin kapsamı yok olurken de çağrılabilir: kök kapsamda çalıştır
            spawn_forever(async move {
                let _ = el.set_focus(true).await;
            });
        }
    }

    pub fn focus_search(&self) {
        if let Some(el) = self.search.peek().clone() {
            let mut flag = self.text_input_focused;
            flag.set(true);
            spawn(async move {
                let _ = el.set_focus(true).await;
            });
        }
    }
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

pub fn use_ui() -> Ui {
    use_context::<Ui>()
}

/// Gezinme tutamacı
#[derive(Clone, Copy, PartialEq)]
pub struct Nav {
    pub history: Signal<History>,
}

impl Nav {
    pub fn current(&self) -> Route {
        self.history.read().current()
    }

    pub fn go(&mut self, route: Route) {
        if self.history.peek().current() != route {
            tracing::debug!(?route, "gezinme");
            self.history.write().push(route);
        }
    }

    pub fn back(&mut self) -> bool {
        self.history.write().back()
    }

    pub fn forward(&mut self) -> bool {
        self.history.write().forward()
    }
}

pub fn use_nav() -> Nav {
    use_context::<Nav>()
}
