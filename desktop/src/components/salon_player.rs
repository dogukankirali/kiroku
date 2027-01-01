//! Salon oynatıcısı (web `components/salon/SalonPlayer.tsx`): oynat/duraklat, ses, zaman çizgisinde
//! sürükleme, hız, altyazı, mini oynatıcı, sinema modu, tam ekran ve klavye kısayolları
//! (boşluk/k, f, t, i, m, c, ←/→ ya da j/l, ↑/↓, 0–9, < >, n/p: sonraki/önceki bölüm).
//!
//! Görüntü, ses ve altyazı mpv'dedir (WebView yok). Dosyanın içindeki ses ve altyazı izleri
//! web'de ffmpeg'li sunucu ister; burada mpv izleri kendisi okur ve doğrudan değiştirir, bu yüzden
//! web'in "uyumlu mod" ve yeniden akıtma yolları gerekmez.
//!
//! Mini oynatıcı (web: tarayıcının resim içinde resim penceresi) masaüstünde pencerenin kendisini
//! küçük, her zaman üstte bir oynatıcıya çevirir; tekrar basınca eski boyutuna döner.

use std::collections::VecDeque;
use std::sync::Arc;

use dioxus::prelude::*;
use dioxus_native::winit::monitor::Fullscreen;
use dioxus_native::winit::window::{Window, WindowLevel};

use crate::components::icon::{Icon, IconName};
use crate::components::video::{PlayerRef, VideoSurface};
use crate::native::mpv::{MpvEvent, Player, Track};
use crate::state::prefs::{LocalPrefs, SalonPrefs, SubStyle};
use crate::utils::time::sleep_ms;
use crate::video_library::redact;

/// Mini oynatıcı açıkken pencere boyutu tercihlere yazılmaz (bkz. `native::window`)
pub static MINI_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
const TICK_MS: u64 = 100;
const IDLE_MS: u64 = 2500;
const DIAG_LINES: usize = 80;

