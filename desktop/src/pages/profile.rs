//! Profil sayfası (web `app/profile/page.tsx` + `components/profile/*`), bölümler ve sıra aynı:
//!
//! 1. Başlık kartı: avatar, ad, @kullanıcı adı, Yönetici rozeti, hakkında, üyelik tarihi ve
//!    Anime / Tamamlanan / Ort. puan istatistikleri (kullanıcının kendi listesinden).
//! 2. En yüksek puanlı 10 anime (`/profile/top-anime`).
//! 3. Sana özel öneriler: açma/kapama anahtarı, AniList keşfi (`crate::discover`), Karıştır,
//!    İzleneceklere ekle / İzledim / İlgilenmiyorum / AniList'te aç.
//! 4. Rewatch çarkı: bitirilen animelerden rastgele seçim, tür filtresi.
//! 5. Sol sütun: Profil bilgileri (avatar yükle/kaldır/bağlantı, ad, soyad, kullanıcı adı, e-posta,
//!    hakkında). Sağ sütun: Bildirimler (+ admin yayın takibi), Eklenti anahtarları, Görünüm,
//!    Şifre değiştir.
//!
//! Masaüstüne özgü farklar (belgelendi, FEATURE_PARITY):
//! - Web Push bu tarayıcıya abonelik açar; masaüstü bir tarayıcı olmadığı için "Bu cihazı ekle"
//!   yok. Anahtar hesabın bildirim tercihini değiştirir, "Deneme bildirimi" kayıtlı tarayıcılara gider.
//! - Görünüm seçimi bu bilgisayarın tercihlerinde saklanır ve yeniden başlatmadan uygulanır.
//! - Eklenti anahtarları listesinde bu bilgisayarın anahtarı işaretlenir; iptal edilirse onay sorulur
//!   ve oturum kapanır.
//! - "Şifremi unuttum" web sayfasına değil, hesabın e-postasına sıfırlama bağlantısı gönderen
//!   pencereye gider.

use std::collections::HashSet;

use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::api::anime::{AnimeFilters, AnimeQuery};
use crate::api::profile::{ProfileUpdate, validate_password_change, validate_profile};
use crate::components::anime_panel::open_external;
use crate::components::button::is_activation_key;
use crate::components::*;
use crate::discover::{Discovery, DiscoveryKind, TasteProfile, build_taste_profile, discover};
use crate::models::{Anime, ApiTokenInfo, User};
use crate::native::clipboard::copy_text;
use crate::pages::account::Alert;
use crate::router::Route;
use crate::state::prefs::LocalPrefs;
use crate::state::session::{Auth, use_auth};
use crate::state::ui::{use_nav, use_ui};
use crate::theme::appearance::{ACCENT_COLORS, ThemeMode};
use crate::utils::anime::{alpha, genre_hue, genre_list};
use crate::utils::avatar::avatar_data_url;
use crate::utils::genres::genre_label;
use crate::utils::time::{cubic_bezier, ticker};

// ---------- saf yardımcılar (testli) ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileStats {
    pub total: usize,
    pub completed: usize,
    pub avg: f64,
}

/// Web `stats`: listedeki ve izlenmiş/puanlanmış olanlar; tamamlanan = bölüm sayısı bilinen ve bitmiş
pub fn profile_stats(catalog: &[Anime]) -> ProfileStats {
    let mine: Vec<&Anime> = catalog.iter().filter(|a| a.in_my_list && (a.watch_status != 0 || a.score > 0.0)).collect();
    let rated: Vec<f64> = mine.iter().map(|a| a.score).filter(|s| *s > 0.0).collect();
    let completed = mine.iter().filter(|a| a.total_episodes > 0 && a.watch_status >= a.total_episodes).count();
    let avg = if rated.is_empty() { 0.0 } else { rated.iter().sum::<f64>() / rated.len() as f64 };
    ProfileStats { total: mine.len(), completed, avg: (avg * 10.0).round() / 10.0 }
}

/// JS sayı gösterimi gibi: 85 → "85", 85.3 → "85.3"
pub fn js_number(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") }
}

const MONTHS_LONG: [&str; 12] =
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const MONTHS_SHORT: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];

/// Sunucu zamanı (ISO ya da SQLite "YYYY-MM-DD HH:MM:SS", UTC) → yerel saat
fn parse_server_time(s: &str) -> Option<chrono::DateTime<chrono::Local>> {
    use chrono::{NaiveDateTime, TimeZone, Utc};
    let s = s.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&chrono::Local));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(n) = NaiveDateTime::parse_from_str(s, fmt) {
            return Some(Utc.from_utc_datetime(&n).with_timezone(&chrono::Local));
        }
    }
    None
}

/// "Aralık 2024 tarihinden beri üye"
pub fn member_since(created_at: &str) -> Option<String> {
    use chrono::Datelike;
    let d = parse_server_time(created_at)?;
    Some(format!("{} {} tarihinden beri üye", MONTHS_LONG[d.month0() as usize], d.year()))
}

/// Web `fmtDate`: "15 Ara 2026 14:30", yoksa "hiç"
pub fn token_date(iso: Option<&str>) -> String {
    use chrono::{Datelike, Timelike};
    match iso.and_then(parse_server_time) {
        Some(d) => format!("{} {} {} {:02}:{:02}", d.day(), MONTHS_SHORT[d.month0() as usize], d.year(), d.hour(), d.minute()),
        None => "hiç".into(),
    }
}

/// Çarka girenler: listede, bölüm sayısı bilinen ve bitirilmiş (web `finished`)
pub fn finished(a: &Anime) -> bool {
    a.in_my_list && a.total_episodes > 0 && a.watch_status >= a.total_episodes
}

fn genres_of(a: &Anime) -> Vec<String> {
    genre_list(&a.genre).into_iter().map(|(_, l)| l).collect()
}

/// Türler ve kaç bitirilmiş animede geçtikleri, çoktan aza (eşitlikte ilk görülen önce)
pub fn genre_options(pool: &[Anime]) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for a in pool {
        for g in genres_of(a) {
            match counts.iter_mut().find(|(x, _)| *x == g) {
                Some(c) => c.1 += 1,
                None => counts.push((g, 1)),
            }
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    counts
}

pub fn filter_by_genres(pool: &[Anime], selected: &[String]) -> Vec<Anime> {
    if selected.is_empty() {
        return pool.to_vec();
    }
    pool.iter().filter(|a| genres_of(a).iter().any(|g| selected.contains(g))).cloned().collect()
}

pub const MAX_SEGMENTS: usize = 12;
const SPIN_SECONDS: f64 = 4.6;
const WHEEL_SIZE: f64 = 300.0;
const WHEEL_R: f64 = 140.0;
const HUES: [f64; 12] = [262.0, 199.0, 160.0, 43.0, 330.0, 12.0, 186.0, 28.0, 84.0, 280.0, 220.0, 140.0];

/// Çarkın duracağı açı: ibre üstte; `k`. dilimin ortası üste gelecek şekilde (dilim içinde küçük
/// sapmayla) en az 6 tur (web `spin`)
pub fn spin_target(current: f64, k: usize, n: usize, jitter01: f64) -> f64 {
    let seg = 360.0 / n as f64;
    let jitter = (jitter01 - 0.5) * seg * 0.6;
    let target = (-(k as f64 + 0.5) * seg + jitter).rem_euclid(360.0);
    let base = current - current.rem_euclid(360.0);
    base + 360.0 * 6.0 + target
}

/// Döndükten sonra ibrenin gösterdiği dilim
pub fn segment_at_pointer(rotation: f64, n: usize) -> usize {
    let seg = 360.0 / n as f64;
    let at = (-rotation).rem_euclid(360.0);
    ((at / seg).floor() as usize).min(n - 1)
}

fn wedge_path(i: usize, n: usize) -> String {
    let r = WHEEL_R;
    if n == 1 {
        return format!("M 0 {} A {r} {r} 0 1 1 -0.01 {} Z", -r, -r);
    }
    let tau = std::f64::consts::TAU;
    let a0 = (i as f64 / n as f64) * tau - tau / 4.0;
    let a1 = ((i + 1) as f64 / n as f64) * tau - tau / 4.0;
    let large = if a1 - a0 > std::f64::consts::PI { 1 } else { 0 };
    format!("M 0 0 L {:.3} {:.3} A {r} {r} 0 {large} 1 {:.3} {:.3} Z", r * a0.cos(), r * a0.sin(), r * a1.cos(), r * a1.sin())
}

/// `hsl(h s% l%)` → `#RRGGBB` (usvg'ye güvenli renk)
fn hsl_hex(h: f64, s: f64, l: f64) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", to(r), to(g), to(b))
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n - 1).collect::<String>()) } else { s.to_string() }
}

