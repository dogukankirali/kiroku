//! Headless renderer testleri: aynı Dioxus bileşen ağacı pencere açmadan Blitz'e kurulur,
//! stil + yerleşim çözülür ve Vello CPU ile PNG'ye çizilir. GPU'suz CI makinelerinde de çalışır.
//!
//! Not: Headless belgede ağ sağlayıcısı yok; `data:` afişler burada çözülmez (görsel çizimi
//! gerçek pencerede, scripts/e2e-linux.sh ve Windows elle testinde doğrulanır).

use std::time::Instant;

use anyrender::ImageRenderer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{BaseDocument, Document, DocumentConfig};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus::prelude::*;
use dioxus_native_dom::DioxusDocument;
use kiroku_desktop::app::{App, AppProps};

const W: u32 = 1360;
const H: u32 = 860;

fn build(item_count: usize, virtualize: bool) -> DioxusDocument {
    let vdom = VirtualDom::new_with_props(App, AppProps { item_count, virtualize });
    let config = DocumentConfig {
        viewport: Some(Viewport::new(W, H, 1.0, ColorScheme::Dark)),
        ..Default::default()
    };
    let mut doc = DioxusDocument::new(vdom, config);
    doc.initial_build();
    settle(&mut doc);
    doc
}

/// Bekleyen işleri (mounted/resize olayları, sinyal güncellemeleri) bitirip yerleşimi çözer.
fn settle(doc: &mut DioxusDocument) {
    for _ in 0..12 {
        doc.inner.borrow_mut().resolve(0.0);
        if !doc.poll(None) {
            break;
        }
    }
    doc.inner.borrow_mut().resolve(0.0);
}

fn text_of(doc: &BaseDocument) -> String {
    let mut out = String::new();
    let root = doc.root_node().id;
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = doc.get_node(id).unwrap();
        if let Some(t) = node.text_data() {
            out.push_str(&t.content);
            out.push(' ');
        }
        stack.extend(node.children.iter().rev().copied());
    }
    out
}

fn paint(doc: &DioxusDocument) -> Vec<u8> {
    let mut inner = doc.inner.borrow_mut();
    let mut renderer = VelloCpuImageRenderer::new(W, H);
    let mut buf = Vec::new();
    renderer.render_to_vec(|scene| blitz_paint::paint_scene(scene, &mut inner, 1.0, W, H, 0, 0), &mut buf);
    buf
}

fn save_png(name: &str, rgba: &[u8]) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    let file = std::fs::File::create(dir.join(name)).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W, H);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgba).unwrap();
}

fn element_rect(doc: &DioxusDocument, id: &str) -> (f32, f32, f32, f32) {
    let inner = doc.inner.borrow();
    let node_id = inner.get_element_by_id(id).unwrap_or_else(|| panic!("#{id} yok"));
    let node = inner.get_node(node_id).unwrap();
    let pos = node.absolute_position(0.0, 0.0);
    (pos.x, pos.y, node.final_layout().size.width, node.final_layout().size.height)
}

#[test]
fn shell_lays_out_sidebar_topbar_grid_and_statusbar() {
    let doc = build(240, true);
    let text = text_of(&doc.inner.borrow());
    for expected in ["Kiroku", "Anime", "Watchlist", "Salon", "İstatistikler", "240 / 240 kayıt", "Ada göre (A-Z)"] {
        assert!(text.contains(expected), "'{expected}' çizilmedi");
    }

    let (_, _, sidebar_w, sidebar_h) = element_rect(&doc, "sidebar");
    assert_eq!(sidebar_w, 232.0);
    assert_eq!(sidebar_h, H as f32, "kenar çubuğu pencere yüksekliğini doldurmalı");

    // Durum çubuğu pencerenin altına yapışık olmalı (iç içe kaydırma çubuğu yok)
    let (_, y, _, h) = element_rect(&doc, "statusbar");
    assert_eq!(y + h, H as f32);

    // İçerik alanı kendi içinde kayar; ızgara ilk satırı en az 5 sütun
    let (cx, _, cw, _) = element_rect(&doc, "content");
    assert!(cx >= 232.0 && cw > 5.0 * 178.0);
    let (c1x, c1y, card_w, card_h) = element_rect(&doc, "card-14");
    assert_eq!((card_w, card_h), (160.0, 300.0));
    assert!(c1x > cx && c1y > 0.0);

    let rgba = paint(&doc);
    // Zemin rengi (#0E0F13) sağ alt köşede, kenar çubuğu (#14161C) sol üstte
    let px = |x: u32, y: u32| {
        let i = ((y * W + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    assert_eq!(px(5, 300), [0x14, 0x16, 0x1C]);
    save_png("kabuk.png", &rgba);
}

#[test]
fn virtualization_renders_only_visible_rows() {
    let doc = build(5000, true);
    let inner = doc.inner.borrow();
    let cards = (1..=5000).filter(|i| inner.get_element_by_id(&format!("card-{i}")).is_some()).count();
    // 1360px pencerede 6 sütun × (görünür ~3 + 1 + 2 önden çizim) satır
    assert!(cards > 0 && cards <= 60, "çizilen kart: {cards}");
    let text = text_of(&inner);
    assert!(text.contains("5000 / 5000 kayıt"));
}

/// Performans ölçümü (CPU, hata ayıklama derlemesinde yavaş olur; `cargo test --release` ile bakın).
/// Sonuç her zaman geçer; amaç sayıları yazdırmak: `cargo test --release -- --nocapture perf`
#[test]
fn perf_layout_and_paint_costs() {
    for (count, virtualize) in [(240, true), (5000, true), (240, false), (1500, false)] {
        let t0 = Instant::now();
        let mut doc = build(count, virtualize);
        let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let _ = paint(&doc);
        let paint_ms = t1.elapsed().as_secs_f64() * 1000.0;

        // Yeniden çizim: sinyal değişimi (sıralama) → fark → yeniden yerleşim
        let t2 = Instant::now();
        doc.vdom.mark_dirty(ScopeId::APP);
        settle(&mut doc);
        let relayout_ms = t2.elapsed().as_secs_f64() * 1000.0;

        let nodes = doc.inner.borrow().tree().len();
        println!(
            "perf: {count:>5} kayıt, sanallaştırma={virtualize:<5} → DOM düğümü {nodes:>6}, kurulum+yerleşim {build_ms:>8.1} ms, CPU çizim {paint_ms:>7.1} ms, yeniden yerleşim {relayout_ms:>7.1} ms"
        );
    }
}