/// "1:05" ya da "1:02:03" (web `formatDuration`)
pub fn format_duration(time: f64) -> String {
    if !time.is_finite() || time < 0.0 {
        return "0:00".into();
    }
    let t = time as u64;
    let (h, m, s) = (t / 3600, (t / 60) % 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// ISO 639 kodu → Türkçe dil adı (web `langName`, `Intl.DisplayNames("tr")`)
pub fn lang_name(code: &str) -> String {
    let name = match lang3(code).as_str() {
        "jpn" => "Japonca",
        "eng" => "İngilizce",
        "tur" => "Türkçe",
        "ger" => "Almanca",
        "fre" => "Fransızca",
        "spa" => "İspanyolca",
        "por" => "Portekizce",
        "ita" => "İtalyanca",
        "rus" => "Rusça",
        "kor" => "Korece",
        "chi" => "Çince",
        "ara" => "Arapça",
        "ind" => "Endonezce",
        "pol" => "Lehçe",
        "dut" => "Felemenkçe",
        "tha" => "Tayca",
        "vie" => "Vietnamca",
        "hin" => "Hintçe",
        _ => "",
    };
    if !name.is_empty() {
        name.to_string()
    } else if code.is_empty() || code == "und" {
        "Bilinmiyor".into()
    } else {
        code.to_uppercase()
    }
}

/// Dil kodlarını tek biçime getirir: "tr" / "tur" / "TUR" → "tur", "de" / "deu" → "ger"
pub fn lang3(code: &str) -> String {
    let c = code.trim().to_lowercase();
    let m = match c.as_str() {
        "ja" | "jp" => "jpn",
        "en" => "eng",
        "tr" => "tur",
        "de" | "deu" => "ger",
        "fr" | "fra" => "fre",
        "es" => "spa",
        "pt" => "por",
        "it" => "ita",
        "ru" => "rus",
        "ko" => "kor",
        "zh" | "zho" => "chi",
        "ar" => "ara",
        "id" => "ind",
        "pl" => "pol",
        "nl" | "nld" => "dut",
        "th" => "tha",
        "vi" => "vie",
        "hi" => "hin",
        other => return other.to_string(),
    };
    m.to_string()
}

/// İz adı: "Japonca · Yorumlu (zorunlu)" (web `trackLabel`)
pub fn track_label(t: &Track) -> String {
    if t.kind == "sub" && t.external {
        return "Dosyanın yanındaki altyazı".into();
    }
    let lang = lang_name(&t.lang);
    let extra =
        if !t.title.is_empty() && t.title.to_lowercase() != lang.to_lowercase() { format!(" · {}", t.title) } else { String::new() };
    let image = if t.kind == "sub" && t.is_image_sub() { " · resim" } else { "" };
    format!("{lang}{extra}{image}{}", if t.forced { " (zorunlu)" } else { "" })
}

/// Açılışta seçilecek ses izi: tercih edilen dildeki, yoksa dosyanın varsayılanı (web `initialAudio`)
pub fn initial_audio(tracks: &[Track], prefs: &SalonPrefs) -> Option<i64> {
    let audio: Vec<&Track> = tracks.iter().filter(|t| t.kind == "audio").collect();
    let wanted = (!prefs.audio_lang.is_empty()).then(|| audio.iter().find(|a| lang3(&a.lang) == lang3(&prefs.audio_lang))).flatten();
    wanted.or_else(|| audio.iter().find(|a| a.default)).or(audio.first()).map(|t| t.id)
}

/// Açılışta seçilecek altyazı (web `initialSub`): tercih "off" ise kapalı; tercih edilen dilde
/// (yoksa Türkçe) tam altyazı, yoksa o dilde herhangi biri, yoksa dosyanın yanındaki, yoksa
/// dosyanın varsayılan tam altyazısı, yoksa kapalı.
pub fn initial_sub(tracks: &[Track], prefs: &SalonPrefs) -> Option<i64> {
    if prefs.sub_lang == "off" {
        return None;
    }
    let lang = if prefs.sub_lang.is_empty() { "tur".to_string() } else { lang3(&prefs.sub_lang) };
    let embedded: Vec<&Track> = tracks.iter().filter(|t| t.kind == "sub" && !t.external).collect();
    let full = |t: &&&Track| !t.forced && !["sign", "song", "şarkı"].iter().any(|w| t.title.to_lowercase().contains(w));
    let wanted = embedded.iter().find(|t| lang3(&t.lang) == lang && full(t)).or_else(|| embedded.iter().find(|t| lang3(&t.lang) == lang));
    if let Some(t) = wanted {
        return Some(t.id);
    }
    if let Some(t) = tracks.iter().find(|t| t.kind == "sub" && t.external) {
        return Some(t.id);
    }
    embedded.iter().find(|t| t.default && full(t)).map(|t| t.id)
}

/// Web `SUB_COLORS`
const SUB_COLORS: [(&str, &str); 3] = [("Beyaz", "#ffffff"), ("Sarı", "#ffe14d"), ("Yeşil", "#7dff9b")];

fn clamp_num(n: f64, lo: f64, hi: f64) -> f64 {
    ((n * 100.0).round() / 100.0).clamp(lo, hi)
}

/// mpv `sub-pos` değeri: 100 ekranın altı; web'in varsayılanı (alttan %6) mpv'nin varsayılan kenar
/// boşluğuna denk. `lift` (yüzde) denetimler görünürken altyazıyı onların üstüne çıkarır (web `lifted`).
pub fn sub_pos(bottom: f64, lift: f64) -> i64 {
    (100.0 - (bottom - 6.0) - lift).clamp(0.0, 100.0).round() as i64
}

/// Altyazı görünümü → mpv seçenekleri (yazı tabanlı altyazılar; ASS kendi biçemini korur)
fn apply_sub_style(player: &Player, s: &SubStyle) {
    let m = &player.mpv;
    let _ = m.set("sub-scale", &format!("{:.2}", s.size));
    let _ = m.set("sub-pos", &sub_pos(s.bottom, 0.0).to_string());
    let _ = m.set("sub-color", &s.color);
    let _ = m.set("sub-back-color", &format!("0.0/0.0/0.0/{:.2}", s.bg));
    // mpv 0.38+: arka plan kutusu; eski sürümlerde bu seçenek yok (yok sayılır)
    let _ = m.set("sub-border-style", if s.bg > 0.0 { "background-box" } else { "outline-and-shadow" });
}

#[derive(Clone, Copy, PartialEq)]
struct Rect {
    x: f64,
    w: f64,
}

impl Rect {
    fn fraction(&self, client_x: f64) -> f64 {
        if self.w <= 0.0 { 0.0 } else { ((client_x - self.x) / self.w).clamp(0.0, 1.0) }
    }
}

#[derive(Clone, PartialEq)]
struct Badge {
    key: u64,
    text: String,
}

/// Pencereyi mini oynatıcıya çevirmeden önceki hâli
#[derive(Clone, Copy)]
struct SavedWindow {
    size: dioxus_native::winit::dpi::PhysicalSize<u32>,
    maximized: bool,
}

#[component]
pub fn SalonPlayer(
    /// mpv'ye verilecek adres (yerel dosya yolu ya da sunucu adresi)
    src: String,
    /// Dosyanın yanındaki altyazının adresi
    #[props(default)]
    subtitle: Option<String>,
    #[props(default, into)] title: String,
    /// Kalınan saniye (5 sn'den fazlaysa ve sona 10 sn'den yakın değilse oradan açılır)
    #[props(default)]
    start_at: f64,
    theater: bool,
    on_theater: EventHandler<bool>,
    #[props(default)] on_progress: EventHandler<(f64, f64)>,
    #[props(default)] on_ended: EventHandler<()>,
    /// `Some(None)`: düğme görünür ama devre dışı (web `onPrev === null`)
    #[props(default)]
    on_prev: Option<Option<EventHandler<()>>>,
    #[props(default)] on_next: Option<Option<EventHandler<()>>>,
    #[props(default)] on_find_subtitles: Option<EventHandler<()>>,
) -> Element {
    let mut prefs: Signal<LocalPrefs> = use_context();
    let mut ui = crate::state::ui::use_ui();
    let window: Option<Arc<dyn Window>> = use_hook(try_consume_context::<Arc<dyn Window>>);

    let player = use_hook(|| {
        Player::new(&[
            ("sub-auto", "no"),
            ("audio-file-auto", "no"),
            ("osd-level", "0"),
            ("ytdl", "no"),
            ("audio-client-name", "Kiroku"),
            ("hwdec", "no"),
        ])
    });
    let init_prefs = use_hook(|| prefs.peek().salon.clone());

    let mut paused = use_signal(|| false);
    let mut volume = use_signal(|| init_prefs.volume.clamp(0.0, 1.0));
    let mut muted = use_signal(|| false);
    let mut time = use_signal(|| 0.0f64);
    let mut duration = use_signal(|| 0.0f64);
    let mut buffered = use_signal(|| 0.0f64);
    let mut preview = use_signal(|| 0.0f64);
    let mut hovering = use_signal(|| false);
    let mut scrubbing = use_signal(|| false);
    let mut was_paused = use_signal(|| false);
    let mut fullscreen = use_signal(|| false);
    let mut mini = use_signal(|| None::<SavedWindow>);
    let mut captions = use_signal(|| init_prefs.captions);
    let mut speed = use_signal(|| 1.0f64);
    let mut idle = use_signal(|| false);
    let mut idle_gen = use_signal(|| 0u64);
    let mut skip = use_signal(|| None::<(f64, u64)>);
    let mut flash = use_signal(|| None::<Badge>);
    let mut busy = use_signal(|| true);
    let mut ready = use_signal(|| false);
    let mut menu = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut tracks = use_signal(Vec::<Track>::new);
    let mut aid = use_signal(|| None::<i64>);
    let mut sid = use_signal(|| None::<i64>);
    let mut sub_style = use_signal(|| init_prefs.sub_style.clone());
    let mut diag_open = use_signal(|| false);
    let mut diag_log = use_signal(VecDeque::<String>::new);
    let timeline_rect = use_signal(|| None::<Rect>);
    let mut timeline_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let volume_rect = use_signal(|| None::<Rect>);
    let mut volume_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut volume_drag = use_signal(|| false);
    let mut ended = use_signal(|| false);
    let mut added_sub = use_signal(|| None::<String>);
    let mut seq = use_signal(|| 0u64);
    let mut height = use_signal(|| 0.0f64);

    let mpv = player.as_ref().ok().cloned();

    // Açılış: dosyayı yükle (çizim bağlamı Player ile birlikte hazır)
    let load = mpv.clone();
    let load_src = src.clone();
    use_hook(move || {
        let Some(p) = load else { return };
        p.mpv.request_log("warn");
        let _ = p.mpv.set("volume", &format!("{}", (init_prefs.volume.clamp(0.0, 1.0) * 100.0).round()));
        let _ = p.mpv.set("sub-visibility", if init_prefs.captions { "yes" } else { "no" });
        apply_sub_style(&p, &init_prefs.sub_style);
        tracing::info!(file = %redact(&load_src).rsplit(['/', '\\']).next().unwrap_or(""), "Salon: dosya açılıyor");
        if let Err(e) = p.mpv.command(&["loadfile", &load_src]) {
            error.set(format!("Video açılamadı ({e})"));
        }
    });

    // Sonradan gelen (ör. "Altyazı bul" ile kaydedilen) yan altyazı eklenir
    let sub_player = mpv.clone();
    let sub_prop = subtitle.clone();
    use_effect(use_reactive!(|sub_prop| {
        let Some(p) = sub_player.clone() else { return };
        if !*ready.peek() || added_sub.peek().as_deref() == sub_prop.as_deref() {
            return;
        }
        if let Some(url) = sub_prop.clone()
            && p.mpv.command(&["sub-add", &url, "select", "Dosyanın yanındaki altyazı"]).is_ok()
        {
            added_sub.set(Some(url));
            tracks.set(p.mpv.tracks());
            sid.set(p.mpv.get("sid").and_then(|v| v.parse().ok()));
            captions.set(true);
            let _ = p.mpv.set("sub-visibility", "yes");
        }
    }));

    let mut push_diag = move |line: String| {
        let mut log = diag_log.write();
        log.push_back(line);
        while log.len() > DIAG_LINES {
            log.pop_front();
        }
    };

    // Olaylar ve durum (her 100 ms)
    let tick_player = mpv.clone();
    let tick_sub = subtitle.clone();
    use_future(move || {
        let p = tick_player.clone();
        let sub_url = tick_sub.clone();
        let start_at = start_at;
        async move {
            let Some(p) = p else { return };
            loop {
                for ev in p.mpv.poll_events() {
                    match ev {
                        MpvEvent::FileLoaded => {
                            let dur = p.mpv.get_f64("duration").unwrap_or(0.0);
                            if let Some(url) = &sub_url
                                && p.mpv.command(&["sub-add", url, "auto", "Dosyanın yanındaki altyazı"]).is_ok()
                            {
                                added_sub.set(Some(url.clone()));
                            }
                            let list = p.mpv.tracks();
                            let sp = prefs.peek().salon.clone();
                            let a = initial_audio(&list, &sp);
                            let s = initial_sub(&list, &sp);
                            if let Some(a) = a {
                                let _ = p.mpv.set("aid", &a.to_string());
                            }
                            let _ = p.mpv.set("sid", &s.map(|v| v.to_string()).unwrap_or_else(|| "no".into()));
                            aid.set(a);
                            sid.set(s);
                            tracks.set(list);
                            // Kalınan yere: ilk kare çözüldükten sonra (web `onLoadedData`)
                            if start_at > 5.0 && (dur <= 0.0 || start_at < dur - 10.0) {
                                let _ = p.mpv.command(&["seek", &format!("{start_at:.1}"), "absolute"]);
                            }
                            ready.set(true);
                            error.set(String::new());
                            push_diag(format!("dosya açıldı, süre {}", format_duration(dur)));
                        }
                        MpvEvent::Failed(e) => {
                            error.set(format!(
                                "Video açılamadı ({e}). Dosya bozuk ya da biçimi desteklenmiyor olabilir veya sunucuya ulaşılamıyor. Ayrıntı: ayarlar → Tanı bilgisi."
                            ));
                            push_diag(format!("hata: {e}"));
                            tracing::warn!(error = %e, "Salon: dosya açılamadı");
                        }
                        MpvEvent::Eof => {}
                        MpvEvent::Log(prefix, level, text) => {
                            let line = redact(&format!("[{level}] {prefix}: {text}"));
                            tracing::debug!(target: "mpv", "{line}");
                            push_diag(line);
                        }
                    }
                }
                let t = p.mpv.get_f64("time-pos").unwrap_or(0.0);
                let d = p.mpv.get_f64("duration").unwrap_or(0.0);
                let is_paused = p.mpv.get_flag("pause");
                let waiting = p.mpv.get_flag("paused-for-cache") || p.mpv.get_flag("seeking") || !*ready.peek();
                if *paused.peek() != is_paused {
                    paused.set(is_paused);
                }
                if *busy.peek() != (waiting && error.peek().is_empty()) {
                    busy.set(waiting && error.peek().is_empty());
                }
                if *duration.peek() != d {
                    duration.set(d);
                }
                if !*scrubbing.peek() && (t - *time.peek()).abs() > 0.05 {
                    time.set(t);
                }
                if d > 0.0 {
                    let cache = p.mpv.get_f64("demuxer-cache-time").unwrap_or(0.0);
                    let b = (cache / d).clamp(0.0, 1.0);
                    if (b - *buffered.peek()).abs() > 0.005 {
                        buffered.set(b);
                    }
                    if *ready.peek() && !is_paused {
                        on_progress.call((t, d));
                    }
                }
                // keep-open: dosya sonunda mpv duraklar ve "eof-reached" olur (web `onEnded`)
                let eof = p.mpv.get_flag("eof-reached");
                if eof && !*ended.peek() {
                    ended.set(true);
                    on_progress.call((d, d));
                    on_ended.call(());
                } else if !eof && *ended.peek() {
                    ended.set(false);
                }
                sleep_ms(TICK_MS).await;
            }
        }
    });

    // Denetimler görünürken altyazı onların üstüne çıkar (web `sub-overlay lifted`)
    let lift_player = mpv.clone();
    use_effect(move || {
        let shown = !(idle() && !paused() && !menu());
        let h = height();
        let bottom = sub_style.read().bottom;
        let Some(p) = &lift_player else { return };
        let lift = if shown && h > 0.0 { (84.0 / h * 100.0).min(30.0) } else { 0.0 };
        let _ = p.mpv.set("sub-pos", &sub_pos(bottom, lift).to_string());
        p.refresh(30);
    });

    // Kapanınca pencereyi eski hâline döndür
    let drop_window = window.clone();
    use_drop(move || {
        if let Some(w) = &drop_window {
            if w.fullscreen().is_some() {
                w.set_fullscreen(None);
            }
            if let Some(saved) = *mini.peek() {
                restore_window(w.as_ref(), saved);
            }
        }
    });

    // ---- eylemler ----
    let cmd_player = mpv.clone();
    let cmd = move |args: &[&str]| {
        if let Some(p) = &cmd_player {
            let _ = p.mpv.command(args);
            // Duraklatılmışken sarma/iz değişikliği: son kare kaçmasın (~0,5 sn yeniden çizim)
            p.refresh(30);
        }
    };
    let set_player = mpv.clone();
    let set_prop = move |name: &str, value: &str| {
        if let Some(p) = &set_player {
            let _ = p.mpv.set(name, value);
            p.refresh(30);
        }
    };

    let mut wake = move || {
        if *idle.peek() {
            idle.set(false);
        }
        let g = *idle_gen.peek() + 1;
        idle_gen.set(g);
        spawn(async move {
            sleep_ms(IDLE_MS).await;
            if *idle_gen.peek() == g {
                idle.set(true);
            }
        });
    };

    let toggle_play = {
        let cmd = cmd.clone();
        move || {
            menu.set(false);
            let n = *seq.peek() + 1;
            seq.set(n);
            flash.set(Some(Badge { key: n, text: if *paused.peek() { "play" } else { "pause" }.into() }));
            spawn(async move {
                sleep_ms(500).await;
                if flash.peek().as_ref().is_some_and(|f| f.key == n) {
                    flash.set(None);
                }
            });
            if *ended.peek() {
                cmd(&["seek", "0", "absolute"]);
            }
            cmd(&["cycle", "pause"]);
        }
    };

    let seek_to = {
        let cmd = cmd.clone();
        move |t: f64, exact: bool| {
            let d = *duration.peek();
            let target = if d > 1.0 { t.clamp(0.0, d - 0.1) } else { t.max(0.0) };
            time.set(target);
            cmd(&["seek", &format!("{target:.2}"), if exact { "absolute" } else { "absolute+keyframes" }]);
        }
    };

    let skip_by = {
        let cmd = cmd.clone();
        move |seconds: f64| {
            cmd(&["seek", &format!("{seconds}"), "relative"]);
            let n = *seq.peek() + 1;
            seq.set(n);
            let prev = *skip.peek();
            let total = match prev {
                Some((t, _)) if t.signum() == seconds.signum() => t + seconds,
                _ => seconds,
            };
            skip.set(Some((total, n)));
            spawn(async move {
                sleep_ms(650).await;
                if skip.peek().is_some_and(|s| s.1 == n) {
                    skip.set(None);
                }
            });
        }
    };

    let apply_volume = {
        let set_prop = set_prop.clone();
        move |v: f64, mute: bool| {
            let v = clamp_num(v, 0.0, 1.0);
            volume.set(v);
            muted.set(mute);
            set_prop("volume", &format!("{}", (v * 100.0).round()));
            set_prop("mute", if mute { "yes" } else { "no" });
            prefs.write().salon.volume = v;
        }
    };

    let change_speed = {
        let set_prop = set_prop.clone();
        move |dir: i32| {
            let cur = *speed.peek();
            let i = SPEEDS.iter().position(|s| (*s - cur).abs() < 1e-6).unwrap_or(2) as i32;
            let next = SPEEDS[((i + dir).rem_euclid(SPEEDS.len() as i32)) as usize];
            speed.set(next);
            set_prop("speed", &format!("{next}"));
        }
    };

    let toggle_captions = {
        let set_prop = set_prop.clone();
        move || {
            let on = !*captions.peek();
            captions.set(on);
            set_prop("sub-visibility", if on { "yes" } else { "no" });
            prefs.write().salon.captions = on;
        }
    };

    let fs_window = window.clone();
    let toggle_fullscreen = move || {
        let on = !*fullscreen.peek();
        if let Some(w) = &fs_window {
            if on {
                if let Some(saved) = mini.take() {
                    restore_window(w.as_ref(), saved);
                }
                w.set_fullscreen(Some(Fullscreen::Borderless(None)));
            } else {
                w.set_fullscreen(None);
            }
        }
        fullscreen.set(on);
    };

    let mini_window = window.clone();
    let toggle_mini = move || {
        let Some(w) = &mini_window else { return };
        if let Some(saved) = mini.take() {
            restore_window(w.as_ref(), saved);
            return;
        }
        if *fullscreen.peek() {
            w.set_fullscreen(None);
            fullscreen.set(false);
        }
        let saved = SavedWindow { size: w.surface_size(), maximized: w.is_maximized() };
        if saved.maximized {
            w.set_maximized(false);
        }
        w.set_window_level(WindowLevel::AlwaysOnTop);
        // Pencerenin en küçük boyutu (760×520) mini oynatıcıda kalkar, dönüşte geri gelir
        w.set_min_surface_size(None);
        let _ = w.request_surface_size(dioxus_native::winit::dpi::LogicalSize::new(480.0, 318.0).into());
        MINI_ACTIVE.store(true, std::sync::atomic::Ordering::Release);
        mini.set(Some(saved));
    };

    let choose_audio = {
        let set_prop = set_prop.clone();
        move |t: Track| {
            set_prop("aid", &t.id.to_string());
            aid.set(Some(t.id));
            prefs.write().salon.audio_lang = t.lang.clone();
            menu.set(false);
        }
    };

    let choose_sub = {
        let set_prop = set_prop.clone();
        move |t: Option<Track>| {
            match &t {
                None => {
                    set_prop("sid", "no");
                    sid.set(None);
                    captions.set(false);
                    prefs.write().salon.sub_lang = "off".into();
                }
                Some(t) => {
                    set_prop("sid", &t.id.to_string());
                    set_prop("sub-visibility", "yes");
                    sid.set(Some(t.id));
                    captions.set(true);
                    let mut p = prefs.write();
                    p.salon.captions = true;
                    if !t.external {
                        p.salon.sub_lang = t.lang.clone();
                    }
                }
            }
            menu.set(false);
        }
    };

    let style_player = mpv.clone();
    let change_style = use_callback(move |f: Box<dyn FnOnce(&mut SubStyle)>| {
        let mut s = sub_style.peek().clone();
        f(&mut s);
        if let Some(p) = &style_player {
            apply_sub_style(p, &s);
            p.refresh(30);
        }
        sub_style.set(s.clone());
        prefs.write().salon.sub_style = s;
    });

    let diag_player = mpv.clone();
    let diag_src = src.clone();
    let diag_text = move || -> String {
        let Some(p) = &diag_player else { return String::new() };
        let g = |k: &str| p.mpv.get(k).unwrap_or_else(|| "-".into());
        let mut lines = vec![
            format!("Kiroku Masaüstü {} · {}", env!("CARGO_PKG_VERSION"), g("mpv-version")),
            format!("dosya: {}", redact(&diag_src)),
            format!("kapsayıcı: {} · süre {}", g("file-format"), format_duration(*duration.peek())),
            format!(
                "görüntü: {} {}x{} {} fps · çözücü {}",
                g("video-codec"),
                g("width"),
                g("height"),
                g("container-fps"),
                g("hwdec-current")
            ),
            format!("ses: {} · {} · çıkış {}", g("audio-codec-name"), g("audio-params/samplerate"), g("current-ao")),
            format!("düşen kare: {} · gecikme kaynaklı: {}", g("frame-drop-count"), g("vo-delayed-frame-count")),
            format!("konum: {} · önbellek {} sn", format_duration(*time.peek()), g("demuxer-cache-time")),
            "--- olaylar ---".into(),
        ];
        lines.extend(diag_log.peek().iter().cloned());
        lines.join("\n")
    };

    // Klavye kısayolları (yazı alanlarında devre dışı)
    let mut key_toggle = toggle_play.clone();
    let mut key_fs = toggle_fullscreen.clone();
    let mut key_mini = toggle_mini.clone();
    let mut key_caps = toggle_captions.clone();
    let mut key_skip = skip_by.clone();
    let mut key_vol = apply_volume.clone();
    let mut key_speed = change_speed.clone();
    let mut key_seek = seek_to.clone();
    let onkeydown = move |e: KeyboardEvent| {
        if *ui.text_input_focused.peek() {
            return;
        }
        let m = e.modifiers();
        if m.ctrl() || m.meta() || m.alt() {
            return;
        }
        let handled = match e.key() {
            Key::Character(c) => match c.to_lowercase().as_str() {
                " " | "k" => {
                    key_toggle();
                    true
                }
                "f" => {
                    key_fs();
                    true
                }
                "t" => {
                    on_theater.call(!theater);
                    true
                }
                "i" => {
                    key_mini();
                    true
                }
                "m" => {
                    let v = *volume.peek();
                    let mute = !*muted.peek();
                    key_vol(v, mute);
                    true
                }
                "c" => {
                    key_caps();
                    true
                }
                "j" => {
                    key_skip(-10.0);
                    true
                }
                "l" => {
                    key_skip(10.0);
                    true
                }
                "<" => {
                    key_speed(-1);
                    true
                }
                ">" => {
                    key_speed(1);
                    true
                }
                "n" if !m.shift() => match on_next {
                    Some(Some(h)) => {
                        h.call(());
                        true
                    }
                    _ => false,
                },
                "p" if !m.shift() => match on_prev {
                    Some(Some(h)) => {
                        h.call(());
                        true
                    }
                    _ => false,
                },
                d if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) && *duration.peek() > 0.0 => {
                    let n: f64 = d.parse().unwrap_or(0.0);
                    key_seek(*duration.peek() / 10.0 * n, true);
                    true
                }
                _ => false,
            },
            Key::Named(NamedKey::ArrowLeft) => {
                key_skip(-5.0);
                true
            }
            Key::Named(NamedKey::ArrowRight) => {
                key_skip(5.0);
                true
            }
            Key::Named(NamedKey::ArrowUp) => {
                let v = *volume.peek() + 0.05;
                key_vol(v.min(1.0), false);
                true
            }
            Key::Named(NamedKey::ArrowDown) => {
                let v = *volume.peek() - 0.05;
                key_vol(v.max(0.0), *muted.peek());
                true
            }
            Key::Named(NamedKey::Escape) => {
                if *menu.peek() {
                    menu.set(false);
                    true
                } else if *diag_open.peek() {
                    diag_open.set(false);
                    true
                } else if *fullscreen.peek() {
                    key_fs();
                    true
                } else if mini.peek().is_some() {
                    key_mini();
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if handled {
            e.prevent_default();
            e.stop_propagation();
            wake();
        }
    };

    // ---- görünüm ----
    if let Err(e) = &player {
        return rsx! {
            div { class: "sp-root sp-missing", id: "salon-player",
                div { class: "sp-center-msg", id: "salon-player-error",
                    "{e}"
                    br {}
                    span { class: "t-meta",
                        if cfg!(windows) { "libmpv-2.dll dosyası kiroku-desktop.exe ile aynı klasörde olmalı." } else { "Sistemde libmpv (ör. libmpv2 paketi) kurulu olmalı." }
                    }
                }
            }
        };
    }
    let p = mpv.clone().expect("oynatıcı var");
    let total = duration();
    let cur = time();
    let progress = if total > 0.0 { (cur / total).min(1.0) } else { 0.0 };
    let shown_progress = if scrubbing() { preview() } else { progress };
    let vol = if muted() { 0.0 } else { volume() };
    let vol_icon = if muted() || volume() == 0.0 {
        IconName::VolumeMute
    } else if volume() >= 0.5 {
        IconName::VolumeHigh
    } else {
        IconName::VolumeLow
    };
    let list = tracks();
    let audio_tracks: Vec<Track> = list.iter().filter(|t| t.kind == "audio").cloned().collect();
    let sub_tracks: Vec<Track> = list.iter().filter(|t| t.kind == "sub").cloned().collect();
    let has_subs = !sub_tracks.is_empty();
    let sub_active = captions() && sid().is_some();
    let has_menu = audio_tracks.len() > 1 || has_subs || on_find_subtitles.is_some() || true;
    let is_full = fullscreen();
    let is_mini = mini().is_some();
    let mut classes = vec!["sp-root"];
    for (on, c) in [
        (paused(), "paused"),
        (theater, "theater"),
        (is_full, "full-screen"),
        (is_mini, "mini-player"),
        (scrubbing(), "scrubbing"),
        (idle() && !paused() && !menu(), "idle"),
        (ready(), "ready"),
    ] {
        if on {
            classes.push(c);
        }
    }
    let class = classes.join(" ");
    let style = sub_style();
    let speed_label = {
        let s = speed();
        if s.fract() == 0.0 { format!("{}x", s as i64) } else { format!("{s}x") }
    };

    // Zaman çizgisi ve ses kaydırıcısı: dikdörtgen basınca ölçülür, sürüklerken kökün fare olaylarıyla izlenir
    let measure = move |el: Option<std::rc::Rc<MountedData>>, mut target: Signal<Option<Rect>>, then: Box<dyn FnOnce(Rect)>| {
        let Some(el) = el else { return };
        spawn(async move {
            if let Ok(r) = el.get_client_rect().await {
                let rect = Rect { x: r.origin.x, w: r.size.width };
                target.set(Some(rect));
                then(rect);
            }
        });
    };

    let mut root_seek = seek_to.clone();
    let mut root_vol = apply_volume.clone();
    let mut up_seek = seek_to.clone();
    let up_cmd = cmd.clone();
    let down_cmd = cmd.clone();
    let mut video_toggle = toggle_play.clone();
    let mut video_fs = toggle_fullscreen.clone();
    let mut btn_toggle = toggle_play.clone();
    let mut btn_caps = toggle_captions.clone();
    let mut btn_mini = toggle_mini.clone();
    let mut btn_fs = toggle_fullscreen.clone();
    let mut btn_speed_up = change_speed.clone();
    let mut btn_speed_down = change_speed.clone();
    let mut mute_vol = apply_volume.clone();
    let vol_down = apply_volume.clone();
    let tl_seek = seek_to.clone();

    rsx! {
        div {
            class: "{class}",
            id: "salon-player",
            tabindex: "0",
            onmounted: move |e: MountedEvent| {
                let el = e.data();
                ui.register_content(Some(el.clone()));
                // Uygulama Salon'da açılırken kabuk da odak ister; oynatıcı ondan sonra odaklansın
                spawn(async move {
                    sleep_ms(80).await;
                    let _ = el.set_focus(true).await;
                });
            },
            onkeydown,
            onresize: move |e: ResizeEvent| if let Ok(sz) = e.get_content_box_size() { height.set(sz.height) },
            onmousemove: move |e: MouseEvent| {
                wake();
                let x = e.client_coordinates().x;
                if scrubbing() {
                    if let Some(r) = *timeline_rect.peek() {
                        let f = r.fraction(x);
                        preview.set(f);
                        let d = *duration.peek();
                        if d > 0.0 {
                            root_seek(f * d, false);
                        }
                    }
                } else if volume_drag()
                    && let Some(r) = *volume_rect.peek()
                {
                    let v = r.fraction(x);
                    root_vol(v, v == 0.0);
                }
            },
            onmouseup: move |e: MouseEvent| {
                if *scrubbing.peek() {
                    scrubbing.set(false);
                    if let Some(r) = *timeline_rect.peek() {
                        let d = *duration.peek();
                        if d > 0.0 {
                            up_seek(r.fraction(e.client_coordinates().x) * d, true);
                        }
                    }
                    if !*was_paused.peek() {
                        up_cmd(&["set", "pause", "no"]);
                    }
                }
                volume_drag.set(false);
            },
            onmouseleave: move |_| idle.set(true),

            div { class: "sp-video",
                VideoSurface { player: PlayerRef(p.clone()), playing: !paused() && ready() }
            }
            // Özel çizim bileşeni (`object`) fare olaylarını üst öğelere iletmiyor: tıklama
            // ve çift tıklama videonun üstündeki saydam katmanda yakalanır
            div { class: "sp-click", id: "salon-video",
                onclick: move |e: MouseEvent| {
                    e.stop_propagation();
                    if *menu.peek() { menu.set(false); return; }
                    video_toggle();
                    ui.focus_shell();
                },
                ondoubleclick: move |_| video_fs(),
            }

            if busy() && error().is_empty() {
                div { class: "sp-spinner", "aria-label": "Yükleniyor" }
            }
            if let Some(f) = flash() {
                div { key: "{f.key}", class: "sp-center-flash",
                    Icon { name: if f.text == "play" { IconName::Play } else { IconName::Pause } }
                }
            }
            if let Some((total_skip, key)) = skip() {
                div { key: "{key}", class: if total_skip > 0.0 { "sp-skip forward" } else { "sp-skip back" }, id: "salon-skip",
                    if total_skip > 0.0 { "+{total_skip} sn" } else { "{total_skip} sn" }
                }
            }
            if !error().is_empty() {
                div { class: "sp-center-msg", id: "salon-player-error", "{error}" }
            }
            if diag_open() {
                div { class: "sp-diag", id: "salon-diag", onclick: move |e: MouseEvent| { e.stop_propagation(); ui.focus_shell() },
                    pre { "{diag_text()}" }
                    div { class: "row gap-2",
                        button { class: "sp-text-btn", onclick: {
                            let diag_text = diag_text.clone();
                            move |_| {
                                if crate::native::clipboard::copy_text(&diag_text()) { ui.success("Tanı bilgisi kopyalandı") }
                            }
                        }, "Kopyala" }
                        button { class: "sp-text-btn", onclick: move |_| diag_open.set(false), "Kapat" }
                    }
                }
            }
            if menu() {
                div { class: "sp-settings", id: "salon-settings", onclick: move |e: MouseEvent| { e.stop_propagation(); ui.focus_shell() },
                    if audio_tracks.len() > 1 {
                        div { class: "sp-group",
                            div { class: "sp-group-title", "Ses" }
                            for t in audio_tracks.clone() {
                                button {
                                    key: "a{t.id}",
                                    class: if aid() == Some(t.id) { "sp-opt active" } else { "sp-opt" },
                                    onclick: {
                                        let mut choose_audio = choose_audio.clone();
                                        let t = t.clone();
                                        move |_| choose_audio(t.clone())
                                    },
                                    "{track_label(&t)}"
                                }
                            }
                        }
                    }
                    if has_subs {
                        div { class: "sp-group",
                            div { class: "sp-group-title", "Altyazı görünümü" }
                            div { class: "sp-row",
                                span { "Boyut {(style.size * 100.0).round()}%" }
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| s.size = clamp_num(s.size - 0.1, 0.5, 2.5))), "−" }
                                button { class: "sp-opt sm", id: "sub-size-up", onclick: move |_| change_style.call(Box::new(|s| s.size = clamp_num(s.size + 0.1, 0.5, 2.5))), "+" }
                            }
                            div { class: "sp-row",
                                span { "Konum" }
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| s.bottom = clamp_num(s.bottom - 2.0, 0.0, 60.0))), "Aşağı" }
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| s.bottom = clamp_num(s.bottom + 2.0, 0.0, 60.0))), "Yukarı" }
                            }
                            div { class: "sp-row",
                                span { "Arka plan {(style.bg * 100.0).round()}%" }
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| s.bg = clamp_num(s.bg - 0.15, 0.0, 1.0))), "−" }
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| s.bg = clamp_num(s.bg + 0.15, 0.0, 1.0))), "+" }
                            }
                            div { class: "sp-row",
                                span { "Renk" }
                                for (label, value) in SUB_COLORS {
                                    button {
                                        key: "{value}",
                                        class: if style.color == value { "sp-opt sm active" } else { "sp-opt sm" },
                                        style: "color: {value};",
                                        onclick: move |_| change_style.call(Box::new(move |s| s.color = value.to_string())),
                                        "{label}"
                                    }
                                }
                            }
                            div { class: "sp-row",
                                button { class: "sp-opt sm", onclick: move |_| change_style.call(Box::new(|s| *s = SubStyle::default())), "Varsayılana dön" }
                            }
                        }
                    }
                    div { class: "sp-group",
                        div { class: "sp-group-title", "Altyazı" }
                        if let Some(find) = on_find_subtitles {
                            button { class: "sp-opt", id: "salon-find-subs", onclick: move |_| { menu.set(false); find.call(()) }, "Altyazı bul…" }
                        }
                        button {
                            class: if !sub_active { "sp-opt active" } else { "sp-opt" },
                            onclick: {
                                let mut choose_sub = choose_sub.clone();
                                move |_| choose_sub(None)
                            },
                            "Kapalı"
                        }
                        for t in sub_tracks.clone() {
                            button {
                                key: "s{t.id}",
                                class: if sub_active && sid() == Some(t.id) { "sp-opt active" } else { "sp-opt" },
                                onclick: {
                                    let mut choose_sub = choose_sub.clone();
                                    let t = t.clone();
                                    move |_| choose_sub(Some(t.clone()))
                                },
                                "{track_label(&t)}"
                            }
                        }
                    }
                    div { class: "sp-group",
                        div { class: "sp-group-title", "Görüntü" }
                        button { class: "sp-opt", id: "salon-diag-open", onclick: move |_| { menu.set(false); diag_open.set(true) }, "Tanı bilgisi…" }
                    }
                }
            }

            div { class: "sp-controls-wrap",
                div {
                    class: "sp-timeline",
                    id: "salon-timeline",
                    onmounted: move |e: MountedEvent| timeline_el.set(Some(e.data())),
                    onmouseenter: move |_| {
                        hovering.set(true);
                        measure(timeline_el.peek().clone(), timeline_rect, Box::new(|_| {}));
                    },
                    onmouseleave: move |_| hovering.set(false),
                    onmousemove: move |e: MouseEvent| {
                        if let Some(r) = *timeline_rect.peek() {
                            preview.set(r.fraction(e.client_coordinates().x));
                        }
                    },
                    onmousedown: move |e: MouseEvent| {
                        e.stop_propagation();
                        ui.focus_shell();
                        if e.trigger_button() != Some(dioxus::html::input_data::MouseButton::Primary) {
                            return;
                        }
                        let x = e.client_coordinates().x;
                        was_paused.set(*paused.peek());
                        down_cmd(&["set", "pause", "yes"]);
                        scrubbing.set(true);
                        let mut seek = tl_seek.clone();
                        measure(timeline_el.peek().clone(), timeline_rect, Box::new(move |r: Rect| {
                            let f = r.fraction(x);
                            preview.set(f);
                            let d = *duration.peek();
                            if d > 0.0 {
                                seek(f * d, false);
                            }
                        }));
                    },
                    div { class: "sp-track",
                        div { class: "sp-buffered", style: "width: {buffered() * 100.0}%;" }
                        div { class: "sp-progress", style: "width: {shown_progress * 100.0}%;" }
                        if hovering() || scrubbing() {
                            div { class: "sp-preview", style: "left: {preview() * 100.0}%;", "{format_duration(preview() * total)}" }
                        }
                        div { class: "sp-thumb", style: "left: {shown_progress * 100.0}%;" }
                    }
                }
                div { class: "sp-controls",
                    if let Some(prev) = on_prev {
                        CtlButton { icon: IconName::SkipPrev, label: "Önceki bölüm (p)", id: "salon-prev", disabled: prev.is_none(),
                            onclick: move |_| if let Some(h) = prev { h.call(()) } }
                    }
                    CtlButton { icon: if paused() { IconName::Play } else { IconName::Pause }, label: if paused() { "Oynat (k / boşluk)" } else { "Duraklat (k / boşluk)" }, id: "salon-play",
                        onclick: move |_| btn_toggle() }
                    if let Some(next) = on_next {
                        CtlButton { icon: IconName::SkipNext, label: "Sonraki bölüm (n)", id: "salon-next", disabled: next.is_none(),
                            onclick: move |_| if let Some(h) = next { h.call(()) } }
                    }
                    div { class: "sp-volume",
                        CtlButton { icon: vol_icon, label: if muted() { "Sesi aç (m) · ses ↑/↓" } else { "Sesi kapat (m) · ses ↑/↓" }, id: "salon-mute",
                            onclick: move |_| { let v = *volume.peek(); let m = !*muted.peek(); mute_vol(v, m) } }
                        div { class: "sp-volume-slider", id: "salon-volume",
                            onmounted: move |e: MountedEvent| volume_el.set(Some(e.data())),
                            onmousedown: move |e: MouseEvent| {
                                e.stop_propagation();
                                let x = e.client_coordinates().x;
                                volume_drag.set(true);
                                let mut set = vol_down.clone();
                                measure(volume_el.peek().clone(), volume_rect, Box::new(move |r: Rect| {
                                    let v = r.fraction(x);
                                    set(v, v == 0.0);
                                }));
                            },
                            div { class: "sp-volume-track",
                                div { class: "sp-volume-fill", style: "width: {vol * 100.0}%;" }
                            }
                        }
                    }
                    div { class: "sp-time", id: "salon-time",
                        span { "{format_duration(cur)}" }
                        span { class: "sp-time-sep", "/" }
                        span { "{format_duration(total)}" }
                        if !title.is_empty() {
                            span { class: "sp-title ellipsis", "{title}" }
                        }
                    }
                    div { class: "pf-fill" }
                    if has_subs {
                        CtlButton { icon: IconName::Captions, label: "Altyazıyı aç/kapat (c)", id: "salon-captions", active: sub_active, tip_end: true,
                            onclick: move |_| btn_caps() }
                    }
                    if has_menu {
                        CtlButton { icon: IconName::Settings, label: "Ses ve altyazı ayarları", id: "salon-menu", active: menu(), tip_end: true,
                            onclick: move |_| { let m = !*menu.peek(); menu.set(m) } }
                    }
                    div { class: "sp-tip-host end sp-speed-host",
                        button {
                            class: "sp-btn sp-speed",
                            id: "salon-speed",
                            "aria-label": "Oynatma hızı",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); btn_speed_up(1); ui.focus_shell() },
                            oncontextmenu: move |e: MouseEvent| { e.prevent_default(); e.stop_propagation(); btn_speed_down(-1) },
                            "{speed_label}"
                        }
                        span { class: "sp-tip", "Oynatma hızı (< / >) · sağ tık: yavaşlat" }
                    }
                    if window.is_some() {
                        CtlButton { icon: IconName::MiniPlayer, label: if is_mini { "Mini oynatıcıdan çık (i / Esc)" } else { "Mini oynatıcı (i)" }, id: "salon-mini", active: is_mini, tip_end: true, onclick: move |_| btn_mini() }
                    }
                    if !is_full {
                        CtlButton { icon: if theater { IconName::TheaterExit } else { IconName::Theater }, label: if theater { "Sinema modundan çık (t)" } else { "Sinema modu (t)" }, id: "salon-theater", tip_end: true,
                            onclick: move |_| on_theater.call(!theater) }
                    }
                    CtlButton { icon: if is_full { IconName::FullscreenExit } else { IconName::Fullscreen }, label: if is_full { "Tam ekrandan çık (f / Esc)" } else { "Tam ekran (f) · çift tık" }, id: "salon-fullscreen", tip_end: true,
                        onclick: move |_| btn_fs() }
                }
            }
        }
    }
}