fn shuffled<T: Clone>(rng: &mut fastrand::Rng, list: &[T]) -> Vec<T> {
    let mut v = list.to_vec();
    rng.shuffle(&mut v);
    v
}

fn score_color(score: f64) -> &'static str {
    if score >= 85.0 {
        "var(--success)"
    } else if score >= 70.0 {
        "var(--warning)"
    } else {
        "var(--danger)"
    }
}

fn hidden_key(user_id: i64) -> String {
    user_id.to_string()
}

// ---------- sayfa ----------

#[derive(Clone, Debug, PartialEq)]
enum Status {
    Ok(String),
    Err(String),
}

#[component]
pub fn ProfilePage(user: User, offline: bool) -> Element {
    let auth = use_auth();
    let mut profile = use_signal(|| user.clone());
    let mut catalog = use_signal(|| None::<Vec<Anime>>);
    let mut top = use_signal(|| None::<Vec<Anime>>);
    let mut retrying = use_signal(|| false);

    // Profil, en iyi 10 ve istatistik kataloğu (web: ilk 1000 kayıt; burada tüm sayfalar)
    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.profile().await {
                Ok(p) => profile.set(p),
                Err(e) => auth.handle_error(&e),
            }
        });
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.top_anime(10).await {
                Ok(list) => top.set(Some(list)),
                Err(e) => {
                    auth.handle_error(&e);
                    top.set(Some(Vec::new()));
                }
            }
        });
        let auth = load_auth.clone();
        spawn(async move {
            let mut all = Vec::new();
            for page in 1..=50 {
                let q = AnimeQuery { page, count: 1000, order_by: "Score".into(), descending: true, filters: AnimeFilters::default() };
                match auth.api.anime_table(&q).await {
                    Ok(p) => {
                        let done = p.data.len() < 1000 || page >= p.pagination.total_page_count;
                        all.extend(p.data);
                        if done {
                            break;
                        }
                    }
                    Err(e) => {
                        auth.handle_error(&e);
                        break;
                    }
                }
            }
            catalog.set(Some(all));
        });
    });

    let stats = use_memo(move || catalog.read().as_ref().map(|c| profile_stats(c)));
    let p = profile();
    let display_name = p.display_name();
    let since = member_since(&p.created_at);
    let st = stats();
    let stat_items = [
        ("Anime", st.map(|s| s.total.to_string())),
        ("Tamamlanan", st.map(|s| s.completed.to_string())),
        ("Ort. puan", st.map(|s| js_number(s.avg))),
    ];
    let retry_auth = auth.clone();

    rsx! {
        div { class: "profile-page", id: "profile-page",
            div { class: "profile-inner",
                if offline {
                    div { class: "auth-alert warn", role: "status",
                        Icon { name: IconName::Cloud, class: "icon-s".to_string() }
                        span { class: "grow", "Sunucuya ulaşılamadı; hesap bilgileri bu bilgisayardaki kayıttan gösteriliyor." }
                        Button { label: "Tekrar dene", loading: retrying(), onclick: move |_| {
                            retrying.set(true);
                            let auth = retry_auth.clone();
                            spawn(async move { auth.restore().await; retrying.set(false); });
                        } }
                    }
                }
                // Başlık kartı
                div { class: "pf-card pf-hero", id: "profile-hero",
                    UserAvatar { name: display_name.clone(), image: p.avatar_url.clone(), size: 72.0 }
                    div { class: "pf-hero-main",
                        span { class: "pf-hero-name", id: "profile-name", "{display_name}" }
                        div { class: "pf-hero-handle",
                            span { "@{p.username}" }
                            if p.is_admin { span { class: "pf-admin", "Yönetici" } }
                        }
                        if !p.bio.is_empty() { span { class: "pf-hero-bio", "{p.bio}" } }
                        if let Some(s) = since { span { class: "pf-hero-since", "{s}" } }
                    }
                    div { class: "pf-stats",
                        for (label, value) in stat_items {
                            div { key: "{label}", class: "pf-stat",
                                match value {
                                    Some(v) => rsx! { span { class: "pf-stat-value", "{v}" } },
                                    None => rsx! { div { class: "skeleton pf-stat-sk" } },
                                }
                                span { class: "pf-stat-label", "{label}" }
                            }
                        }
                    }
                }

                // En yüksek puanlı 10
                div { class: "pf-card", id: "profile-top",
                    SectionTitle { icon: IconName::Trophy, tone: "warning", title: "En yüksek puanlı 10 anime" }
                    match top() {
                        None => rsx! { div { class: "pf-cover-grid", for i in 0..6 { div { key: "{i}", class: "skeleton pf-cover-sk" } } } },
                        Some(list) if list.is_empty() => rsx! { span { class: "pf-muted", "Henüz puan verdiğin bir anime yok." } },
                        Some(list) => rsx! {
                            div { class: "pf-cover-grid",
                                for (i, a) in list.into_iter().enumerate() {
                                    CoverCard { key: "{a.id}", anime: a, rank: i + 1 }
                                }
                            }
                        },
                    }
                }

                // Öneriler
                RecommendationsCard { profile, catalog }

                // Rewatch çarkı
                div { class: "pf-card", id: "profile-wheel",
                    SectionTitle { icon: IconName::Dice, tone: "accent", title: "Rewatch çarkı" }
                    RewatchWheel { catalog }
                }

                div { class: "pf-columns",
                    div { class: "pf-col",
                        ProfileForm { profile }
                    }
                    div { class: "pf-col",
                        NotificationsCard { profile }
                        TokensCard {}
                        AppearanceCard {}
                        PasswordCard { profile }
                    }
                }
            }
        }
    }
}

#[component]
fn SectionTitle(
    icon: Option<IconName>,
    #[props(default, into)] tone: String,
    #[props(into)] title: String,
    #[props(default)] extra: Option<Element>,
) -> Element {
    rsx! {
        div { class: "pf-section-title",
            if let Some(i) = icon {
                span { class: "pf-section-icon {tone}", Icon { name: i, class: "icon".to_string() } }
            }
            span { class: "pf-section-text", "{title}" }
            if let Some(x) = extra { {x} }
        }
    }
}

#[component]
fn ScoreBadge(score: f64) -> Element {
    let color = score_color(score);
    let text = js_number(score);
    rsx! {
        span { class: "pf-score", style: "color: {color}; border-color: {color};", "{text}" }
    }
}

#[component]
fn CoverCard(anime: Anime, rank: usize) -> Element {
    let auth = use_auth();
    let mut nav = use_nav();
    let cover = if anime.cover.is_empty() { String::new() } else { anime.cover_url(auth.api.origin()) };
    let id = anime.id;
    let podium = rank <= 3;
    rsx! {
        div { class: "pf-cover-card", role: "link", title: "{anime.name}", onclick: move |_| nav.go(Route::AnimeDetail(id)),
            div { class: "pf-cover",
                if !cover.is_empty() { img { src: "{cover}", alt: "" } }
                span { class: if podium { "pf-rank podium" } else { "pf-rank" }, "{rank}" }
                if anime.score > 0.0 {
                    div { class: "pf-cover-score", ScoreBadge { score: anime.score } }
                }
            }
            span { class: "pf-cover-name ellipsis", "{anime.name}" }
        }
    }
}

// ---------- öneriler ----------

#[component]
fn RecommendationsCard(profile: Signal<User>, catalog: Signal<Option<Vec<Anime>>>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let p = profile();
    let enabled = p.show_recommendations;
    let toggle_auth = auth.clone();
    let toggle = move |v: bool| {
        let auth = toggle_auth.clone();
        spawn(async move {
            match auth.api.update_profile(&ProfileUpdate { show_recommendations: Some(v), ..Default::default() }).await {
                Ok(u) => {
                    profile.set(u.clone());
                    auth.set_user(u);
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Kaydedilemedi"));
                }
            }
        });
    };
    rsx! {
        div { class: "pf-card", id: "profile-recs",
            SectionTitle { icon: IconName::Sparkle, tone: "pink", title: "Sana özel öneriler",
                extra: rsx! { Toggle { id: "toggle-recs", label: "Sana özel öneriler", checked: enabled, on_change: toggle } },
            }
            if !enabled {
                span { class: "pf-muted", "Açarsan sevdiğin animelerin benzerleri ve puanladığın türlerden, arşivinde olmayan animeler önerilir." }
            } else {
                DiscoverRecommendations { catalog, user_id: p.id }
            }
        }
    }
}

