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
use kiroku_desktop::config::AppConfig;
use kiroku_desktop::models::User;
use kiroku_desktop::pages::design_system::DemoConfig;
use kiroku_desktop::router::Route;
use kiroku_desktop::state::prefs::LocalPrefs;

const W: u32 = 1360;
const H: u32 = 860;

/// Testler giriş yapılmış başlar (uygulama girişsizken yalnızca giriş ekranını gösterir)
fn test_user() -> User {
    User { id: 1, username: "dogukan".into(), first_name: "Doğukan".into(), ..Default::default() }
}

/// Sunucu olarak kapalı yerel bir port verilir ki açılışta istek atan sayfalar üretime gitmesin
fn signed_in() -> AppProps {
    AppProps { signed_in: Some(test_user()), config: AppConfig::with_origin("http://127.0.0.1:9").unwrap(), ..Default::default() }
}

fn props(route: Route) -> AppProps {
    AppProps { start: Some(route), ..signed_in() }
}

/// Girişsiz; sunucu olarak kapalı yerel bir port verilir ki testler üretime istek atmasın
fn signed_out(route: Route) -> AppProps {
    AppProps { start: Some(route), config: AppConfig::with_origin("http://127.0.0.1:9").unwrap(), ..Default::default() }
}

fn demo(tab: &'static str, grid_items: usize, virtualize: bool) -> AppProps {
    AppProps { start: Some(Route::DesignSystem), demo: DemoConfig { grid_items, table_items: 10_000, virtualize, tab }, ..signed_in() }
}

fn build(props: AppProps) -> DioxusDocument {
    build_vdom(VirtualDom::new_with_props(App, props))
}

/// Açılışta sunucuya istek atan sayfalar (Ana Sayfa, bildirim zili) Tokio bağlamı ister. Testlerde
/// sunucu yok: istekler başarısız olur ve sayfalar boş/yükleniyor durumunda kalır.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Runtime::new().unwrap())
}

fn build_vdom(vdom: VirtualDom) -> DioxusDocument {
    let _guard = runtime().enter();
    let config = DocumentConfig { viewport: Some(Viewport::new(W, H, 1.0, ColorScheme::Dark)), ..Default::default() };
    let mut doc = DioxusDocument::new(vdom, config);
    doc.initial_build();
    settle(&mut doc);
    doc
}

/// Bekleyen işleri (mounted/resize olayları, sinyal güncellemeleri) bitirip yerleşimi çözer.
fn settle(doc: &mut DioxusDocument) {
    settle_at(doc, 0.0)
}

