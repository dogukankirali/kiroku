# Kiroku Masaüstü: mimari

## 1. İki önyüz, tek backend

```
               ┌──────────────────────────┐      ┌───────────────────────────────┐
               │ Kiroku Web (değişmez)     │      │ Kiroku Masaüstü (yeni)         │
               │ Next.js 15 · React 19 ·   │      │ Rust · Dioxus 0.8 · Blitz ·    │
               │ MUI 6 · statik export     │      │ Vello/wgpu · Tokio · reqwest   │
               └────────────┬─────────────┘      └──────────────┬────────────────┘
                            │  HTTPS /api (JSON, Bearer)         │
                            ▼                                    ▼
               ┌────────────────────────────────────────────────────────────────┐
               │ Cloudflare Worker (Hono, TypeScript) — tek doğruluk kaynağı     │
               │ D1 (SQLite + trigger'lar) · Cron (yayın takibi, Kitsu) · Resend │
               │ OMDb, Google Books vekil uçları · Web Push (yalnızca web)       │
               └────────────────────────────────────────────────────────────────┘
                            ▲                                    ▲
             Kiroku Tracker/Sync eklentisi                  AniList GraphQL, Open Library
             (Chrome/Firefox, MV3, değişmez)                (her iki istemciden doğrudan)
```

- Web ve masaüstü birbirinden **bağımsız** derlenir ve dağıtılır; biri diğerini çalıştırmaz, kod paylaşmaz (dil farklı). Paylaşılan tek şey HTTP sözleşmesi (API_COMPATIBILITY.md).
- Backend'de değişiklik yok. Ayrı hesap ya da ayrı veritabanı yok; D1'in yerine yerel SQLite konmaz.
- AniList istekleri Worker'a taşınmaz (Workers çıkış IP'leri engelli); masaüstü web gibi doğrudan AniList'e gider.

## 2. Depo yapısı

```
kiroku/
├── frontend/   # mevcut Next.js (dokunulmadı)
├── worker/     # mevcut Worker + migration'lar (dokunulmadı)
├── extension/  # mevcut eklenti (dokunulmadı)
├── desktop/    # YENİ, bağımsız Cargo workspace
│   ├── Cargo.toml        # dioxus/blitz sürümleri "=" ile sabit
│   ├── src/              # §3'teki katmanlar (Faz 2)
│   ├── tests/headless.rs # pencere açmadan yerleşim + CPU çizim testleri
│   └── scripts/e2e-linux.sh
└── docs/desktop/         # bu belgeler
```

Kök `.gitignore`'a dokunmamak için `desktop/.gitignore` kendi `target/` klasörünü dışlar. Mevcut CI (`.github/workflows/ci.yml`) yalnızca worker ve frontend'i derler ve değişmedi. Masaüstü için ayrı `.github/workflows/desktop.yml` yalnızca `desktop/**` değişince Windows runner'da çalışır: fmt, clippy, `cargo test`, GPU+CPU sürüm derlemesi, WebView denetimi.

## 3. Masaüstü katmanları

Faz 2–3'te kurulan yapı (✅ var, ○ sonraki fazlar):

```
desktop/src/
├── main.rs          ✅ logger, panik kancası, tercihleri yükle, pencereyi tercih boyutunda aç
├── app.rs           ✅ kök bileşen: bağlamlar, kabuk, global kısayollar, tercih kaydı (400 ms gecikmeli)
├── router.rs        ✅ Route enum, kenar çubuğu düzeni (NAV), History (ileri/geri, en fazla 50)
├── config.rs        ✅ API kökü (KIROKU_API_ORIGIN, https zorunlu), sürüm, renderer adı
├── error.rs         ✅ AppError: kullanıcı metni Türkçe, teknik ayrıntı yalnızca logda
├── logging.rs       ✅ konsol + dönen dosya, KIROKU_LOG filtresi, redact(), panik kancası
├── theme/           ✅ tokens.rs (renk, boşluk, ölçü, yazı), base.css, stylesheet()
├── api/             ✅ Faz 3: mod.rs (ApiClient), auth.rs (giriş, kayıt, profil, anahtarlar)
├── state/           ✅ prefs.rs (yerel tercihler), ui.rs (Ui: bildirimler, odak, arama; Nav), session.rs (Auth: oturum)
├── components/      ✅ 28 bileşen, her biri kendi CSS'iyle (DESIGN_SYSTEM.md)
├── pages/           ✅ settings, design_system, pending (API'siz sayfaların dürüst durumu)
├── native/          ✅ paths.rs (klasörler, KIROKU_HOME), window.rs (boyut kaydı, fare geri/ileri), credentials.rs (Windows Kimlik Bilgisi Yöneticisi)
├── utils/           ✅ time.rs (zamanlayıcı), list.rs (taşıma, sayfalama)
├── models.rs        ✅ (Faz 3'te models/ altına bölünecek)
├── services/        ○ Faz 4+: kaynak başına servisler (api/ altında)
└── fixtures.rs      yalnızca tasarım galerisi ve testler
```

Bağlamlar: `Ui` ve `Nav` kök kapsamda oluşturulan `Copy` sinyal tutamaçlarıdır (`use_ui()`, `use_nav()`); `Signal<LocalPrefs>`, `Option<AppPaths>`, `AppConfig` ve `DemoConfig` `use_context` ile okunur. Headless testler `AppProps { start, prefs, demo, .. }` ile istenen sayfada başlatır; `native: false` iken pencere olayları dinlenmez.