#[component]
fn DiscoverRecommendations(catalog: Signal<Option<Vec<Anime>>>, user_id: i64) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mut items = use_signal(|| None::<Vec<Discovery>>);
    let mut error = use_signal(|| None::<String>);
    let mut loading = use_signal(|| false);
    let mut added = use_signal(HashSet::<i64>::new);
    let mut shown = use_signal(Vec::<HashSet<i64>>::new);
    let mut taste = use_signal(|| None::<TasteProfile>);
    let mut generation = use_signal(|| 0u64);

    // Katalog gelince zevk profili bir kez kurulur (gizlenenler dahil); ilk seçki otomatik gelir
    use_effect(move || {
        if taste.peek().is_some() {
            return;
        }
        if let Some(c) = catalog.read().as_ref() {
            let hidden = prefs.peek().discover_hidden.get(&hidden_key(user_id)).cloned().unwrap_or_default();
            taste.set(Some(build_taste_profile(c, hidden)));
        }
    });

    let shuffle = use_callback(move |_: ()| {
        let Some(profile) = taste.peek().clone() else { return };
        let g = *generation.peek() + 1;
        generation.set(g);
        loading.set(true);
        error.set(None);
        let recent: HashSet<i64> = shown.peek().iter().flatten().copied().collect();
        spawn(async move {
            let res = discover(&profile, 12, &recent).await;
            // Bu arada yeni bir karıştırma başladıysa eski sonuç atılır (web AbortController)
            if *generation.peek() != g {
                return;
            }
            match res {
                Ok(list) => {
                    let ids: HashSet<i64> = list.iter().map(|d| d.media.id).collect();
                    let mut hist = shown.peek().clone();
                    hist.insert(0, ids);
                    hist.truncate(2);
                    shown.set(hist);
                    items.set(Some(list));
                }
                Err(msg) => error.set(Some(msg)),
            }
            loading.set(false);
        });
    });
    use_effect(move || {
        if taste.read().is_some() && items.peek().is_none() && !*loading.peek() && *generation.peek() == 0 {
            shuffle(());
        }
    });

    let mut exclude = move |id: i64| {
        if let Some(t) = taste.write().as_mut() {
            t.excluded_ids.insert(id);
        }
        let list = items.peek().clone();
        if let Some(list) = list {
            items.set(Some(list.into_iter().filter(|d| d.media.id != id).collect()));
        }
    };

    let add_auth = auth.clone();
    let on_add = use_callback(move |d: Discovery| {
        let auth = add_auth.clone();
        spawn(async move {
            match auth.api.create_anime(&d.media.to_anime()).await {
                Ok(()) => {
                    added.write().insert(d.media.id);
                    if let Some(t) = taste.write().as_mut() {
                        t.excluded_ids.insert(d.media.id);
                    }
                    ui.success(format!("{} izleneceklere eklendi", d.media.display_title()));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Eklenemedi"));
                }
            }
        });
    });
    let watched_auth = auth.clone();
    let on_watched = use_callback(move |d: Discovery| {
        let auth = watched_auth.clone();
        spawn(async move {
            match auth.api.create_anime(&d.media.to_watched_anime()).await {
                Ok(()) => {
                    exclude(d.media.id);
                    ui.success(format!(
                        "{} bitirdiklerine eklendi. Arşivden puan verebilirsin; puanın sonraki önerileri de etkiler.",
                        d.media.display_title()
                    ));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Eklenemedi"));
                }
            }
        });
    });
    let on_hide = use_callback(move |d: Discovery| {
        exclude(d.media.id);
        {
            let mut p = prefs.write();
            let list = p.discover_hidden.entry(hidden_key(user_id)).or_default();
            if !list.contains(&d.media.id) {
                list.push(d.media.id);
            }
            let extra = list.len().saturating_sub(2000);
            list.drain(..extra);
        }
        ui.info(format!("{} bir daha önerilmeyecek", d.media.display_title()));
    });

    let busy = loading();
    let ready = taste.read().is_some();
    let added_now = added();
    rsx! {
        div { class: "col",
            div { class: "pf-disc-head",
                span { class: "pf-disc-intro", "Arşivinde olmayan animeler; sevdiğin animelerin benzerleri ve puanladığın türlerden. Her karıştırmada farklı bir seçki gelir." }
                Button { id: "disc-shuffle", label: "Karıştır", icon: IconName::Shuffle, loading: busy, disabled: !ready, onclick: move |_| shuffle(()) }
            }
            if let Some(msg) = error() { span { class: "pf-error", "{msg}" } }
            match items() {
                None => rsx! { div { class: "pf-cover-grid", for i in 0..6 { div { key: "{i}", class: "skeleton pf-cover-sk" } } } },
                Some(list) if list.is_empty() => rsx! { span { class: "pf-muted", "Bu turda uygun anime çıkmadı, tekrar karıştır." } },
                Some(list) => rsx! {
                    div { class: if busy { "pf-cover-grid dim" } else { "pf-cover-grid" }, id: "disc-grid",
                        for d in list {
                            DiscoveryCard { key: "{d.media.id}", added: added_now.contains(&d.media.id), d: d.clone(),
                                on_add: on_add, on_watched: on_watched, on_hide: on_hide }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn DiscoveryCard(
    d: Discovery,
    added: bool,
    on_add: EventHandler<Discovery>,
    on_watched: EventHandler<Discovery>,
    on_hide: EventHandler<Discovery>,
) -> Element {
    let m = &d.media;
    let cover = m.cover();
    let title = m.display_title();
    let meta = m.meta();
    let score = m.average_score.unwrap_or(0);
    let score_col = if score >= 85 {
        "var(--success)"
    } else if score >= 70 {
        "var(--warning)"
    } else {
        "var(--text-muted)"
    };
    let site = m.site();
    let (d1, d2, d3) = (d.clone(), d.clone(), d.clone());
    rsx! {
        div { class: "pf-cover-card disc-card",
            div { class: "pf-cover",
                if !cover.is_empty() { img { src: "{cover}", alt: "" } }
                if score > 0 {
                    span { class: "disc-score", style: "color: {score_col};", "{score}" }
                }
                if d.kind == DiscoveryKind::Sequel { span { class: "disc-sequel", "Devamı" } }
                div { class: "disc-actions",
                    onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    Tooltip { text: if added { "İzleneceklerde" } else { "İzleneceklere ekle" }, placement: TooltipPlacement::Top,
                        div { class: if added { "disc-act done" } else { "disc-act" }, role: "button", aria_label: "İzleneceklere ekle",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); if !added { on_add.call(d1.clone()) } },
                            Icon { name: if added { IconName::BookmarkFilled } else { IconName::BookmarkAdd }, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "İzledim (bitirdiklerime ekle, bir daha önerme)", placement: TooltipPlacement::Top,
                        div { class: "disc-act", role: "button", aria_label: "İzledim",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_watched.call(d2.clone()) },
                            Icon { name: IconName::CheckCircle, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "İlgilenmiyorum (bir daha önerme)", placement: TooltipPlacement::Top,
                        div { class: "disc-act", role: "button", aria_label: "İlgilenmiyorum",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); on_hide.call(d3.clone()) },
                            Icon { name: IconName::EyeOff, class: "icon-s".to_string() }
                        }
                    }
                    Tooltip { text: "AniList'te aç", placement: TooltipPlacement::Top,
                        div { class: "disc-act", role: "button", aria_label: "AniList'te aç",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); open_external(&site) },
                            Icon { name: IconName::External, class: "icon-s".to_string() }
                        }
                    }
                }
            }
            span { class: "pf-cover-name ellipsis", title: "{title}", "{title}" }
            span { class: "disc-meta", "{meta}" }
            span { class: "disc-reason", "{d.reason}" }
        }
    }
}

// ---------- rewatch çarkı ----------

#[component]
fn RewatchWheel(catalog: Signal<Option<Vec<Anime>>>) -> Element {
    let prefs: Signal<LocalPrefs> = use_context();
    let mut nav = use_nav();
    let auth = use_auth();
    let pool = use_memo(move || {
        catalog.read().as_ref().map(|c| c.iter().filter(|a| finished(a)).cloned().collect::<Vec<_>>()).unwrap_or_default()
    });
    let mut selected = use_signal(Vec::<String>::new);
    let mut segments = use_signal(Vec::<Anime>::new);
    let mut rotation = use_signal(|| 0.0_f64);
    let mut spinning = use_signal(|| false);
    let mut winner = use_signal(|| None::<Anime>);

    let options = use_memo(move || genre_options(&pool.read()));
    let filtered = use_memo(move || filter_by_genres(&pool.read(), &selected.read()));
    // Çark boşken de dolu görünsün: filtreden rastgele bir önizleme
    let preview = use_memo(move || {
        let f = filtered.read();
        shuffled(&mut fastrand::Rng::new(), &f).into_iter().take(MAX_SEGMENTS).collect::<Vec<_>>()
    });

    let spin = use_callback(move |_: ()| {
        if *spinning.peek() {
            return;
        }
        let f = filtered.peek().clone();
        if f.is_empty() {
            return;
        }
        let mut rng = fastrand::Rng::new();
        let chosen = f[rng.usize(..f.len())].clone();
        let others: Vec<Anime> = f.iter().filter(|a| a.id != chosen.id).cloned().collect();
        let mut segs: Vec<Anime> = shuffled(&mut rng, &others).into_iter().take(MAX_SEGMENTS - 1).collect();
        segs.push(chosen.clone());
        rng.shuffle(&mut segs);
        let k = segs.iter().position(|a| a.id == chosen.id).unwrap_or(0);
        let from = *rotation.peek();
        let to = spin_target(from, k, segs.len(), rng.f64());
        segments.set(segs);
        winner.set(None);
        spinning.set(true);
        if prefs.peek().reduce_motion {
            rotation.set(to);
            spinning.set(false);
            winner.set(Some(chosen));
            return;
        }
        spawn(async move {
            let start = std::time::Instant::now();
            let mut frames = ticker(16);
            while frames.next().await.is_some() {
                let t = (start.elapsed().as_secs_f64() / SPIN_SECONDS).min(1.0);
                rotation.set(from + (to - from) * cubic_bezier(0.12, 0.8, 0.18, 1.0, t));
                if t >= 1.0 {
                    break;
                }
            }
            rotation.set(to);
            spinning.set(false);
            winner.set(Some(chosen));
        });
    });

    let mut toggle_genre = move |g: String| {
        if *spinning.peek() {
            return;
        }
        segments.set(Vec::new());
        winner.set(None);
        let mut s = selected.write();
        if let Some(i) = s.iter().position(|x| *x == g) {
            s.remove(i);
        } else {
            s.push(g);
        }
    };

    if catalog.read().is_some() && pool.read().is_empty() {
        return rsx! { span { class: "pf-muted", "Bitirdiğin bir anime yok; bölümlerini tamamladığın animeler çarka girer." } };
    }

    let shown: Vec<Anime> = if segments.read().is_empty() { preview() } else { segments() };
    let n = shown.len().max(1);
    let win = winner();
    let rot = rotation();
    let busy = spinning();
    let filtered_len = filtered.read().len();
    let pool_len = pool.read().len();
    let sel = selected();
    let summary = if sel.is_empty() {
        format!("Bitirdiğin {pool_len} animenin hepsi çarkta")
    } else {
        format!("{filtered_len} anime seçili türlerde")
    };
    let half = WHEEL_SIZE / 2.0;
    let view_box = format!("{} {} {WHEEL_SIZE} {WHEEL_SIZE}", -half, -half);
    let label_w = 104.0;
    let font = if n > 8 { 10.0 } else { 11.5 };
    let max_chars = if n > 8 { 12 } else { 14 };
    let origin = auth.api.origin().to_string();

    rsx! {
        div { class: "wheel-layout",
            div { class: "wheel-box",
                svg { class: "wheel-pointer", view_box: "0 0 24 22", width: "24", height: "22",
                    path { d: "M0 0 L24 0 L12 22 Z", fill: "currentColor" }
                }
                div { class: "wheel-rotor", id: "wheel-rotor", style: "transform: rotate({rot}deg);",
                    svg { view_box: "{view_box}", width: "{WHEEL_SIZE}", height: "{WHEEL_SIZE}",
                        circle { r: "{WHEEL_R + 6.0}", fill: "#1B1E26", stroke: "#2A2E3A" }
                        for (i, a) in shown.iter().enumerate() {
                            {
                                let is_win = win.as_ref().is_some_and(|w| w.id == a.id);
                                let fill = hsl_hex(HUES[i % HUES.len()], 0.55, if is_win { 0.52 } else { 0.34 });
                                rsx! { path { key: "{a.id}-{i}", d: wedge_path(i, n), fill: "{fill}", stroke: "#14161C", stroke_width: "1.5" } }
                            }
                        }
                    }
                    for (i, a) in shown.iter().enumerate() {
                        {
                            let mid = ((i as f64 + 0.5) / n as f64) * 360.0;
                            let phi = (mid - 90.0).to_radians();
                            let rc = WHEEL_R - 12.0 - label_w / 2.0;
                            let cx = half + rc * phi.cos();
                            let cy = half + rc * phi.sin();
                            let left = cx - label_w / 2.0;
                            let top = cy - 8.0;
                            let deg = mid - 90.0;
                            let text = short(&a.name, max_chars);
                            rsx! {
                                span { key: "l-{a.id}-{i}", class: "wheel-label",
                                    style: "left: {left}px; top: {top}px; width: {label_w}px; font-size: {font}px; transform: rotate({deg}deg);",
                                    "{text}"
                                }
                            }
                        }
                    }
                    if shown.is_empty() {
                        span { class: "wheel-empty", "Bu türde bitirdiğin anime yok" }
                    }
                }
                div { class: if busy || filtered_len == 0 { "wheel-spin disabled" } else { "wheel-spin" }, id: "wheel-spin",
                    role: "button", aria_label: "Çarkı çevir", tabindex: "0",
                    onclick: move |e: MouseEvent| { e.stop_propagation(); spin(()) },
                    onkeydown: move |e: KeyboardEvent| if is_activation_key(&e) { e.prevent_default(); spin(()) },
                    if busy { "…" } else { "Çevir" }
                }
            }
            div { class: "wheel-side",
                div { class: "col",
                    span { class: "pf-hint", id: "wheel-summary", "{summary} · tür seçmezsen tüm listeden gelir" }
                    div { class: "wheel-genres",
                        for (g, _) in options().into_iter().take(24) {
                            {
                                let active = sel.contains(&g);
                                let hue = genre_hue(&g);
                                let style = if active {
                                    format!("color: {hue}; background: {}; border-color: {hue};", alpha(hue, 0.18))
                                } else {
                                    String::new()
                                };
                                let label = genre_label(&g).to_string();
                                let key = g.clone();
                                rsx! {
                                    span { key: "{key}", class: if active { "wheel-genre active" } else { "wheel-genre" }, style: "{style}",
                                        role: "button",
                                        onclick: move |e: MouseEvent| { e.stop_propagation(); toggle_genre(g.clone()) },
                                        "{label}"
                                    }
                                }
                            }
                        }
                    }
                    if !sel.is_empty() {
                        span { class: "pf-link muted wheel-clear", role: "button", onclick: move |_| {
                            if !*spinning.peek() { selected.set(Vec::new()); segments.set(Vec::new()); winner.set(None); }
                        }, "Filtreyi temizle" }
                    }
                }
                match win {
                    Some(w) => {
                        let cover = if w.cover.is_empty() { String::new() } else { w.cover_url(&origin) };
                        let id = w.id;
                        let eps = if w.is_movie { "Film".to_string() } else { format!("{} bölüm", w.total_episodes) };
                        rsx! {
                            div { class: "wheel-winner", id: "wheel-winner",
                                div { class: "wheel-winner-cover", if !cover.is_empty() { img { src: "{cover}", alt: "" } } }
                                div { class: "col gap-2 pf-fill",
                                    span { class: "wheel-kicker", "BU AKŞAM TEKRAR İZLE" }
                                    span { class: "wheel-winner-name", id: "wheel-winner-name", "{w.name}" }
                                    div { class: "row gap-3 pf-hint",
                                        if w.score > 0.0 {
                                            span { class: "wheel-star", Icon { name: IconName::StarFilled, class: "icon-s".to_string() } "{js_number(w.score)}" }
                                        }
                                        span { "{eps}" }
                                    }
                                    GenreChips { genres: w.genre.clone(), max: 4, align_start: true }
                                    div { class: "row gap-2",
                                        Button { label: "Arşivde aç", onclick: move |_| nav.go(Route::AnimeDetail(id)) }
                                        Button { label: "Tekrar çevir", icon: IconName::Dice, variant: ButtonVariant::Ghost, onclick: move |_| spin(()) }
                                    }
                                }
                            }
                        }
                    }
                    None => rsx! {
                        span { class: "pf-faint", if busy { "Çark dönüyor…" } else { "Çarkı çevir, bitirdiğin animelerden biri tekrar izlemen için seçilsin." } }
                    },
                }
            }
        }
    }
}

// ---------- profil bilgileri ----------

#[component]
fn ProfileForm(profile: Signal<User>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let p0 = profile.peek().clone();
    let mut first = use_signal(|| p0.first_name.clone());
    let mut last = use_signal(|| p0.last_name.clone());
    let mut username = use_signal(|| p0.username.clone());
    let mut email = use_signal(|| p0.email.clone());
    let mut bio = use_signal(|| p0.bio.clone());
    let mut avatar = use_signal(|| p0.avatar_url.clone());
    let mut saving = use_signal(|| false);
    let mut status = use_signal(|| None::<Status>);
    let mut synced_at = use_signal(|| p0.updated_at.clone());

    // Sunucudan taze profil gelince alanlar doldurulur (web `applyProfile`)
    use_effect(move || {
        let p = profile.read();
        if *synced_at.peek() != p.updated_at || p.username != *username.peek() && username.peek().is_empty() {
            synced_at.set(p.updated_at.clone());
            first.set(p.first_name.clone());
            last.set(p.last_name.clone());
            username.set(p.username.clone());
            email.set(p.email.clone());
            bio.set(p.bio.clone());
            avatar.set(p.avatar_url.clone());
        }
    });

    let p = profile();
    let dirty = first() != p.first_name
        || last() != p.last_name
        || username() != p.username
        || email() != p.email
        || bio() != p.bio
        || avatar() != p.avatar_url;
    let name_preview = {
        let full = format!("{} {}", first().trim(), last().trim()).trim().to_string();
        if full.is_empty() { p.username.clone() } else { full }
    };

    let pick_avatar = move |_| {
        let file =
            rfd::FileDialog::new().set_title("Avatar görseli seç").add_filter("Görsel", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
        let Some(path) = file else { return };
        match std::fs::read(&path).map_err(|_| "Görsel okunamadı".to_string()).and_then(|b| avatar_data_url(&b)) {
            Ok(url) => avatar.set(url),
            Err(msg) => ui.error(msg),
        }
    };

    let save_auth = auth.clone();
    let save = use_callback(move |_: ()| {
        if *saving.peek() {
            return;
        }
        status.set(None);
        let (e, u) = (email.peek().clone(), username.peek().clone());
        if let Err(msg) = validate_profile(&e, &u) {
            status.set(Some(Status::Err(msg.into())));
            return;
        }
        let update = ProfileUpdate {
            username: Some(u.trim().to_string()),
            email: Some(e.trim().to_string()),
            first_name: Some(first.peek().trim().to_string()),
            last_name: Some(last.peek().trim().to_string()),
            bio: Some(bio.peek().clone()),
            avatar_url: Some(avatar.peek().clone()),
            ..Default::default()
        };
        saving.set(true);
        let auth = save_auth.clone();
        spawn(async move {
            match auth.api.update_profile(&update).await {
                Ok(user) => {
                    profile.set(user.clone());
                    auth.set_user(user);
                    status.set(Some(Status::Ok("Profil güncellendi".into())));
                }
                Err(err) => {
                    auth.handle_error(&err);
                    status.set(Some(Status::Err(err.user_message_or("Profil güncellenemedi"))));
                }
            }
            saving.set(false);
        });
    });

    let avatar_now = avatar();
    let link_value = if avatar_now.starts_with("data:") { String::new() } else { avatar_now.clone() };
    rsx! {
        div { class: "pf-card", id: "profile-form",
            SectionTitle { title: "Profil bilgileri" }
            div { class: "row gap-4 pf-avatar-row",
                UserAvatar { name: name_preview, image: avatar_now.clone(), size: 56.0 }
                Button { id: "avatar-upload", label: "Görsel yükle", icon: IconName::Camera, onclick: pick_avatar }
                if !avatar_now.is_empty() {
                    Button { id: "avatar-remove", label: "Kaldır", variant: ButtonVariant::Ghost, onclick: move |_| avatar.set(String::new()) }
                }
            }
            div { class: "col gap-4",
                TextField { id: "pf-avatar-url", label: "Avatar bağlantısı (isteğe bağlı)", value: link_value, on_input: move |v: String| avatar.set(v) }
                div { class: "pf-two",
                    TextField { id: "pf-first", label: "Ad", value: first(), on_input: move |v| first.set(v) }
                    TextField { id: "pf-last", label: "Soyad", value: last(), on_input: move |v| last.set(v) }
                }
                TextField { id: "pf-username", label: "Kullanıcı adı", value: username(), on_input: move |v| username.set(v) }
                TextField { id: "pf-email", label: "E-posta", value: email(), on_input: move |v| email.set(v), on_enter: move |_| save(()) }
                TextField { id: "pf-bio", label: "Hakkında", value: bio(), multiline: true, on_input: move |v: String| bio.set(v.chars().take(500).collect()) }
            }
            match status() {
                Some(Status::Ok(t)) => rsx! { div { class: "pf-status", Alert { text: t, success: true } } },
                Some(Status::Err(t)) => rsx! { div { class: "pf-status", Alert { text: t } } },
                None => rsx! {},
            }
            div { class: "pf-actions end",
                Button { id: "profile-save", label: "Kaydet", variant: ButtonVariant::Primary, disabled: !dirty, loading: saving(), onclick: move |_| save(()) }
            }
        }
    }
}

// ---------- bildirimler ----------

#[component]
fn SwitchRow(
    #[props(into)] label: String,
    #[props(into)] hint: String,
    checked: bool,
    disabled: bool,
    tone: &'static str,
    #[props(into)] id: String,
    on_change: EventHandler<bool>,
) -> Element {
    rsx! {
        div { class: "pf-switch-row",
            span { class: "pf-section-icon {tone}", Icon { name: IconName::Bell, class: "icon".to_string() } }
            div { class: "pf-switch-text",
                span { class: "pf-switch-label", "{label}" }
                span { class: "pf-switch-hint", "{hint}" }
            }
            Toggle { id, label, checked, disabled, on_change }
        }
    }
}

#[component]
fn NotificationsCard(profile: Signal<User>) -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let is_admin = profile.read().is_admin;
    let mut airing = use_signal(|| None::<bool>);
    let mut busy = use_signal(|| false);
    let air_auth = auth.clone();
    use_hook(move || {
        if is_admin {
            let auth = air_auth.clone();
            spawn(async move {
                if let Ok(v) = auth.api.airing_enabled().await {
                    airing.set(Some(v));
                }
            });
        }
    });

    let notify_auth = auth.clone();
    let toggle_notify = move |v: bool| {
        if *busy.peek() {
            return;
        }
        busy.set(true);
        let auth = notify_auth.clone();
        spawn(async move {
            match auth.api.update_profile(&ProfileUpdate { notify_new_episodes: Some(v), ..Default::default() }).await {
                Ok(u) => {
                    profile.set(u.clone());
                    auth.set_user(u);
                    if v {
                        ui.success("Bildirimler açıldı");
                    }
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Kaydedilemedi"));
                }
            }
            busy.set(false);
        });
    };
    let airing_auth = auth.clone();
    let toggle_airing = move |v: bool| {
        let auth = airing_auth.clone();
        spawn(async move {
            match auth.api.set_airing_enabled(v).await {
                Ok(now) => {
                    airing.set(Some(now));
                    ui.success(if v { "Yayın takibi açıldı" } else { "Yayın takibi kapatıldı" });
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Değiştirilemedi"));
                }
            }
        });
    };
    let test_auth = auth.clone();
    let test_push = move |_| {
        let auth = test_auth.clone();
        spawn(async move {
            match auth.api.send_test_push().await {
                Ok(()) => ui.success("Deneme bildirimi gönderildi"),
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error(e.user_message_or("Gönderilemedi"));
                }
            }
        });
    };
    let on = profile.read().notify_new_episodes;
    rsx! {
        div { class: "pf-card", id: "profile-notify",
            SectionTitle { title: "Bildirimler" }
            SwitchRow { id: "toggle-notify", label: "Yeni bölüm bildirimi", tone: "accent", checked: on, disabled: busy(), on_change: toggle_notify,
                hint: "Listendeki bir animenin yeni bölümü çıkınca bildirim gelir. Tarayıcı bildirimleri her cihazda web'den ayrıca açılır; iPhone'da önce Kiroku'yu ana ekrana ekle." }
            if is_admin {
                if let Some(v) = airing() {
                    div { class: "pf-gap-top",
                        SwitchRow { id: "toggle-airing", label: "Yayın takibi (admin)", tone: "warning", checked: v, disabled: false, on_change: toggle_airing,
                            hint: "Her 3 saatte bir yayındaki animeleri Kitsu'dan kontrol edip yeni bölümde herkese bildirim yazar. Varsayılan kapalıdır; açılana kadar arka planda hiçbir şey çalışmaz." }
                    }
                }
            }
            if on {
                div { class: "row gap-2 pf-gap-top-s",
                    Button { id: "push-test", label: "Deneme bildirimi gönder", onclick: test_push }
                }
            }
        }
    }
}

// ---------- eklenti anahtarları ----------

#[component]
fn TokensCard() -> Element {
    let auth = use_auth();
    let mut ui = use_ui();
    let mut tokens = use_signal(|| None::<Vec<ApiTokenInfo>>);
    let mut new_token = use_signal(|| None::<String>);
    let mut confirm_self = use_signal(|| None::<i64>);
    let current = auth.current_token_id();

    let load_auth = auth.clone();
    use_hook(move || {
        let auth = load_auth.clone();
        spawn(async move {
            match auth.api.tokens().await {
                Ok(list) => tokens.set(Some(list)),
                Err(e) => {
                    auth.handle_error(&e);
                    tokens.set(Some(Vec::new()));
                }
            }
        });
    });

    let create_auth = auth.clone();
    let create = move |_| {
        let auth = create_auth.clone();
        spawn(async move {
            match auth.api.create_token("Tarayıcı eklentisi").await {
                Ok(t) => {
                    new_token.set(Some(t.token));
                    if let Ok(list) = auth.api.tokens().await {
                        tokens.set(Some(list));
                    }
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error("Anahtar oluşturulamadı");
                }
            }
        });
    };
    let revoke_auth = auth.clone();
    let revoke = use_callback(move |id: i64| {
        let auth = revoke_auth.clone();
        spawn(async move {
            match auth.api.revoke_token(id).await {
                Ok(()) => {
                    if Some(id) == auth.current_token_id() {
                        auth.token_revoked();
                        return;
                    }
                    let list = tokens.peek().clone().unwrap_or_default();
                    tokens.set(Some(list.into_iter().filter(|t| t.id != id).collect()));
                    ui.success("Anahtar iptal edildi");
                }
                Err(e) => {
                    auth.handle_error(&e);
                    ui.error("Anahtar iptal edilemedi");
                }
            }
        });
    });

    rsx! {
        div { class: "pf-card", id: "profile-tokens",
            SectionTitle { icon: IconName::Key, tone: "accent", title: "Eklenti anahtarları",
                extra: rsx! { Button { id: "token-new", label: "Yeni anahtar", onclick: create } },
            }
            span { class: "pf-hint pf-gap-bottom", "Tarayıcı eklentisi Configs sekmesinden giriş yapınca kendi anahtarını alır. Kaybolan bir cihazın anahtarını buradan iptal edebilirsin." }
            if let Some(t) = new_token() {
                div { class: "pf-newtoken", id: "token-created",
                    div { class: "col gap-1 pf-fill",
                        span { class: "pf-newtoken-title", "Bu anahtar yalnızca şimdi gösteriliyor:" }
                        span { class: "pf-newtoken-code", id: "token-value", "{t}" }
                    }
                    Tooltip { text: "Kopyala", placement: TooltipPlacement::Top,
                        IconButton { icon: IconName::Copy, label: "Kopyala", onclick: move |_| {
                            if copy_text(&t) { ui.success("Kopyalandı") } else { ui.error("Panoya kopyalanamadı") }
                        } }
                    }
                }
            }
            match tokens() {
                None => rsx! { div { class: "skeleton pf-token-sk" } },
                Some(list) if list.is_empty() => rsx! { span { class: "pf-muted", "Henüz anahtar yok." } },
                Some(list) => rsx! {
                    div { class: "col gap-2", id: "token-list",
                        for t in list {
                            {
                                let id = t.id;
                                let mine = Some(id) == current;
                                let created = token_date(Some(&t.created_at));
                                let used = token_date(t.last_used_at.as_deref());
                                rsx! {
                                    div { key: "{id}", class: "pf-token",
                                        div { class: "col gap-1 pf-fill",
                                            div { class: "row gap-2",
                                                span { class: "pf-token-name ellipsis", "{t.name}" }
                                                if mine { span { class: "pf-this-device", "Bu bilgisayar" } }
                                            }
                                            span { class: "pf-token-meta", "Oluşturuldu {created} · Son kullanım {used}" }
                                        }
                                        Button { label: "İptal et", variant: ButtonVariant::Danger, onclick: move |_| {
                                            if mine { confirm_self.set(Some(id)) } else { revoke(id) }
                                        } }
                                    }
                                }
                            }
                        }
                    }
                },
            }
            if let Some(id) = confirm_self() {
                ConfirmationDialog {
                    title: "Bu bilgisayarın anahtarı",
                    message: "Bu anahtar şu an kullandığın masaüstü oturumuna ait. İptal edersen oturum kapanır ve yeniden giriş yapman gerekir.",
                    confirm_label: "İptal et ve çıkış yap",
                    destructive: true,
                    on_confirm: move |_| { confirm_self.set(None); revoke(id) },
                    on_cancel: move |_| confirm_self.set(None),
                }
            }
        }
    }
}

// ---------- görünüm ----------

#[component]
fn AppearanceCard() -> Element {
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mode = prefs.read().theme_mode;
    let accent = prefs.read().accent.clone();
    let modes = [(ThemeMode::Dark, "Karanlık", IconName::Moon, "mode-dark"), (ThemeMode::Light, "Aydınlık", IconName::Sun, "mode-light")];
    rsx! {
        div { class: "pf-card", id: "profile-appearance",
            SectionTitle { title: "Görünüm" }
            div { class: "col gap-4",
                div { class: "row gap-2",
                    for (m, label, icon, id) in modes {
                        div { key: "{id}", id, class: if m == mode { "pf-mode active" } else { "pf-mode" }, role: "button",
                            aria_pressed: if m == mode { "true" } else { "false" },
                            onclick: move |_| if prefs.peek().theme_mode != m { prefs.write().theme_mode = m },
                            Icon { name: icon, class: "icon-s".to_string() }
                            span { "{label}" }
                        }
                    }
                }
                div { class: "col gap-2",
                    span { class: "pf-hint", "Vurgu rengi" }
                    div { class: "pf-swatches", id: "accent-swatches",
                        for c in ACCENT_COLORS.iter() {
                            {
                                let active = c.id == accent;
                                let id = c.id;
                                rsx! {
                                    Tooltip { key: "{id}", text: c.name, placement: TooltipPlacement::Top,
                                        div { id: "accent-{id}", class: if active { "pf-swatch active" } else { "pf-swatch" }, role: "button", aria_label: c.name,
                                            style: "background: {c.hex};",
                                            onclick: move |_| if prefs.peek().accent != id { prefs.write().accent = id.to_string() },
                                            if active { Icon { name: IconName::Check, class: "icon-s".to_string() } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------- şifre ----------

#[component]
fn PasswordCard(profile: Signal<User>) -> Element {
    let auth = use_auth();
    let mut current = use_signal(String::new);
    let mut next = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut status = use_signal(|| None::<Status>);
    let mut forgot = use_signal(|| false);

    let save_auth = auth.clone();
    let save = use_callback(move |_: ()| {
        if *saving.peek() || current.peek().is_empty() || next.peek().is_empty() {
            return;
        }
        status.set(None);
        if let Err(msg) = validate_password_change(&next.peek(), &confirm.peek()) {
            status.set(Some(Status::Err(msg.into())));
            return;
        }
        let update =
            ProfileUpdate { password: Some(next.peek().clone()), current_password: Some(current.peek().clone()), ..Default::default() };
        saving.set(true);
        let auth = save_auth.clone();
        spawn(async move {
            match auth.api.update_profile(&update).await {
                Ok(u) => {
                    profile.set(u.clone());
                    auth.set_user(u);
                    current.set(String::new());
                    next.set(String::new());
                    confirm.set(String::new());
                    status.set(Some(Status::Ok("Şifren değiştirildi".into())));
                }
                Err(e) => {
                    auth.handle_error(&e);
                    status.set(Some(Status::Err(e.user_message_or("Şifre değiştirilemedi"))));
                }
            }
            saving.set(false);
        });
    });
    let can = !current().is_empty() && !next().is_empty();
    let email = profile.read().email.clone();
    rsx! {
        div { class: "pf-card", id: "profile-password",
            SectionTitle { title: "Şifre değiştir" }
            div { class: "col gap-4",
                TextField { id: "pw-current", label: "Mevcut şifre", password: true, value: current(), on_input: move |v| current.set(v) }
                TextField { id: "pw-new", label: "Yeni şifre", password: true, value: next(), on_input: move |v| next.set(v) }
                TextField { id: "pw-confirm", label: "Yeni şifre (tekrar)", password: true, value: confirm(), on_input: move |v| confirm.set(v), on_enter: move |_| save(()) }
            }
            match status() {
                Some(Status::Ok(t)) => rsx! { div { class: "pf-status", Alert { text: t, success: true } } },
                Some(Status::Err(t)) => rsx! { div { class: "pf-status", Alert { text: t } } },
                None => rsx! {},
            }
            div { class: "pf-actions between",
                span { class: "pf-link muted", id: "pw-forgot", role: "button", onclick: move |_| forgot.set(true), "Şifremi unuttum" }
                Button { id: "pw-save", label: "Şifreyi değiştir", variant: ButtonVariant::Primary, disabled: !can, loading: saving(), onclick: move |_| save(()) }
            }
            if forgot() {
                ForgotDialog { email, on_close: move |_| forgot.set(false) }
            }
        }
    }
}

/// "Şifremi unuttum": hesabın e-postasına sıfırlama bağlantısı (web `/forgot-password` ile aynı uç)
#[component]
fn ForgotDialog(email: String, on_close: EventHandler<()>) -> Element {
    let auth: Auth = use_auth();
    let mut value = use_signal(|| email.clone());
    let mut busy = use_signal(|| false);
    let mut result = use_signal(|| None::<Status>);
    let send = use_callback(move |_: ()| {
        if *busy.peek() {
            return;
        }
        let e = value.peek().trim().to_string();
        if !crate::api::auth::is_email(&e) {
            result.set(Some(Status::Err("Geçerli bir e-posta adresi gir".into())));
            return;
        }
        busy.set(true);
        result.set(None);
        let auth = auth.clone();
        spawn(async move {
            match auth.api.forgot_password(&e).await {
                Ok(msg) => result.set(Some(Status::Ok(msg))),
                Err(err) => result.set(Some(Status::Err(err.user_message_or("E-posta gönderilemedi")))),
            }
            busy.set(false);
        });
    });
    rsx! {
        Modal { title: "Şifremi unuttum", size: ModalSize::Small, id: "forgot-dialog", on_close: move |_| on_close.call(()),
            footer: rsx! {
                Button { label: "Kapat", variant: ButtonVariant::Ghost, onclick: move |_| on_close.call(()) }
                Button { id: "forgot-send", label: "Bağlantı gönder", variant: ButtonVariant::Primary, loading: busy(), onclick: move |_| send(()) }
            },
            div { class: "col gap-4",
                span { class: "pf-hint", "Şifreni sıfırlaman için e-posta adresine bir bağlantı göndereceğiz. Bağlantı web sitesinde açılır." }
                TextField { id: "forgot-email", label: "E-posta", value: value(), on_input: move |v| value.set(v), on_enter: move |_| send(()) }
                match result() {
                    Some(Status::Ok(t)) => rsx! { Alert { text: t, success: true } },
                    Some(Status::Err(t)) => rsx! { Alert { text: t } },
                    None => rsx! {},
                }
            }
        }
    }
}

pub const CSS: &str = r#"
.profile-page { flex-grow: 1; min-height: 0; overflow-y: auto; }
.profile-inner { max-width: 1180px; margin: 0 auto; padding: var(--space-4) var(--space-6) 48px; display: flex; flex-direction: column; gap: 24px; }
.pf-card { padding: 24px; border-radius: 16px; background: var(--surface-1); border: 1px solid var(--hairline); display: flex; flex-direction: column; animation: k-rise-in var(--motion-base) ease-out; }
.pf-hero { flex-direction: row; align-items: center; gap: 20px; flex-wrap: wrap;
  background: radial-gradient(120% 160% at 0% 0%, rgba(139, 124, 246, 0.25) 0%, rgba(139, 124, 246, 0) 55%), var(--surface-1); }
.pf-hero-main { flex: 1 1 200px; min-width: 200px; display: flex; flex-direction: column; }
.pf-hero-name { font-size: 24px; font-weight: 700; letter-spacing: -0.02em; color: var(--text); }
.pf-hero-handle { display: flex; align-items: center; gap: 8px; color: var(--text-muted); font-size: 14px; }
.pf-admin { padding: 1px 6px; border-radius: 6px; font-size: 11px; font-weight: 600; color: var(--accent-soft); background: var(--accent-wash); }
.pf-hero-bio { margin-top: 6px; font-size: 13.5px; color: var(--text); white-space: pre-wrap; }
.pf-hero-since { margin-top: 4px; font-size: 12.5px; color: var(--text-faint); }
.pf-stats { display: flex; gap: 32px; }
.pf-stat { display: flex; flex-direction: column; align-items: center; }
.pf-stat-value { font-size: 24px; font-weight: 700; letter-spacing: -0.02em; color: var(--text); }
.pf-stat-label { font-size: 11.5px; color: var(--text-muted); }
.pf-stat-sk { width: 40px; height: 30px; margin: 2px 0; }
.pf-section-title { display: flex; align-items: center; gap: 8px; margin-bottom: 16px; }
.pf-section-text { flex: 1 1 0px; font-weight: 700; font-size: 16px; color: var(--text); }
.pf-section-icon { display: flex; color: var(--accent); }
.pf-section-icon.warning { color: var(--warning); }
.pf-section-icon.pink { color: #EC70A6; }
.pf-muted { color: var(--text-muted); font-size: 13.5px; }
.pf-faint { color: var(--text-faint); font-size: 13.5px; }
.pf-hint { color: var(--text-muted); font-size: 12.5px; }
.pf-error { color: var(--danger); font-size: 13.5px; margin-bottom: 12px; }
.pf-link { font-size: 13px; cursor: pointer; color: var(--accent-soft); }
.pf-link.muted { color: var(--text-muted); }
.pf-link:hover { text-decoration: underline; }
.pf-cover-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); gap: 16px; }
.pf-cover-grid.dim { opacity: 0.5; }
.pf-cover-sk { aspect-ratio: 2 / 3; border-radius: 10px; }
.pf-cover-card { min-width: 0; display: flex; flex-direction: column; cursor: pointer; }
.pf-cover { position: relative; aspect-ratio: 2 / 3; border-radius: 10px; overflow: hidden; background: var(--surface-2);
  box-shadow: 0 10px 24px rgba(0, 0, 0, 0.4); border: 1px solid rgba(255, 255, 255, 0.06); }
.pf-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.pf-cover-card:hover .pf-cover { border-color: rgba(139, 124, 246, 0.6); }
.pf-rank { position: absolute; top: 6px; left: 6px; min-width: 24px; height: 24px; padding: 0 4px; border-radius: 6px; display: flex; align-items: center; justify-content: center;
  font-size: 12px; font-weight: 800; color: #ECEAF2; background: rgba(0, 0, 0, 0.6); }
.pf-rank.podium { color: #1A1300; background: var(--warning); }
.pf-cover-score { position: absolute; right: 6px; bottom: 6px; }
.pf-score { min-width: 42px; height: 28px; padding: 0 8px; border-radius: 8px; display: flex; align-items: center; justify-content: center;
  font-weight: 700; font-size: 13.5px; background: rgba(14, 15, 19, 0.82); border: 1px solid; }
.pf-cover-name { margin-top: 6px; font-weight: 600; font-size: 13px; color: var(--text); }
.disc-card { cursor: default; }
.disc-score { position: absolute; right: 6px; bottom: 6px; min-width: 34px; height: 24px; padding: 0 6px; border-radius: 7px; display: flex; align-items: center; justify-content: center;
  font-size: 12px; font-weight: 700; background: rgba(0, 0, 0, 0.7); }
.disc-sequel { position: absolute; left: 6px; top: 6px; padding: 2px 6px; border-radius: 6px; font-size: 11px; font-weight: 700; color: #0E0F13; background: #EC70A6; }
.disc-actions { position: absolute; left: 0; right: 0; bottom: 0; display: flex; justify-content: center; gap: 4px; padding: 6px 0; opacity: 0;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.85), rgba(0, 0, 0, 0)); }
.disc-card:hover .disc-actions { opacity: 1; }
.disc-act { width: 28px; height: 28px; border-radius: 14px; display: flex; align-items: center; justify-content: center; color: #fff; background: rgba(0, 0, 0, 0.5); cursor: pointer; }
.disc-act:hover { background: rgba(0, 0, 0, 0.8); }
.disc-act.done { color: var(--success); cursor: default; }
.disc-meta { font-size: 11px; color: var(--text-faint); }
.disc-reason { margin-top: 2px; font-size: 11.5px; line-height: 1.35; color: var(--text-muted); }
.pf-disc-head { display: flex; align-items: center; gap: 12px; margin-bottom: 16px; }
.pf-disc-intro { flex: 1 1 220px; min-width: 220px; color: var(--text-muted); font-size: 13px; }
.wheel-layout { display: flex; gap: 24px; align-items: flex-start; }
.wheel-box { position: relative; width: 300px; height: 314px; flex-shrink: 0; }
.wheel-pointer { position: absolute; top: 0; left: 138px; z-index: 2; color: var(--text); }
.wheel-rotor { position: absolute; top: 14px; left: 0; width: 300px; height: 300px; }
.wheel-label { position: absolute; height: 16px; line-height: 16px; text-align: right; font-weight: 600; color: #fff; white-space: nowrap; overflow: hidden; pointer-events: none; }
.wheel-empty { position: absolute; left: 0; right: 0; top: 142px; text-align: center; font-size: 12px; color: var(--text-muted); }
.wheel-spin { position: absolute; top: 127px; left: 113px; width: 74px; height: 74px; border-radius: 37px; z-index: 3; display: flex; align-items: center; justify-content: center;
  font-weight: 800; font-size: 13.5px; color: var(--on-accent); background: var(--accent); cursor: pointer;
  box-shadow: 0 0 0 6px var(--surface-1), 0 10px 24px rgba(0, 0, 0, 0.5); }
.wheel-spin:hover { filter: brightness(1.08); }
.wheel-spin.disabled { opacity: 0.6; cursor: default; }
.wheel-side { flex: 1 1 0px; min-width: 0; display: flex; flex-direction: column; gap: 16px; }
.wheel-genres { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 8px; max-height: 96px; overflow-y: auto; }
.wheel-genre { height: 24px; padding: 0 9px; border-radius: 12px; display: flex; align-items: center; font-size: 12px; font-weight: 500; cursor: pointer;
  color: var(--text-muted); background: rgba(255, 255, 255, 0.04); border: 1px solid var(--hairline); }
.wheel-genre:hover { color: var(--text); }
.wheel-clear { margin-top: 6px; align-self: flex-start; }
.wheel-winner { display: flex; gap: 16px; padding: 12px; border-radius: 12px; border: 1px solid rgba(139, 124, 246, 0.35); background: rgba(139, 124, 246, 0.08); animation: k-rise-in 250ms ease-out; }
.wheel-winner-cover { width: 84px; flex-shrink: 0; aspect-ratio: 2 / 3; border-radius: 8px; overflow: hidden; background: var(--surface-2); }
.wheel-winner-cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
.wheel-kicker { font-size: 11px; letter-spacing: 0.06em; color: var(--text-muted); }
.wheel-winner-name { font-weight: 800; font-size: 16.5px; line-height: 1.25; color: var(--text); }
.wheel-star { display: flex; align-items: center; gap: 2px; color: #FBBF24; font-weight: 700; }
.pf-columns { display: flex; gap: 24px; align-items: flex-start; }
.pf-col { flex: 1 1 0px; min-width: 0; display: flex; flex-direction: column; gap: 24px; }
.pf-fill { flex: 1 1 0px; min-width: 0; }
.pf-two { display: flex; gap: 16px; }
.pf-two > * { flex: 1 1 0px; min-width: 0; }
.pf-avatar-row { margin-bottom: 16px; }
.pf-status { margin-top: 16px; }
.pf-actions { display: flex; align-items: center; margin-top: 20px; }
.pf-actions.end { justify-content: flex-end; }
.pf-actions.between { justify-content: space-between; }
.pf-switch-row { display: flex; align-items: center; gap: 12px; }
.pf-switch-text { flex: 1 1 0px; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
.pf-switch-label { font-weight: 600; font-size: 14px; color: var(--text); }
.pf-switch-hint { font-size: 12.5px; color: var(--text-muted); line-height: 1.4; }
.pf-gap-top { margin-top: 16px; }
.pf-gap-top-s { margin-top: 10px; }
.pf-gap-bottom { margin-bottom: 12px; }
.pf-newtoken { display: flex; align-items: center; gap: 8px; padding: 10px 12px; margin-bottom: 12px; border-radius: 10px;
  color: var(--success); background: rgba(76, 195, 138, 0.1); border: 1px solid rgba(76, 195, 138, 0.3); }
.pf-newtoken-title { font-size: 12.5px; }
.pf-newtoken-code { font-family: "Cascadia Mono", "Consolas", "DejaVu Sans Mono", monospace; font-size: 12px; color: var(--text); word-break: break-all; }
.pf-token-sk { height: 48px; border-radius: 10px; }
.pf-token { display: flex; align-items: center; gap: 12px; padding: 10px; border-radius: 10px; background: rgba(255, 255, 255, 0.03); border: 1px solid rgba(255, 255, 255, 0.05); }
.pf-token-name { font-weight: 600; font-size: 13.5px; color: var(--text); }
.pf-token-meta { font-size: 11.5px; color: var(--text-muted); }
.pf-this-device { flex-shrink: 0; padding: 1px 6px; border-radius: 6px; font-size: 10.5px; font-weight: 600; color: var(--accent-soft); background: var(--accent-wash); }
.pf-mode { flex: 1 1 0px; height: 42px; display: flex; align-items: center; justify-content: center; gap: 8px; border-radius: 10px; cursor: pointer;
  font-weight: 600; font-size: 14px; color: var(--text-muted); border: 1px solid var(--hairline); }
.pf-mode:hover { color: var(--text); }
.pf-mode.active { color: var(--accent-soft); border-color: var(--accent); background: var(--accent-wash); }
.pf-swatches { display: flex; flex-wrap: wrap; gap: 8px; }
.pf-swatch { width: 40px; height: 40px; border-radius: 10px; display: flex; align-items: center; justify-content: center; color: #0B0D12; cursor: pointer; }
.pf-swatch:hover { transform: scale(1.08); }
.pf-swatch.active { outline: 2px solid var(--text); outline-offset: 2px; }
@media (max-width: 1099px) { .pf-columns { flex-direction: column; align-items: stretch; } .wheel-layout { flex-direction: column; align-items: center; } .wheel-side { width: 100%; } }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn a(id: i64, in_list: bool, watched: i64, total: i64, score: f64, genre: &str) -> Anime {
        Anime {
            id,
            name: format!("A{id}"),
            in_my_list: in_list,
            watch_status: watched,
            total_episodes: total,
            score,
            genre: genre.into(),
            ..Default::default()
        }
    }

    #[test]
    fn stats_like_web() {
        let cat = vec![
            a(1, true, 12, 12, 90.0, ""),
            a(2, true, 3, 12, 0.0, ""),
            a(3, true, 0, 12, 81.0, ""),
            a(4, false, 12, 12, 70.0, ""),
            a(5, true, 0, 0, 0.0, ""),
        ];
        let s = profile_stats(&cat);
        assert_eq!(s, ProfileStats { total: 3, completed: 1, avg: 85.5 });
        assert_eq!(js_number(85.5), "85.5");
        assert_eq!(js_number(85.0), "85");
        assert_eq!(profile_stats(&[]).avg, 0.0);
    }

    #[test]
    fn wheel_pool_and_genre_filter() {
        let cat = [
            a(1, true, 12, 12, 0.0, "Action, Drama"),
            a(2, true, 5, 12, 0.0, "Action"),
            a(3, true, 24, 24, 0.0, "Comedy, Action"),
            a(4, false, 1, 1, 0.0, "Comedy"),
        ];
        let pool: Vec<Anime> = cat.iter().filter(|x| finished(x)).cloned().collect();
        assert_eq!(pool.iter().map(|x| x.id).collect::<Vec<_>>(), vec![1, 3]);
        let opts = genre_options(&pool);
        assert_eq!(opts[0], (genre_label("Action").to_string(), 2));
        assert_eq!(opts.len(), 3);
        let f = filter_by_genres(&pool, &[genre_label("Comedy").to_string()]);
        assert_eq!(f.iter().map(|x| x.id).collect::<Vec<_>>(), vec![3]);
        assert_eq!(filter_by_genres(&pool, &[]).len(), 2);
    }

    #[test]
    fn spin_lands_on_chosen_segment() {
        for n in 1..=12 {
            for k in 0..n {
                for j in [0.0, 0.25, 0.5, 0.99] {
                    let to = spin_target(123.4, k, n, j);
                    assert!(to >= 360.0 * 6.0, "en az 6 tur");
                    assert_eq!(segment_at_pointer(to, n), k, "n={n} k={k} j={j}");
                }
            }
        }
    }

    #[test]
    fn easing_hits_ends_and_is_monotonic() {
        let e = |t| cubic_bezier(0.12, 0.8, 0.18, 1.0, t);
        assert!(e(0.0).abs() < 1e-6 && (e(1.0) - 1.0).abs() < 1e-6);
        let mut prev = 0.0;
        for i in 1..=100 {
            let v = e(i as f64 / 100.0);
            assert!(v >= prev - 1e-9);
            prev = v;
        }
        assert!(e(0.3) > 0.7, "hızlı başlayıp yavaşlar");
    }

    #[test]
    fn dates_and_labels() {
        assert!(member_since("2024-12-01T10:00:00.000Z").unwrap().ends_with("2024 tarihinden beri üye"));
        assert!(member_since("").is_none());
        assert_eq!(token_date(None), "hiç");
        let d = token_date(Some("2026-03-05 10:07:00"));
        assert!(d.contains("Mar 2026"), "{d}");
        assert_eq!(short("Shingeki no Kyojin", 12), "Shingeki no…");
        assert_eq!(hsl_hex(0.0, 1.0, 0.5), "#FF0000");
        assert!(wedge_path(0, 4).starts_with("M 0 0 L 0.000 -140.000"));
    }
}
