# Uygulama planı

Her faz ayrı PR(lar), her PR derlenir ve testleri geçer, belgeler faz sonunda güncellenir. Web, worker, eklenti ve migration'lar bu planın hiçbir fazında değişmez; değişiklik gerekirse ayrı onayla ayrı PR.

## Faz 0 — Depo denetimi ✅ (bu PR)

Çıktılar: ARCHITECTURE, FEATURE_PARITY, API_COMPATIBILITY, IMPLEMENTATION_PLAN, DESIGN_SYSTEM, RENDERER_EVALUATION.

## Faz 1 — Renderer prototipi ✅ (bu PR)

- [x] Renderer seçeneklerini karşılaştır (Dioxus Native 0.7 / 0.8 alfa, Freya, diğerleri)
- [x] `desktop/` prototipi: pencere, kenar çubuğu, sanallaştırılmış ızgara, görseller, metin, arama, modal, açılır menü, sağ tık, klavye, fare, yeniden boyutlandırma, GPU ve CPU renderer
- [x] `cargo test` (birim + headless yerleşim/çizim), gerçek pencerede e2e (Linux/Xvfb)
- [x] Temel performans ölçümü (headless CPU)
- [x] Windows .exe çapraz derlemesi (MinGW)
- [x] **Windows 10/11 elle doğrulama**: 11 temel madde geçti (RENDERER_EVALUATION §7); IME, 5000 kayıt, CPU sürümü ve Narrator denenmedi
- [x] **Karar kapısı**: Dioxus Native 0.8 alfa, sabit sürüm (kişi onayladı)

Kapı geçilmeden Faz 2'ye başlanmaz.

## Faz 2 — Masaüstü temeli ✅ (bu PR, aynı dal)

Kural (Doğukan): özellikler ve davranış web'le birebir, görünüm masaüstüne özgü yeni tasarım.

- [x] Klasör yapısı: `theme/`, `router.rs`, `state/`, `components/`, `pages/`, `native/`, `utils/`, `config.rs`, `error.rs`, `logging.rs` (ARCHITECTURE §3)
- [x] Tasarım token'ları (`theme/tokens.rs` ↔ `base.css`, testle eşleşme) ve token'lardan üretilen yazı ölçeği
- [x] Bileşen kütüphanesi: istenen 28 bileşen, tüm durumlarıyla; "Tasarım sistemi" sayfasında görülebilir (DESIGN_SYSTEM)
- [x] Kabuk: kenar çubuğu (daraltılabilir, ipuçlu), üst çubuk, ileri/geri geçmişi (Alt+←/→, farenin geri/ileri tuşları), Alt+1…9, Ctrl+K, Ctrl+B
- [x] `tracing` loglama: konsol + günlük dönen dosya (`%LOCALAPPDATA%\Kiroku\Kiroku\data\logs`, 7 gün), gizli değer maskeleme, panik kancası, `AppError`
- [x] Yerel tercihler (`%APPDATA%\Kiroku\Kiroku\config\prefs.json`): pencere boyutu/büyütülmüş, kenar çubuğu, son sayfa, hareketi azalt; bozuk dosya yedeklenir
- [x] Denemeler: CSS `@keyframes` ve `transition` çalışıyor (headless testle zamana göre ölçüldü), web'deki anime tablosunun birebir karşılığı (`AnimeTable`, Doğukan'ın Windows denemesindeki "sütun eksikleri ve gösterim farklılıkları" geri bildirimiyle), fare ile sürükle-bırak sıralama + Alt+↑/↓
- [x] Testler: 37 birim + 10 headless test, Linux'ta gerçek pencerede 20 adımlı e2e (`scripts/e2e-linux.sh`)
- [x] CI: `.github/workflows/desktop.yml` (Windows runner: fmt, clippy, test, GPU+CPU sürüm derlemesi, WebView denetimi, exe'ler artefakt). `ci.yml` değişmedi.
- [ ] Font paketleme: Inter yerine sistem fontları (Segoe UI Variable) kullanılıyor; lisanslı bir font gömme kararı Faz 8'e kaldı

Veri sayfaları (Ana Sayfa, Anime, Watchlist…) henüz API'ye bağlı değil; sahte veri yerine hangi fazda geleceğini söyleyen durum ekranı gösterir. Örnek veri yalnızca "Tasarım sistemi" sayfasında ve etiketli.

## Faz 3 — Kimlik ve API

`api_client.rs` + servisler, `kk_` anahtarıyla giriş (`/auth/extension-token`), Windows Credential Manager, oturum sürekliliği, `GET /profile`, 401 akışı, hata tipleri; yerel `wrangler dev` ile entegrasyon testleri (`worker/.dev.vars.example`, test kullanıcısı). Google girişi kararı.

## Faz 4 — Anime deneyimi (ilk kullanılabilir sürüm)

Anime arşivi (sanal ızgara + tablo, sunucu tarafı filtre/sıralama), ayrıntı ve düzenleme (tam kayıt kuralı), tarihler, notlar, AniList araması ve ekleme, admin senkronu, Watchlist (sürükle-bırak → `PUT /watchlist/order` toplu), Waitlist. 5 000+ kayıtla test.

## Faz 5 — Diğer medya

Diziler, filmler (OMDb), kitaplar (Open Library doğrudan, Google Books Worker), Manga (liste, bölüm kaynakları, MangaDex okuyucu, CBZ), Kitaplığım (fiziksel ciltler), Readlist (sıralama), ortak medya bileşenleri. Manga indirici eklentide kalır.

## Faz 6 — Profil ve istatistik

Profil/şifre/avatar, anahtar yönetimi, Top 10, öneriler, istatistik sayfası (grafik çözümü), bildirim merkezi (yoklama), görünüm ayarları.

## Faz 7 — Salon

Teknik deneme önce: libmpv alt pencere (`wid`) ve render API → `use_wgpu` karşılaştırması. Sonra yerel kütüphane, klasör eşleme, bölüm algılama, oynatma, izler, altyazılar, %90 kuralı, devam etme, sonraki bölüm, kısayollar, mini oynatıcı. Biçim destek tablosu gerçek dosyalarla. mpv/FFmpeg LGPL dağıtımı.

## Faz 8 — Masaüstü cilası

Tepsi, Windows ile başlat, yerel bildirimler, otomatik güncelleme, kurulum paketi (MSI/MSIX ya da Velopack), ikonlar, sürümleme, imzalama, regresyon testleri.

## Bu PR'da yapılmayanlar

Ürün özelliklerinin hiçbiri (giriş, gerçek veri, düzenleme) yok: Faz 1 renderer'ı ölçer, Faz 2 temeli ve bileşenleri kurar. `fixtures.rs` yalnızca Tasarım sistemi sayfasında ve testlerde kullanılır, üretim verisi olarak kullanılmayacak.