Odak kuralı (Blitz'e özgü, RENDERER_EVALUATION L4/L12): modal, menü ve açılır listeler açılınca odağı alır, kapanınca `Ui::focus_shell()` ile sayfanın ana öğesine (ızgara/tablo) ya da kabuğa döner. Sayfa değişiminde ve odaklı bileşen kalktığında da aynı çağrı yapılır.

İlk hedef plan (Faz 0) aşağıda, karşılaştırma için:

```
desktop/src/
├── main.rs          # pencere, renderer seçimi, logger, panik kancası
├── app.rs           # kök bileşen, bağlam sağlayıcıları
├── router.rs        # Page enum + geçmiş (Dioxus router native'de denenip karar verilecek)
├── config/          # sunucu adresi, ortam, sürüm
├── models/          # serde tipleri (kaynak başına: anime, screen, book, user, notification)
├── services/        # api_client.rs (+ auth, anime, watchlist, waitlist, series, movie, book, profile, notification, anilist)
├── state/           # ayrı sinyal depoları: auth, prefs, nav, archive cache, filters, player, notifications, ui
├── components/      # tasarım sistemi bileşenleri (DESIGN_SYSTEM.md)
├── pages/           # sayfa başına modül
├── native/          # tepsi, bildirim, dosya diyaloğu, kimlik bilgisi, mpv
└── utils/
```

### 3.1 Ağ katmanı

- Tek `ApiClient` (`reqwest::Client`, rustls): taban adres, 15 sn zaman aşımı, `Authorization: Bearer` ekleme, hata gövdesini (`message` | `error`) `ApiError`'a çevirme, 401'de oturumu düşürme.
- Güvenli yeniden deneme yalnızca GET ve idempotent PUT (`/watchlist/order`) için, üstel bekleme ile; POST'lar (ör. `create-anime`) yeniden denenmez.
- İstek iptali: Dioxus görevleri (`spawn`) bileşen kaldırılınca düşer; arama yazarken önceki istek iptal edilir (sürüm sayacı).
- Loglar `tracing`; `Authorization` başlığı ve anahtarlar hiçbir zaman loglanmaz.
- Faz 3 durumu: `ApiClient` ve 401/403/5xx eşlemesi var; yeniden deneme ve iptal Faz 4'te veri istekleriyle gelecek. Anahtarı taşıyan tipler (`StoredSession`, `IssuedToken`, `ApiClient`) `Debug` çıktısında anahtarı gizler.

### 3.2 Durum

Dioxus sinyalleri ve bağlam (`use_context_provider`). Tek global yapı yok:

| Depo | İçerik | Kalıcılık |
| --- | --- | --- |
| `AuthState` (`state/session.rs`, ✅ Faz 3) | Checking / SignedOut / SignedIn{kullanıcı, çevrimdışı}; `kk_` anahtarı ve iptal için anahtar id'si | Windows Credential Manager (`keyring`); şifre saklanmaz |
| `Prefs` | pencere boyutu, kenar çubuğu, görünüm, vurgu rengi, Salon klasörleri, oynatıcı dil tercihleri | `%APPDATA%\Kiroku\prefs.json` (yalnızca yerel) |
| `ArchiveCache` | sayfa sayfa anime/dizi/kitap listeleri, ID → kayıt | Bellek; isteğe bağlı disk görsel önbelleği |
| `Filters`, `Search` | sayfa başına | Bellek (son kullanılan yerel tercihte) |
| `Player` | oynatma durumu | Bellek + yerel ilerleme |
| `Notifications` | okunmamış sayısı, liste | Bellek, yoklama |

Yerel tercihler bulut verisinden ayrı tutulur; bulut verisi yalnızca API'den gelir. İyimser güncelleme yalnızca geri alınabilir alanlarda (puan, durum, sıralama) ve hata olursa eski değere dönülerek.

## 4. Renderer

Dioxus Native: Dioxus VirtualDom → `dioxus-native-dom` mutasyon yazıcısı → Blitz DOM (Stylo stil, Taffy yerleşim, Parley metin) → anyrender → Vello (wgpu) ya da Vello CPU. Pencere ve girdi winit. Ayrıntı ve karar: RENDERER_EVALUATION.md.

- Renderer derleme özelliğiyle seçilir: `gpu` (varsayılan) ya da `cpu`. Faz 8'de kurulum paketi GPU sürümünü kurar; açılışta wgpu bağdaştırıcısı bulunamazsa CPU sürümüne geçiş (tek ikili içinde iki renderer) ayrıca araştırılacak.
- WebView yasağı CI'da denetlenir: `cargo tree -e normal | grep -iE "wry|webview|tao|webkit"` boş olmalı (Faz 2'de CI adımı).

## 5. Riskler

| Risk | Olasılık | Etki | Azaltma |
| --- | --- | --- | --- |
| Blitz/Dioxus 0.8 alfa API değişimi | Yüksek | Orta | `=` sürüm, yükseltme PR'ı, headless + e2e testleri |
| Windows'a özgü renderer hatası (DX12 sürücüsü, DPI, IME) | Orta | Yüksek | Faz 1 Windows kontrol listesi; CPU yedeği |
| Video entegrasyonu (mpv ↔ wgpu) | Orta | Yüksek | Faz 7: mpv yazılım çizimi + Blitz özel bileşeni seçildi (RENDERER_EVALUATION §5); CPU maliyeti Windows'ta ölçülecek, gerekirse donanım çözme ya da GPU doku yolu |
| Uygulama içi sürükle-bırak | Orta | Orta | Faz 4 başında küçük deneme |
| `update-anime-table` tam kayıt gereksinimi | Düşük | Yüksek (veri kaybı) | Her zaman tam kayıt + yazmadan önce tazeleme (API_COMPATIBILITY §11) |
| Google girişi | Kesin | Düşük | Şifreli giriş; Google için ayrı karar |
