//! Salon biçim denemesi: verilen dosyaları uygulamanın kendi oynatıcı yoluyla (libmpv + yazılım
//! çizici, `native::mpv`) açar, bir kare çizer ve izleri dener. Çıktı FEATURE_PARITY'deki biçim
//! tablosunun kaynağıdır.
//!
//! cargo run --release --example format_probe -- <dosya>... [--sub <yan altyazı> <video>]

use std::time::{Duration, Instant};

use kiroku_desktop::native::mpv::{MpvEvent, Player};

const W: u32 = 640;
const H: u32 = 360;

fn wait_loaded(p: &Player) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        for ev in p.mpv.poll_events() {
            match ev {
                MpvEvent::FileLoaded => return Ok(()),
                MpvEvent::Failed(e) => return Err(e),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("zaman aşımı".into())
}

/// Konuma gidip yeni kare gelene kadar bekler ve çizer
fn frame_at(p: &Player, t: f64) -> Option<Vec<u8>> {
    let _ = p.mpv.command(&["seek", &format!("{t}"), "absolute+exact"]);
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(4) {
        let _ = p.mpv.poll_events();
        let r = p.renderer();
        if r.take_dirty() {
            let mut buf = Vec::new();
            if r.render(W, H, &mut buf).is_ok() {
                last = Some(buf);
            }
        }
        drop(r);
        let pos = p.mpv.get_f64("time-pos").unwrap_or(-1.0);
        if last.is_some() && (pos - t).abs() < 0.2 && !p.mpv.get_flag("seeking") {
            // Altyazı katmanı bir sonraki güncellemede gelebilir: kısa bir süre daha topla
            let settle = Instant::now();
            while settle.elapsed() < Duration::from_millis(300) {
                let r = p.renderer();
                if r.take_dirty() {
                    let mut buf = Vec::new();
                    if r.render(W, H, &mut buf).is_ok() {
                        last = Some(buf);
                    }
                }
                drop(r);
                std::thread::sleep(Duration::from_millis(15));
            }
            return last;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    last
}

fn force_frame(p: &Player) -> Option<Vec<u8>> {
    // Altyazı değişince mpv yeni kare bildirir; bildirmese de mevcut kare çizilebilir
    std::thread::sleep(Duration::from_millis(250));
    let _ = p.mpv.poll_events();
    let r = p.renderer();
    let _ = r.take_dirty();
    let mut buf = Vec::new();
    r.render(W, H, &mut buf).ok().map(|_| buf)
}

fn lit(buf: &[u8]) -> f64 {
    let n = buf.len() / 4;
    let bright = buf.as_chunks::<4>().0.iter().filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 60).count();
    bright as f64 / n.max(1) as f64
}

fn diff(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len()) / 4;
    let changed = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(x, y)| (0..3).any(|i| (x[i] as i32 - y[i] as i32).abs() > 40))
        .count();
    changed as f64 / n.max(1) as f64
}

fn probe(path: &str, sidecar: Option<&str>) {
    let name = std::path::Path::new(path).file_name().unwrap().to_string_lossy().into_owned();
    let p = match Player::new(&[
        ("ao", "null"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("ytdl", "no"),
        ("osd-level", "0"),
        ("pause", "yes"),
    ]) {
        Ok(p) => p,
        Err(e) => {
            println!("{name}\tHATA\t{e}");
            return;
        }
    };
    let _ = p.mpv.command(&["loadfile", path]);
    if let Err(e) = wait_loaded(&p) {
        println!("{name}\tAÇILAMADI\t{e}");
        return;
    }
    if let Some(s) = sidecar {
        let _ = p.mpv.command(&["sub-add", s, "auto"]);
    }
    let g = |k: &str| p.mpv.get(k).unwrap_or_else(|| "-".into());
    let _ = p.mpv.set("sid", "no");
    let base = frame_at(&p, 2.0);
    let video = match &base {
        Some(b) if lit(b) > 0.2 => format!("kare çizildi ({}% dolu)", (lit(b) * 100.0).round()),
        Some(_) => "kare boş/siyah".into(),
        None => "kare yok".into(),
    };
    if std::env::var("PROBE_SEEK").is_ok() {
        let later = frame_at(&p, 4.0);
        if let (Some(a), Some(b)) = (&base, &later) {
            println!("duraklatılmış sarma farkı: %{:.1}", diff(a, b) * 100.0);
        }
    }
    let tracks = p.mpv.tracks();
    let mut audio = Vec::new();
    for t in tracks.iter().filter(|t| t.kind == "audio") {
        let ok = p.mpv.set("aid", &t.id.to_string()).is_ok();
        std::thread::sleep(Duration::from_millis(150));
        let cur = g("current-tracks/audio/id");
        audio.push(format!(
            "{}#{}{} {}",
            t.codec,
            t.id,
            if t.lang.is_empty() { String::new() } else { format!("({})", t.lang) },
            if ok && cur == t.id.to_string() { "seçilebildi" } else { "SEÇİLEMEDİ" }
        ));
    }
    let mut subs = Vec::new();
    for t in tracks.iter().filter(|t| t.kind == "sub") {
        let _ = p.mpv.set("sid", &t.id.to_string());
        let with = force_frame(&p);
        let d = match (&base, &with) {
            (Some(a), Some(b)) => diff(a, b),
            _ => 0.0,
        };
        subs.push(format!(
            "{}#{}{}{} {}",
            t.codec,
            t.id,
            if t.lang.is_empty() { String::new() } else { format!("({})", t.lang) },
            if t.external { " yan dosya" } else { "" },
            if d > 0.002 { format!("çizildi (%{:.1} piksel)", d * 100.0) } else { "ÇİZİLMEDİ".into() }
        ));
        let _ = p.mpv.set("sid", "no");
    }
    println!(
        "{name}\t{} / {} {} {}x{}\t{video}\tses: {}\taltyazı: {}",
        g("file-format"),
        g("video-codec"),
        g("video-params/pixelformat"),
        g("width"),
        g("height"),
        if audio.is_empty() { "yok".into() } else { audio.join(", ") },
        if subs.is_empty() { "yok".into() } else { subs.join(", ") },
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--sub" && i + 2 < args.len() {
            probe(&args[i + 2], Some(&args[i + 1]));
            i += 3;
        } else {
            probe(&args[i], None);
            i += 1;
        }
    }
}