fn restore_window(w: &dyn Window, saved: SavedWindow) {
    MINI_ACTIVE.store(false, std::sync::atomic::Ordering::Release);
    w.set_window_level(WindowLevel::Normal);
    let (mw, mh) = crate::state::prefs::MIN_WINDOW;
    w.set_min_surface_size(Some(dioxus_native::winit::dpi::LogicalSize::new(mw, mh).into()));
    let _ = w.request_surface_size(saved.size.into());
    if saved.maximized {
        w.set_maximized(true);
    }
}

/// Denetim çubuğu düğmesi (simge + ipucu)
#[component]
fn CtlButton(
    icon: IconName,
    #[props(into)] label: String,
    #[props(default, into)] id: Option<String>,
    #[props(default)] disabled: bool,
    #[props(default)] active: bool,
    /// İpucu düğmenin sağ kenarına hizalanır (sağdaki düğmeler oynatıcının dışına taşmasın)
    #[props(default)]
    tip_end: bool,
    onclick: EventHandler<()>,
) -> Element {
    let ui = crate::state::ui::use_ui();
    let class = match (active, disabled) {
        (_, true) => "sp-btn disabled",
        (true, _) => "sp-btn active",
        _ => "sp-btn",
    };
    // Blitz `title` ipucu göstermiyor: üzerine gelince düğmenin üstünde kısayollu açıklama
    rsx! {
        div { class: if tip_end { "sp-tip-host end" } else { "sp-tip-host" },
            button {
                class,
                id,
                "aria-label": "{label}",
                disabled,
                onclick: move |e: MouseEvent| {
                    // Tıklanan düğme odağı alır; kısayollar oynatıcıda kalsın (L18)
                    e.stop_propagation();
                    if !disabled {
                        onclick.call(())
                    }
                    ui.focus_shell();
                },
                Icon { name: icon }
            }
            span { class: "sp-tip", "{label}" }
        }
    }
}

