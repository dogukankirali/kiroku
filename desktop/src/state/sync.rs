//! Tüm animeleri AniList ile senkronize etme (yönetici; web `Headers.tsx` +
//! `AnimeServices.syncAnimeDataStream` + `SyncProgressIndicator`).
//!
//! Sıra web ile aynı: serisi atanmamış animeler (8'li gruplar, her grup tek AniList isteği)
//! → kapak yükseltme (50'li) → İngilizce adlar (50'li); gruplar arasında 2 sn beklenir, AniList
//! hız sınırında söylenen süre kadar beklenip aynı grup yeniden denenir.
//!
//! İş kök kapsamda çalışır: Anime sayfasından ayrılınca durmaz, ilerleme kartı her sayfada görünür.

use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use crate::anilist::{self, AniListError};
use crate::api::sync::{CoverItem, EnglishItem, SyncItem};
use crate::state::session::Auth;
use crate::state::ui::Ui;
use crate::utils::time::sleep_ms;

pub const SYNC_DELAY_MS: u64 = 2000;
/// Bitince kart bu kadar sonra kapanır (web: 3 sn)
pub const HIDE_AFTER_MS: u64 = 3000;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SyncStatus {
    pub visible: bool,
    pub running: bool,
    pub progress: f64,
    pub message: String,
    pub updated: i64,
    pub failed: i64,
    pub total: usize,
    pub completed: usize,
}

#[derive(Clone, Copy)]
pub struct SyncRun {
    pub status: Signal<SyncStatus>,
    /// Her başlatma/durdurma artırır; eski iş sürümü değişince kendiliğinden biter
    generation: Signal<u64>,
    /// Bitince artar: Anime sayfası listeyi yeniden alır
    pub finished: Signal<u64>,
}

impl SyncRun {
    pub fn new() -> Self {
        let root = ScopeId::ROOT;
        Self {
            status: Signal::new_in_scope(SyncStatus::default(), root),
            generation: Signal::new_in_scope(0, root),
            finished: Signal::new_in_scope(0, root),
        }
    }

    pub fn running(&self) -> bool {
        self.status.read().running
    }

    pub fn hide(&self) {
        let mut s = self.status;
        s.write().visible = false;
    }

    /// Kullanıcı durdurdu (web `handleStopSync`)
    pub fn stop(&self, mut ui: Ui) {
        let mut generation = self.generation;
        let g = *generation.peek() + 1;
        generation.set(g);
        let mut status = self.status;
        {
            let mut s = status.write();
            s.running = false;
            s.message = "Senkronizasyon durduruldu".into();
        }
        ui.error("Senkronizasyon durduruldu");
        spawn_forever(async move {
            sleep_ms(HIDE_AFTER_MS).await;
            if *generation.peek() == g {
                status.write().visible = false;
            }
        });
    }

    pub fn start(&self, auth: Auth, ui: Ui) {
        let mut generation = self.generation;
        let g = *generation.peek() + 1;
        generation.set(g);
        let mut status = self.status;
        status.set(SyncStatus { visible: true, running: true, message: "Senkronizasyon başlıyor…".into(), ..Default::default() });
        let mut finished = self.finished;
        spawn_forever(async move {
            let alive = move || *generation.peek() == g;
            let result = run(&auth, status, alive).await;
            if !alive() {
                return;
            }
            let mut ui = ui;
            match result {
                Ok(()) => {
                    let (u, f) = {
                        let mut s = status.write();
                        s.running = false;
                        s.progress = 100.0;
                        if s.total > 0 {
                            s.message = "Senkronizasyon tamamlandı".into();
                        }
                        (s.updated, s.failed)
                    };
                    ui.success(format!("Senkronizasyon tamamlandı: {u} güncellendi, {f} başarısız"));
                    let n = *finished.peek() + 1;
                    finished.set(n);
                    sleep_ms(HIDE_AFTER_MS).await;
                    if alive() {
                        status.write().visible = false;
                    }
                }
                Err(msg) => {
                    {
                        let mut s = status.write();
                        s.running = false;
                        s.visible = false;
                    }
                    ui.error(format!("Senkronizasyon hatası: {msg}"));
                }
            }
        });
    }
}