fn settle_at(doc: &mut DioxusDocument, time: f64) {
    for _ in 0..12 {
        doc.inner.borrow_mut().resolve(time);
        if !doc.poll(None) {
            break;
        }
    }
    doc.inner.borrow_mut().resolve(time);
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

/// Giriş animasyonları bitsin diye saati ileri alıp çizer (t=0'da sayfa henüz saydam)
fn snapshot(doc: &mut DioxusDocument) -> Vec<u8> {
    settle_at(doc, 30.0);
    paint(doc)
}

fn px(rgba: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * W + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn count_ids(doc: &DioxusDocument, prefix: &str, max: usize) -> usize {
    let inner = doc.inner.borrow();
    (0..=max).filter(|i| inner.get_element_by_id(&format!("{prefix}{i}")).is_some()).count()
}

/// Belgede `prefix` ile başlayan ilk kimlik (sıralama değişse de bir kart/satır bulmak için)
fn first_id(doc: &DioxusDocument, prefix: &str, max: usize) -> String {
    let inner = doc.inner.borrow();
    (0..=max).map(|i| format!("{prefix}{i}")).find(|id| inner.get_element_by_id(id).is_some()).unwrap_or_else(|| panic!("{prefix}* yok"))
}

fn style_of(doc: &DioxusDocument, id: &str, property: &str) -> String {
    let inner = doc.inner.borrow();
    let node = inner.get_element_by_id(id).unwrap_or_else(|| panic!("#{id} yok"));
    inner.resolved_style_value(node, property)
}

#[test]
fn shell_lays_out_sidebar_topbar_and_page() {
    let mut doc = build(props(Route::Home));
    let text = text_of(&doc.inner.borrow());
    for expected in [
        "Kiroku",
        "Ana Sayfa",
        "Anime",
        "Watchlist",
        "Salon",
        "Ayarlar",
        "Tasarım sistemi",
        "Sıradaki izlemeler",
        "Arşivdeki anime",
        "dogukan",
        "Kullanıcı",
        "v0.1.0",
    ] {
        assert!(text.contains(expected), "'{expected}' çizilmedi");
    }
    let (_, _, sidebar_w, sidebar_h) = element_rect(&doc, "sidebar");
    assert_eq!(sidebar_w, 232.0);
    assert_eq!(sidebar_h, H as f32, "kenar çubuğu pencere yüksekliğini doldurmalı");
    let (tx, ty, tw, th) = element_rect(&doc, "topbar");
    assert_eq!((tx, ty, th), (232.0, 0.0, 68.0));
    assert_eq!(tw, W as f32 - 232.0);
    // Sayfa içeriği üst çubuğun altından pencerenin dibine kadar uzanır (iç içe kaydırma yok)
    let (_, cy, _, ch) = element_rect(&doc, "home-page");
    assert_eq!(cy, 68.0);
    assert_eq!(cy + ch, H as f32);

    // Web gibi: hesap düğmesi sağ üstte, daraltma düğmesi kenar çubuğunun altında
    let (ax, ay, aw, _) = element_rect(&doc, "account-button");
    assert!(ax + aw > W as f32 - 40.0 && ay < 68.0, "hesap düğmesi sağ üstte olmalı ({ax},{ay})");
    let (bx, by, _, _) = element_rect(&doc, "collapse-button");
    assert!(bx < 232.0 && by > H as f32 - 60.0, "daraltma düğmesi kenar çubuğunun altında olmalı ({bx},{by})");
    {
        let inner = doc.inner.borrow();
        assert!(inner.get_element_by_id("account-menu").is_none(), "menü kapalı başlar");
    }
    let rgba = snapshot(&mut doc);
    assert_eq!(px(&rgba, 5, 300), [0x14, 0x16, 0x1C], "kenar çubuğu rengi");
    assert_eq!(px(&rgba, W - 5, H - 5), [0x0E, 0x0F, 0x13], "zemin rengi");
    save_png("ana-sayfa.png", &rgba);
}

#[test]
fn collapsed_sidebar_comes_from_prefs() {
    let mut doc = build(AppProps {
        start: Some(Route::Settings),
        prefs: LocalPrefs { sidebar_collapsed: true, ..Default::default() },
        ..signed_in()
    });
    let (_, _, w, _) = element_rect(&doc, "sidebar");
    assert_eq!(w, 72.0);
    let text = text_of(&doc.inner.borrow());
    assert!(!text.contains("KÜTÜPHANE") && !text.contains("Kütüphane "), "daraltılmışken bölüm başlıkları gizli olmalı");
    assert!(text.contains("Hareketi azalt"));
    save_png("ayarlar-dar.png", &snapshot(&mut doc));
}

/// Giriş yapılmamışken Hesap sayfası web'deki giriş formunu gösterir; ağa gidilmez (depo boş)
#[test]
fn signed_out_shows_full_screen_login_like_web() {
    // Hangi sayfadan açılırsa açılsın: web'deki gibi kenar çubuğu ve üst çubuk yok, yalnızca giriş
    // Vitrin kapakları reqwest ile istenir: Tokio çalışma zamanı gerekir (uygulamada dioxus-native sağlar)
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();
    for route in [Route::Home, Route::Anime, Route::Account, Route::DesignSystem] {
        let mut doc = build(signed_out(route));
        settle(&mut doc);
        let inner = doc.inner.borrow();
        let text = text_of(&inner);
        for t in [
            "Tekrar hoş geldin",
            "Arşivine devam etmek için giriş yap.",
            "KULLANICI ADI YA DA E-POSTA",
            "ŞİFRE",
            "Şifremi unuttum",
            "Giriş yap",
            "Hesabın yok mu?",
            "Kayıt ol",
            "İzlediğin her şey,",
            "tek bir arşivde.",
            "medya arşivi",
        ] {
            assert!(text.contains(t), "{route:?}: '{t}' yok");
        }
        for id in ["auth-screen", "auth-showcase", "login-user", "login-password", "login-submit"] {
            assert!(inner.get_element_by_id(id).is_some(), "{route:?}: #{id} yok");
        }
        for id in ["sidebar", "profile-chip", "topbar", "content"] {
            assert!(inner.get_element_by_id(id).is_none(), "{route:?}: girişsizken #{id} görünmemeli");
        }
        drop(inner);
        if route == Route::Home {
            // Web gibi iki sütun: solda vitrin (%55), sağda form
            let (_, _, sw, _) = element_rect(&doc, "auth-showcase");
            assert!((sw - W as f32 * 0.55).abs() < 40.0, "vitrin genişliği {sw}");
            save_png("giris.png", &snapshot(&mut doc));
        }
    }
}

#[test]
fn every_route_renders() {
    // Anime sayfası açılışta sunucudan liste ister (spawn): Tokio bağlamı gerekir.
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();
    for route in [
        Route::Home,
        Route::Anime,
        Route::Watchlist,
        Route::Waitlist,
        Route::Series,
        Route::Movies,
        Route::Books,
        Route::Manga,
        Route::Library,
        Route::Readlist,
        Route::Salon,
        Route::Settings,
        Route::DesignSystem,
    ] {
        let doc = build(props(route));
        let inner = doc.inner.borrow();
        assert!(inner.get_element_by_id(&format!("page-{route:?}")).is_some(), "{route:?} sayfası yok");
        assert!(text_of(&inner).contains(route.label()), "{route:?} başlığı yok");
        let active = inner.get_element_by_id(&format!("nav-{route:?}")).unwrap();
        assert!(inner.get_node(active).unwrap().attr(blitz_dom::local_name!("class")).unwrap().contains("active"));
    }
}

#[test]
fn design_system_gallery_shows_component_states() {
    let mut doc = build(demo("components", 240, true));
    let text = text_of(&doc.inner.borrow());
    for expected in [
        "Bileşenler ve denemeler",
        // Bölüm başlıkları Türkçe kurala göre büyük harfle yazılır (i → İ)
        "DÜĞMELER",
        "GİRDİLER",
        "FİLTRELER",
        "Kaydediliyor",
        "Arşivde ara",
        "0 ya da daha büyük olmalı",
        "Yalnızca sen görürsün",
        "Puana göre",
        "72 / 100",
        "Temizle",
        "TAMAMLANAN",
        "Liste yüklenemedi",
        "Tekrar dene",
        "Sonuç yok",
    ] {
        assert!(text.contains(expected), "'{expected}' çizilmedi");
    }
    save_png("tasarim-sistemi.png", &snapshot(&mut doc));
}

#[test]
fn grid_virtualization_renders_only_visible_rows() {
    let mut doc = build(demo("grid", 5000, true));
    let cards = count_ids(&doc, "card-", 5000);
    // 1360px pencerede 6 sütun × (görünür ~2 + 1 + 2 önden çizim) satır
    assert!(cards > 0 && cards <= 60, "çizilen kart: {cards}");
    let text = text_of(&doc.inner.borrow());
    assert!(text.contains("5000 / 5000 örnek kayıt"));
    let (_, _, card_w, card_h) = element_rect(&doc, &first_id(&doc, "card-", 5000));
    assert_eq!((card_w, card_h), (160.0, 300.0));
    save_png("izgara.png", &snapshot(&mut doc));
}

/// Web'deki anime tablosuyla aynı sütunlar, sayfa başına 10 satır, sayfalama satırı
#[test]
fn anime_table_matches_web_columns_and_pagination() {
    let mut doc = build(demo("table", 240, true));
    let text = text_of(&doc.inner.borrow());
    for label in ["KAPAK", "İSİM", "DURUM", "İLERLEME", "BÖLÜM", "PUAN", "FORMAT", "TÜRLER", "İŞLEMLER"] {
        assert!(text.contains(label), "{label} başlığı yok");
    }
    let order: Vec<f32> = ["Cover", "Name", "AnimeStatus", "WatchStatus", "TotalNumberOfEpisodes", "Score", "IsMovie", "Genre", "__button"]
        .iter()
        .map(|id| element_rect(&doc, &format!("th-{id}")).0)
        .collect();
    assert!(order.windows(2).all(|p| p[0] < p[1]), "başlık sırası: {order:?}");
    assert_eq!(count_ids(&doc, "arow-", 10_000), 10);
    let (_, _, _, h) = element_rect(&doc, &first_id(&doc, "arow-", 10_000));
    assert!(h >= 72.0, "satır yüksekliği {h}");
    assert!(text.contains("1–10 / 10000 anime"), "sayfalama satırı yok");
    // Hücre gösterimleri: web'deki çipler ve "Unrated"
    for t in ["Plan To Watch", "Completed", "Finished", "Currently Airing", "Unrated", "Film", "TV"] {
        assert!(text.contains(t), "{t} hücresi yok");
    }
    assert!(doc.inner.borrow().get_element_by_id("page-first").is_some());
    assert!(doc.inner.borrow().get_element_by_id("page-last").is_some());
    save_png("tablo.png", &snapshot(&mut doc));
}

/// Gizli sütunlar ve sayfa başına satır yerel tercihten gelir
#[test]
fn anime_table_view_settings_come_from_prefs() {
    let mut p = demo("table", 240, true);
    p.prefs.table_rows_per_page = 20;
    p.prefs.table_hidden_columns = vec!["Genre".into(), "__button".into()];
    let doc = build(p);
    assert_eq!(count_ids(&doc, "arow-", 10_000), 20);
    let inner = doc.inner.borrow();
    assert!(inner.get_element_by_id("th-Genre").is_none());
    assert!(inner.get_element_by_id("th-__button").is_none());
    assert!(inner.get_element_by_id("th-Name").is_some());
}

#[test]
fn sortable_list_renders() {
    let doc = build(demo("sortable", 240, true));
    assert_eq!(count_ids(&doc, "sort-row-", 20), 10);
    let (_, y0, _, h) = element_rect(&doc, "sort-row-0");
    let (_, y1, _, _) = element_rect(&doc, "sort-row-1");
    assert_eq!(h, 52.0);
    assert_eq!(y1 - y0, 52.0);
}

/// Stylo CSS animasyonları zamanla ilerliyor mu: `k-rise-in` (600 ms) opaklığı 0'dan 1'e götürür.
#[test]
fn css_keyframe_animation_progresses() {
    let mut doc = build(demo("motion", 240, true));
    settle_at(&mut doc, 0.0);
    let start: f32 = style_of(&doc, "motion-rise", "opacity").parse().unwrap_or(-1.0);
    settle_at(&mut doc, 0.3);
    let mid: f32 = style_of(&doc, "motion-rise", "opacity").parse().unwrap_or(-1.0);
    settle_at(&mut doc, 2.0);
    let end: f32 = style_of(&doc, "motion-rise", "opacity").parse().unwrap_or(-1.0);
    println!("animasyon opaklığı: t=0 → {start}, t=0.3 → {mid}, t=2 → {end}");
    assert!(start < 0.5, "başta saydam olmalı: {start}");
    assert!(mid > start && mid < 1.0, "ortada ara değer olmalı: {mid}");
    assert!((end - 1.0).abs() < 1e-3, "sonda tam görünür olmalı: {end}");
}

/// CSS `transition`: sınıf değişince genişlik bir anda değil zamanla değişir.
#[test]
fn css_transition_interpolates_width() {
    static WIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    #[component]
    fn TransitionProbe() -> Element {
        let wide = || WIDE.load(std::sync::atomic::Ordering::SeqCst);
        rsx! {
            style { ".bar {{ width: 100px; height: 10px; transition: width 1s linear; }} .bar.wide {{ width: 500px; }}" }
            div { id: "bar", class: if wide() { "bar wide" } else { "bar" } }
        }
    }
    let mut doc = build_vdom(VirtualDom::new(TransitionProbe));
    settle_at(&mut doc, 9.0);
    assert_eq!(element_rect(&doc, "bar").2, 100.0);
    WIDE.store(true, std::sync::atomic::Ordering::SeqCst);
    doc.vdom.mark_dirty(ScopeId::APP);
    settle_at(&mut doc, 10.0);
    let w0 = element_rect(&doc, "bar").2;
    settle_at(&mut doc, 10.5);
    let w1 = element_rect(&doc, "bar").2;
    settle_at(&mut doc, 12.0);
    let w2 = element_rect(&doc, "bar").2;
    println!("geçiş genişliği: {w0} → {w1} → {w2}");
    assert_eq!(w2, 500.0);
    assert!(w1 > 100.0 && w1 < 500.0, "ara karede genişlik ara değerde olmalı: {w1}");
}

/// Performans ölçümü (CPU; `cargo test --release -- --nocapture perf`). Her zaman geçer.
#[test]
fn perf_layout_and_paint_costs() {
    for (count, virtualize) in [(240, true), (5000, true), (240, false), (1500, false)] {
        let t0 = Instant::now();
        let mut doc = build(demo("grid", count, virtualize));
        let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

        // Giriş animasyonu bitsin (t=0'da sayfa saydam, çizim gerçekçi olmaz)
        settle_at(&mut doc, 30.0);
        let t1 = Instant::now();
        let _ = paint(&doc);
        let paint_ms = t1.elapsed().as_secs_f64() * 1000.0;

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

#[test]
fn anime_page_has_web_controls() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();
    let doc = build(props(Route::Anime));
    let inner = doc.inner.borrow();
    let text = text_of(&inner);
    for expected in ["Anime arşivi", "Filtreler", "Sütun"] {
        assert!(text.contains(expected), "Anime sayfasında {expected:?} yok");
    }
    for id in ["view-grid", "view-table"] {
        assert!(inner.get_element_by_id(id).is_some(), "{id} yok");
    }
}

#[test]
fn anime_search_is_in_top_bar_on_every_page_like_web() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();
    for route in [Route::Home, Route::Watchlist, Route::Settings, Route::Account] {
        let doc = build(props(route));
        let inner = doc.inner.borrow();
        assert!(inner.get_element_by_id("anime-search").is_some(), "{route:?}: üst çubukta anime araması yok");
        assert!(text_of(&inner).contains("Anime ara…"), "{route:?}: yer tutucu yok");
    }
}

/// 5 000+ kayıtlık gerçek anime kart ızgarası (Anime sayfasındaki `AnimeGrid`): yalnızca görünen
/// satırlar çizilir, DOM düğümü kayıt sayısıyla büyümez. Ölçümler `--nocapture` ile görünür.
#[test]
fn anime_grid_with_5000_records_stays_bounded() {
    use kiroku_desktop::components::anime_grid::AnimeGrid;
    use kiroku_desktop::components::table::ActionAccess;
    use kiroku_desktop::models::Anime;
    use kiroku_desktop::state::ui::Ui;

    #[component]
    fn Probe(count: usize) -> Element {
        use_context_provider(Ui::new);
        let items: Vec<Anime> = (0..count)
            .map(|i| Anime {
                id: i as i64 + 1,
                name: format!("Yük Testi {i:04}"),
                anime_status: "Finished".into(),
                total_episodes: 12,
                mal_score: 7.5,
                genre: "Action, Drama".into(),
                ..Default::default()
            })
            .collect();
        rsx! {
            style { {kiroku_desktop::theme::stylesheet(true, Default::default(), "mor")} }
            div { style: "width: {W}px; height: {H}px; display: flex; flex-direction: column;",
                AnimeGrid {
                    items,
                    columns: 5,
                    has_more: false,
                    access: ActionAccess { logged_in: true, ..Default::default() },
                    on_action: |_| {},
                    on_open: |_| {},
                    on_load_more: |_| {},
                }
            }
        }
    }

    let mut nodes = Vec::new();
    for count in [240usize, 5000, 10_000] {
        let t0 = Instant::now();
        let mut doc = build_vdom(VirtualDom::new_with_props(Probe, ProbeProps { count }));
        let build_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        doc.vdom.mark_dirty(ScopeId::APP);
        settle(&mut doc);
        let relayout_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let n = doc.inner.borrow().tree().len();
        println!("anime ızgarası: {count:>6} kayıt → DOM düğümü {n:>5}, kurulum {build_ms:>7.1} ms, yeniden çizim {relayout_ms:>7.1} ms");
        nodes.push(n);
    }
    assert!(nodes[1] < nodes[0] + 200 && nodes[2] < nodes[0] + 200, "DOM kayıt sayısıyla büyümemeli: {nodes:?}");
}