pub const CSS: &str = r#"
.sp-root { position: relative; width: 100%; aspect-ratio: 16 / 9; background: #000; border-radius: var(--radius-l); overflow: hidden; outline: none; color: #fff; }
.sp-root.theater { border-radius: 0; }
.sp-root.full-screen, .sp-root.mini-player { position: fixed; left: 0; top: 0; right: 0; bottom: 0; width: auto; height: auto; aspect-ratio: auto; border-radius: 0; z-index: 900; }
.sp-root.mini-player .sp-title, .sp-root.mini-player .sp-volume-slider, .sp-root.mini-player .sp-speed-host, .sp-root.mini-player #salon-theater, .sp-root.mini-player #salon-prev, .sp-root.mini-player #salon-next { display: none; }
.sp-root.mini-player .sp-controls-wrap { padding: 18px 6px 2px; }
.sp-video { position: absolute; left: 0; top: 0; right: 0; bottom: 0; }
.sp-click { position: absolute; left: 0; top: 0; right: 0; bottom: 0; z-index: 1; }
.sp-missing { display: flex; align-items: center; justify-content: center; }
.sp-center-msg { position: absolute; left: 10%; right: 10%; top: 40%; text-align: center; font-size: 14px; line-height: 1.5; color: #fff; background: rgba(0,0,0,0.6); padding: 12px 16px; border-radius: var(--radius-m); }
.sp-missing .sp-center-msg { position: static; }
.sp-spinner { position: absolute; left: 50%; top: 50%; width: 44px; height: 44px; margin-left: -22px; margin-top: -22px; border-radius: 50%; border: 4px solid rgba(255,255,255,0.25); border-top-color: #fff; animation: sp-spin 0.9s linear infinite; pointer-events: none; }
@keyframes sp-spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
.sp-center-flash { position: absolute; left: 50%; top: 50%; width: 72px; height: 72px; margin-left: -36px; margin-top: -36px; border-radius: 50%; background: rgba(0,0,0,0.55); display: flex; align-items: center; justify-content: center; pointer-events: none; }
.sp-center-flash .icon { width: 34px; height: 34px; }
.sp-skip { position: absolute; top: 45%; padding: 8px 14px; border-radius: 999px; background: rgba(0,0,0,0.6); font-weight: 700; font-size: 15px; pointer-events: none; }
.sp-skip.forward { right: 12%; }
.sp-skip.back { left: 12%; }
.sp-controls-wrap { position: absolute; left: 0; right: 0; bottom: 0; padding: 28px 12px 6px; background: linear-gradient(to top, rgba(0,0,0,0.78), rgba(0,0,0,0)); z-index: 2; }
.sp-root.idle .sp-controls-wrap { opacity: 0; }
.sp-root.idle { cursor: none; }
.sp-timeline { height: 16px; display: flex; align-items: center; cursor: pointer; }
.sp-track { position: relative; height: 4px; width: 100%; background: rgba(255,255,255,0.25); border-radius: 2px; }
.sp-timeline:hover .sp-track, .sp-root.scrubbing .sp-track { height: 6px; }
.sp-buffered { position: absolute; left: 0; top: 0; bottom: 0; background: rgba(255,255,255,0.35); border-radius: 2px; }
.sp-progress { position: absolute; left: 0; top: 0; bottom: 0; background: var(--accent); border-radius: 2px; }
.sp-thumb { position: absolute; top: 50%; width: 13px; height: 13px; margin-left: -6px; margin-top: -6px; border-radius: 50%; background: var(--accent); }
.sp-preview { position: absolute; bottom: 14px; margin-left: -24px; width: 48px; text-align: center; font-size: 12px; padding: 2px 0; border-radius: 4px; background: rgba(0,0,0,0.75); pointer-events: none; }
.sp-controls { display: flex; align-items: center; gap: 2px; height: 40px; }
.sp-btn { display: flex; align-items: center; justify-content: center; width: 36px; height: 36px; border: none; background: transparent; color: #fff; border-radius: var(--radius-m); cursor: pointer; opacity: 0.88; font-family: var(--font-ui); }
.sp-btn:hover { opacity: 1; background: rgba(255,255,255,0.12); }
.sp-btn.active { color: var(--accent); opacity: 1; }
.sp-btn.disabled { opacity: 0.35; cursor: default; }
.sp-btn .icon { width: 22px; height: 22px; }
.sp-tip-host { position: relative; display: flex; flex-shrink: 0; }
.sp-tip { display: none; position: absolute; bottom: 100%; left: 0; margin-bottom: 8px; white-space: nowrap; padding: 5px 9px; border-radius: var(--radius-s); background: rgba(18,18,24,0.95); border: 1px solid rgba(255,255,255,0.12); color: #fff; font-size: 12px; font-weight: 500; pointer-events: none; z-index: 4; }
.sp-tip-host.end .sp-tip { left: auto; right: 0; }
.sp-tip-host:hover .sp-tip { display: block; animation: k-fade-in var(--motion-fast) ease-out; }
.sp-speed { width: auto; padding: 0 8px; font-size: 13px; font-weight: 700; }
.sp-volume { display: flex; align-items: center; }
.sp-volume-slider { width: 76px; height: 24px; display: flex; align-items: center; cursor: pointer; margin-right: 6px; }
.sp-volume-track { position: relative; width: 100%; height: 4px; border-radius: 2px; background: rgba(255,255,255,0.3); }
.sp-volume-fill { position: absolute; left: 0; top: 0; bottom: 0; border-radius: 2px; background: #fff; }
.sp-time { display: flex; align-items: center; gap: 4px; font-size: 13px; font-variant-numeric: tabular-nums; min-width: 0; }
.sp-time-sep { opacity: 0.6; }
.sp-title { margin-left: 10px; opacity: 0.8; max-width: 380px; }
.sp-settings { position: absolute; right: 12px; bottom: 58px; width: 300px; max-height: calc(100% - 72px); overflow-y: auto; background: rgba(18,18,24,0.95); border: 1px solid rgba(255,255,255,0.1); border-radius: var(--radius-l); padding: 8px; z-index: 3; }
.sp-group { display: flex; flex-direction: column; padding: 4px 0; }
.sp-group + .sp-group { border-top: 1px solid rgba(255,255,255,0.08); }
.sp-group-title { font-size: 11px; font-weight: 700; letter-spacing: 0.06em; opacity: 0.6; padding: 6px 8px 4px; }
.sp-opt { text-align: left; border: none; background: transparent; color: #fff; padding: 7px 10px; border-radius: var(--radius-m); font-size: 13px; cursor: pointer; font-family: var(--font-ui); }
.sp-opt:hover { background: rgba(255,255,255,0.1); }
.sp-opt.active { color: var(--accent); font-weight: 700; }
.sp-opt.sm { padding: 4px 8px; }
.sp-row { display: flex; align-items: center; gap: 4px; padding: 2px 8px; font-size: 13px; }
.sp-row span { flex: 1; opacity: 0.85; }
.sp-diag { position: absolute; left: 12px; right: 12px; top: 12px; bottom: 60px; background: rgba(10,10,14,0.95); border-radius: var(--radius-m); padding: 10px; display: flex; flex-direction: column; gap: 8px; z-index: 4; }
.sp-diag pre { flex: 1; overflow: auto; font-size: 11px; line-height: 1.45; margin: 0; white-space: pre-wrap; color: #ddd; }
.sp-text-btn { border: 1px solid rgba(255,255,255,0.2); background: transparent; color: #fff; border-radius: var(--radius-m); padding: 5px 12px; cursor: pointer; font-family: var(--font-ui); }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, kind: &str, lang: &str, title: &str) -> Track {
        Track {
            id,
            kind: kind.into(),
            lang: lang.into(),
            title: title.into(),
            codec: "subrip".into(),
            default: false,
            forced: false,
            external: false,
            selected: false,
        }
    }

    #[test]
    fn durations() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(65.4), "1:05");
        assert_eq!(format_duration(3723.0), "1:02:03");
        assert_eq!(format_duration(f64::NAN), "0:00");
    }

    #[test]
    fn languages_and_labels() {
        assert_eq!(lang_name("tr"), "Türkçe");
        assert_eq!(lang_name("jpn"), "Japonca");
        assert_eq!(lang_name("und"), "Bilinmiyor");
        assert_eq!(lang_name("xx"), "XX");
        let mut t = track(1, "sub", "eng", "Signs & Songs");
        t.forced = true;
        assert_eq!(track_label(&t), "İngilizce · Signs & Songs (zorunlu)");
        t.external = true;
        assert_eq!(track_label(&t), "Dosyanın yanındaki altyazı");
    }

    #[test]
    fn initial_subtitle_like_web() {
        let mut prefs = SalonPrefs::default();
        let mut signs = track(1, "sub", "tur", "Signs");
        signs.default = true;
        let full_tr = track(2, "sub", "tr", "");
        let en = track(3, "sub", "eng", "");
        let mut side = track(4, "sub", "", "");
        side.external = true;
        // Türkçe tam altyazı, şarkı/tabela izine tercih edilir
        assert_eq!(initial_sub(&[signs.clone(), full_tr.clone(), en.clone(), side.clone()], &prefs), Some(2));
        // Türkçe yoksa yan dosya
        assert_eq!(initial_sub(&[en.clone(), side.clone()], &prefs), Some(4));
        // Kapalı tercihi
        prefs.sub_lang = "off".into();
        assert_eq!(initial_sub(std::slice::from_ref(&full_tr), &prefs), None);
        // Tercih edilen dil
        prefs.sub_lang = "eng".into();
        assert_eq!(initial_sub(&[full_tr.clone(), en.clone()], &prefs), Some(3));
        // Hiçbiri uymuyorsa varsayılan tam iz, o da yoksa kapalı
        prefs.sub_lang = String::new();
        let mut en_def = en.clone();
        en_def.default = true;
        assert_eq!(initial_sub(&[en_def], &prefs), Some(3));
        assert_eq!(initial_sub(&[en], &prefs), None);
    }

    #[test]
    fn initial_audio_prefers_saved_language() {
        let mut jp = track(1, "audio", "jpn", "");
        jp.default = true;
        let en = track(2, "audio", "eng", "");
        let mut prefs = SalonPrefs::default();
        assert_eq!(initial_audio(&[jp.clone(), en.clone()], &prefs), Some(1));
        prefs.audio_lang = "en".into();
        assert_eq!(initial_audio(&[jp, en], &prefs), Some(2));
        assert_eq!(initial_audio(&[], &prefs), None);
    }

    #[test]
    fn subtitle_position() {
        assert_eq!(sub_pos(6.0, 0.0), 100);
        assert_eq!(sub_pos(20.0, 0.0), 86);
        assert_eq!(sub_pos(6.0, 20.0), 80);
        assert_eq!(sub_pos(60.0, 80.0), 0);
    }

    #[test]
    fn rect_fraction_clamps() {
        let r = Rect { x: 100.0, w: 200.0 };
        assert_eq!(r.fraction(50.0), 0.0);
        assert_eq!(r.fraction(200.0), 0.5);
        assert_eq!(r.fraction(400.0), 1.0);
    }
}