impl Default for SyncRun {
    fn default() -> Self {
        Self::new()
    }
}

/// Bekler; iş durdurulduysa `false`
async fn wait(ms: u64, alive: &impl Fn() -> bool) -> bool {
    let mut left = ms;
    while left > 0 {
        if !alive() {
            return false;
        }
        let step = left.min(100);
        sleep_ms(step).await;
        left -= step;
    }
    alive()
}

fn progress(s: &mut SyncStatus) {
    s.progress = if s.total > 0 { s.completed as f64 / s.total as f64 * 100.0 } else { 100.0 };
}

async fn run(auth: &Auth, mut status: Signal<SyncStatus>, alive: impl Fn() -> bool) -> Result<(), String> {
    let api = &auth.api;
    let err = |e: crate::error::AppError| {
        auth.handle_error(&e);
        e.user_message()
    };
    let (pending, covers, english) =
        (api.sync_pending().await.map_err(err)?, api.covers_pending().await.map_err(err)?, api.english_pending().await.map_err(err)?);
    let items = pending.items;
    let batch = pending.batch_size.max(1);
    let cover_items = covers.items;
    let cover_batch = covers.batch_size.max(1);
    let english_items = english.items;
    let english_batch = english.batch_size.max(1);
    let total = items.len() + cover_items.len() + english_items.len();
    status.write().total = total;
    if total == 0 {
        let mut s = status.write();
        s.progress = 100.0;
        s.message = "Güncellenecek anime yok".into();
        return Ok(());
    }

    // 1) Serisi atanmamış animeler: adla AniList araması, Worker en iyi eşleşmeyi yazar
    let mut i = 0;
    while i < items.len() {
        if !alive() {
            return Ok(());
        }
        let chunk = &items[i..(i + batch).min(items.len())];
        let names: Vec<String> = chunk.iter().map(|b| b.name.clone()).collect();
        let media = match anilist::search_for_sync(&names).await {
            Ok(m) => m,
            Err(AniListError::RateLimited(secs)) => {
                status.write().message = format!("AniList hız sınırı, {secs} sn bekleniyor...");
                if !wait(secs * 1000, &alive).await {
                    return Ok(());
                }
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let body: Vec<SyncItem> = chunk.iter().zip(media).map(|(b, m)| SyncItem { id: b.id, media: m }).collect();
        let res = api.sync_batch(body, false).await.map_err(err)?;
        i += chunk.len();
        {
            let mut s = status.write();
            s.updated += res.updated;
            s.failed += res.failed;
            s.completed = i.min(items.len());
            s.message = res.messages.last().cloned().unwrap_or_else(|| format!("{}/{} işlendi", s.completed, items.len()));
            progress(&mut s);
        }
        if (i < items.len() || !cover_items.is_empty()) && !wait(SYNC_DELAY_MS, &alive).await {
            return Ok(());
        }
    }

    // 2) Kapakları AniList'in en büyük sürümüyle değiştir (MAL id ile birebir)
    let mut i = 0;
    while i < cover_items.len() {
        if !alive() {
            return Ok(());
        }
        let chunk = &cover_items[i..(i + cover_batch).min(cover_items.len())];
        let ids: Vec<i64> = chunk.iter().filter_map(|b| b.id_mal).collect();
        let found = if ids.is_empty() {
            Default::default()
        } else {
            match anilist::covers_by_mal_ids(&ids).await {
                Ok(f) => f,
                Err(AniListError::RateLimited(secs)) => {
                    status.write().message = format!("AniList hız sınırı, {secs} sn bekleniyor...");
                    if !wait(secs * 1000, &alive).await {
                        return Ok(());
                    }
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        let body: Vec<CoverItem> =
            chunk.iter().map(|b| CoverItem { id: b.id, url: b.id_mal.and_then(|m| found.get(&m).cloned()) }).collect();
        let res = api.covers_batch(body).await.map_err(err)?;
        i += chunk.len();
        {
            let mut s = status.write();
            s.updated += res.updated;
            s.completed = items.len() + i.min(cover_items.len());
            s.message = format!("Kapaklar yükseltiliyor: {}/{}", i.min(cover_items.len()), cover_items.len());
            progress(&mut s);
        }
        if (i < cover_items.len() || !english_items.is_empty()) && !wait(SYNC_DELAY_MS, &alive).await {
            return Ok(());
        }
    }

    // 3) İngilizce adlar; bulunamayanlar "" olarak işaretlenir
    let mut i = 0;
    while i < english_items.len() {
        if !alive() {
            return Ok(());
        }
        let chunk = &english_items[i..(i + english_batch).min(english_items.len())];
        let ids: Vec<i64> = chunk.iter().filter_map(|b| b.id_mal).collect();
        let found = match anilist::english_titles_by_mal_ids(&ids).await {
            Ok(f) => f,
            Err(AniListError::RateLimited(secs)) => {
                status.write().message = format!("AniList hız sınırı, {secs} sn bekleniyor...");
                if !wait(secs * 1000, &alive).await {
                    return Ok(());
                }
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let body: Vec<EnglishItem> = chunk
            .iter()
            .map(|b| EnglishItem { id: b.id, english: b.id_mal.and_then(|m| found.get(&m).cloned().flatten()).unwrap_or_default() })
            .collect();
        let res = api.english_batch(body).await.map_err(err)?;
        i += chunk.len();
        {
            let mut s = status.write();
            s.updated += res.updated;
            s.completed = items.len() + cover_items.len() + i.min(english_items.len());
            s.message = format!("İngilizce isimler: {}/{}", i.min(english_items.len()), english_items.len());
            progress(&mut s);
        }
        if i < english_items.len() && !wait(SYNC_DELAY_MS, &alive).await {
            return Ok(());
        }
    }
    Ok(())
}

/// Sağ alttaki ilerleme kartı (web `SyncProgressIndicator`)
#[component]
pub fn SyncProgressCard() -> Element {
    let run = use_context::<SyncRun>();
    let s = run.status.read().clone();
    if !s.visible {
        return rsx! {};
    }
    let pct = format!("{:.1}", s.progress);
    rsx! {
        div { class: "sync-card", id: "sync-card", role: "status",
            div { class: "row gap-2",
                crate::components::Icon { name: crate::components::IconName::Sync, class: if s.running { "icon-s spin".to_string() } else { "icon-s".to_string() } }
                span { class: "grow sync-title", "Senkronizasyon İlerlemesi" }
                crate::components::IconButton { id: "sync-card-close", icon: crate::components::IconName::Close, label: "Kapat", onclick: move |_| run.hide() }
            }
            span { class: "t-meta", "%{pct} tamamlandı ({s.completed}/{s.total})" }
            div { class: "sync-bar", div { class: "sync-fill", width: "{s.progress}%" } }
            span { class: "t-meta faint ellipsis", "{s.message}" }
            div { class: "row",
                span { class: "t-meta sync-ok grow", "{s.updated} güncellendi" }
                span { class: "t-meta sync-bad", "{s.failed} başarısız" }
            }
        }
    }
}

pub const CSS: &str = r#"
.sync-card {
  position: fixed; right: 20px; bottom: 84px; width: 300px; z-index: 80; display: flex; flex-direction: column; gap: 8px;
  padding: var(--space-3) var(--space-4); background: var(--surface-2); border: 1px solid var(--hairline);
  border-radius: var(--radius-l); box-shadow: var(--shadow-float); animation: k-fade-in var(--motion-base) ease-out;
}
.sync-title { font-weight: 700; font-size: 13.5px; color: var(--text); }
.sync-bar { position: relative; height: 8px; border-radius: 4px; background: var(--surface-3); overflow: hidden; }
.sync-fill { position: absolute; left: 0; top: 0; height: 8px; border-radius: 4px; background: var(--accent); }
.sync-ok { color: var(--success); }
.sync-bad { color: var(--danger); }
"#;
