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

## Faz 2 — Masaüstü temeli

Klasör yapısı (ARCHITECTURE §3), router, tasarım token'ları ve font paketleme, bileşen kütüphanesinin geri kalanı (DESIGN_SYSTEM listesi), global kısayollar (`use_window_event`), `tracing` dosya logu (`%LOCALAPPDATA%\Kiroku\logs`), panik kancası, pencere durumu kalıcılığı, CI: Windows runner'da `cargo test`, `cargo build --release`, WebView denetimi. Teknik denemeler: CSS geçişleri, sanallaştırılmış tablo, uygulama içi sürükle-bırak.

## Faz 3 — Kimlik ve API

`api_client.rs` + servisler, `kk_` anahtarıyla giriş (`/auth/extension-token`), Windows Credential Manager, oturum sürekliliği, `GET /profile`, 401 akışı, hata tipleri; yerel `wrangler dev` ile entegrasyon testleri (`worker/.dev.vars.example`, test kullanıcısı). Google girişi kararı.

## Faz 4 — Anime deneyimi (ilk kullanılabilir sürüm)

Anime arşivi (sanal ızgara + tablo, sunucu tarafı filtre/sıralama), ayrıntı ve düzenleme (tam kayıt kuralı), tarihler, notlar, AniList araması ve ekleme, admin senkronu, Watchlist (sürükle-bırak → `PUT /watchlist/order` toplu), Waitlist. 5 000+ kayıtla test.

## Faz 5 — Diğer medya

Diziler, filmler (OMDb), kitaplar (Open Library doğrudan, Google Books Worker), ortak medya bileşenleri.

## Faz 6 — Profil ve istatistik

Profil/şifre/avatar, anahtar yönetimi, Top 10, öneriler, istatistik sayfası (grafik çözümü), bildirim merkezi (yoklama), görünüm ayarları. Manga ve Kitaplığım kapsam kararı burada uygulanır.

## Faz 7 — Salon

Teknik deneme önce: libmpv alt pencere (`wid`) ve render API → `use_wgpu` karşılaştırması. Sonra yerel kütüphane, klasör eşleme, bölüm algılama, oynatma, izler, altyazılar, %90 kuralı, devam etme, sonraki bölüm, kısayollar, mini oynatıcı. Biçim destek tablosu gerçek dosyalarla. mpv/FFmpeg LGPL dağıtımı.

## Faz 8 — Masaüstü cilası

Tepsi, Windows ile başlat, yerel bildirimler, otomatik güncelleme, kurulum paketi (MSI/MSIX ya da Velopack), ikonlar, sürümleme, imzalama, regresyon testleri.

## Bu PR'da yapılmayanlar

Ürün özelliklerinin hiçbiri (giriş, gerçek veri, düzenleme) yok: prototip yalnızca renderer'ı ölçer ve test verisi kullanır. `fixtures.rs` üretime taşınmayacak.
