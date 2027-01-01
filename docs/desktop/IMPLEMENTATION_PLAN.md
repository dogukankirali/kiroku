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

Kalan veri sayfaları (Ana Sayfa, Diziler, Filmler…) henüz API'ye bağlı değil; sahte veri yerine hangi fazda geleceğini söyleyen durum ekranı gösterir. Örnek veri yalnızca "Tasarım sistemi" sayfasında ve etiketli.

## Faz 3 — Kimlik ve API

Durum: **tamamlandı** (Google girişi hariç, karar bekliyor).

- [x] `api/mod.rs`: tek `ApiClient` (rustls, 15 sn zaman aşımı, `Authorization: Bearer`), hata gövdesi `message` → `error` sırasıyla okunur; 401 (anahtarla) `Unauthorized`, 403 `Forbidden`, 5xx "Sunucu hatası oluştu". Loglarda yalnızca yöntem, yol, durum ve süre; adres ve anahtar yok (`without_url`)
- [x] `api/auth.rs`: `POST /auth/extension-token` (ad: "Kiroku Masaüstü (<bilgisayar adı>)", 60 karakter), `POST /auth/register`, `POST /auth/forgot-password`, `GET /profile`, `GET/DELETE /profile/tokens`; kayıt doğrulaması web'in mesajlarıyla, şifre gücü (Zayıf/Orta/İyi/Güçlü)
- [x] `native/credentials.rs`: anahtar Windows Kimlik Bilgisi Yöneticisi'nde (`keyring`, hizmet "Kiroku Masaüstü", hesap = sunucu kökü); şifre hiç saklanmaz. `KIROKU_CREDENTIALS=memory|file` yalnızca test ve geliştirme için
- [x] `state/session.rs`: açılışta oturumu geri yükleme (`GET /profile`), 401'de oturumu düşürüp "Oturumun sona erdi" bildirimi, ağ yokken çevrimdışı oturum, çıkışta anahtarı sunucuda iptal edip yerelden silme
- [x] Web gibi girişsizken uygulama kapalı: kenar çubuğu ve sayfalar yerine tam ekran giriş düzeni (kapak mozaiği + form, `pages/account.rs` `AuthScreen`); giriş, kayıt, şifremi unuttum web'in metinleriyle. Hesap sayfası oturum özeti ve çıkış; kenar çubuğundaki kullanıcı kartı gerçek oturumu gösterir (Doğukan'ın "giriş yapmadan neden sidebar gözüksün" geri bildirimiyle)
- [x] Testler: 65 birim + 12 headless; yerel `wrangler dev` ile 2 entegrasyon testi (`KIROKU_TEST_API`); Linux'ta gerçek pencerede giriş e2e'si (`scripts/e2e-auth-linux.sh`: yanlış şifre, giriş, şifreyi göster, yeniden açılışta oturum, çıkış, loglarda anahtar/şifre olmadığı). Windows Kimlik Bilgisi Yöneticisi testi CI'daki Windows koşucusunda
- [ ] Google ile giriş: Worker'a loopback + PKCE eklemesi gerektirir (API_COMPATIBILITY §11.1), karar bekliyor
- Not: `extension-token` `lastLogin` alanını güncellemez; masaüstü girişi profilde "son giriş" olarak görünmez

Gerçek pencere (Linux e2e, yerel Worker; mozaikteki kapaklar yerel deneme görselleri): yanlış şifre ve maskeli şifre alanı, giriş sonrası hesap.

![Giriş](img/faz3-giris.png)
![Hesap](img/faz3-hesap.png)

## Faz 4 — Anime deneyimi (ilk kullanılabilir sürüm)

Anime arşivi (sanal ızgara + tablo, sunucu tarafı filtre/sıralama), ayrıntı ve düzenleme (tam kayıt kuralı), tarihler, notlar, AniList araması ve ekleme, admin senkronu, Watchlist (sürükle-bırak → `PUT /watchlist/order` toplu), Waitlist. 5 000+ kayıtla test.

İlerleme:

- ✅ Anime API istemcisi (`api/anime.rs`): liste ve `filterArray`, tek kayıt, tam kayıtla güncelleme, silme, türler, seriler.
- ✅ Anime sayfası: kart ızgarası (sonsuz kaydırma) ve tablo (sayfalama), sıralama, filtre paneli, üst çubuk aramasıyla ad filtresi, ayrıntı modalı, düzenleyici, watchlist'e ekleme, silme (admin). Yerel Worker'a karşı `scripts/e2e-anime-linux.sh` ile denendi.
- ✅ Üst çubukta canlı anime araması (web `SearchBox`): öneri listesi, klavye, "Tüm sonuçları göster".
- ✅ Düzenleyici web `AnimeForm` ile birebir (kapak, çoklu tür, seri, takvimli izleme tarihleri, notlar); "Yeni anime" (AniList araması + ekleme) ve yöneticiye silme. `scripts/e2e-anime-admin-linux.sh` sahte AniList ile dener.
- ✅ Yönetici senkronu: tümü (ilerleme kartı, durdurma) ve tek anime.
- ✅ Watchlist (sürükle-bırak ve klavyeyle sıralama, çıkarma, "İzledim, tamamla") ve Waitlist (yayınlanmamış anime ekleme, Watchlist'e taşıma) sayfaları. `scripts/e2e-lists-linux.sh` yerel Worker ve sahte AniList ile dener.
- ✅ Komut paleti (Ctrl+K): anime araması, sayfalar, yönetici işlemleri, çıkış. `scripts/e2e-palette-linux.sh`.
- ✅ Anime ayrıntı sayfası (AniList ayrıntıları, ilişkili/önerilen animeler arşive bağlı). `scripts/e2e-detail-linux.sh`.
- ✅ 5 000+ kayıt testi (yerel D1'e 5 000 kayıt eklenerek, gerçek pencerede):
  - Kart ızgarası sanal pencereyle çizilir: 240, 5 000 ve 10 000 kayıtta DOM düğümü aynı (878); yeniden çizim 5 000'de ~12 ms, 10 000'de ~21 ms (`anime_grid_with_5000_records_stays_bounded`).
  - Kaydırırken bellek sabit (~235 MB); tablo son sayfası (508/508) ve arama sunucuda süzüldüğü için kayıt sayısından bağımsız (15–70 ms).
  - Ayrıntı sayfasının "arşivde mi" kataloğu 6 istekte (~220 ms) gelir.

![Kart ızgarası](img/faz4-kartlar.png)
![Tablo](img/faz4-tablo.png)
![Düzenleyici](img/faz4-duzenleyici.png)
![Yeni anime](img/faz4-yeni-anime.png)
![Watchlist](img/faz4-watchlist.png)
![Waitlist](img/faz4-waitlist.png)
![Komut paleti](img/faz4-komut-paleti.png)
![Ayrıntı sayfası](img/faz4-ayrinti.png)

Ek (kullanıcı isteğiyle Faz 6'dan öne alındı): **Profil sayfası** web ile birebir. Başlık ve sayaçlar, en yüksek puanlı 10, sana özel öneriler (`src/discover.rs`, web `lib/discover.ts` algoritması), rewatch çarkı, profil bilgileri ve avatar, bildirim tercihi ve yayın takibi (admin), eklenti anahtarları, görünüm (karanlık/aydınlık + 20 vurgu rengi), şifre değiştirme ve "Şifremi unuttum". Yerel Worker ve sahte AniList ile gerçek pencerede denendi.

![Profil: öneriler](img/faz4-profil-oneriler.png)
![Profil: rewatch çarkı](img/faz4-profil-cark.png)
![Profil: aydınlık tema](img/faz4-profil-aydinlik.png)

## Faz 5 — Diğer medya

Diziler, filmler (OMDb), kitaplar (Open Library doğrudan, Google Books Worker), Manga (liste, bölüm kaynakları, MangaDex okuyucu, CBZ), Kitaplığım (fiziksel ciltler), Readlist (sıralama), ortak medya bileşenleri. Manga indirici eklentide kalır.

İlerleme (hepsi yerel Worker'a karşı gerçek pencerede denendi):

- ✅ Diziler ve Filmler (`pages/screen.rs`): kart/tablo, filtreler, OMDb araması, sezon/bölüm takibi, ayrıntı sayfası.
- ✅ Kitaplar (`pages/books.rs`): Open Library (doğrudan) ve Google Books (Worker) birlikte arama, ISBN, sayfa ilerlemesi, ayrıntı.
- ✅ Manga (`pages/manga.rs`, `manga_detail.rs`, `manga_reader.rs`):
  - Liste: kart/11 sütunlu tablo, Durumum/Yayın/Tür filtreleri, Listemdekiler, Plan to Read, 7 sıralama; AniList araması ve elle giriş; yönetici "AniList Sync" (10'arlık gruplar, hız sınırında bekler).
  - Ayrıntı: AniList ayrıntısı (MAL kimliğiyle de), devam et/başla, dil süzgeçli bölüm listesi, bölüm ekleme ("CBZ'den doldur"), yönetici MangaDex paneli.
  - Bölüm kaynakları: yerel klasör, WebDAV (PROPFIND) ya da HTTP dizin listesi; "Kütüphane sync" seri/bölüm dosyalarını ve `series.json`'ı okur. WebDAV parolası Windows Kimlik Bilgisi Yöneticisi'nde.
  - Okuyucu: CBZ (JPEG/PNG/WebP/GIF sayfalar, ComicInfo.xml) ve MangaDex; dikey ya da sayfa sayfa, sağdan sola, genişliğe sığdır, konum hafızası, son sayfada ilerleme kaydı, kaydırıcı, klavye (oklar, PageUp/Down, Space, `[`/`]`, Esc).
  - MangaDex bu ortamdan erişilemediği için uçtan uca denenmedi; eşleme birim testleriyle doğrulandı.
  - "Güncele gel (eklenti)" tarayıcı eklentisine bağlı olduğu için masaüstünde yok.
- ✅ Kitaplığım (`pages/library.rs`): seri kartları (sahip/toplam, istek sayısı), Hepsi/Manga/Kitap sekmeleri, arama; seri penceresinde cilt ızgarası (boş → sende var → istiyorum → boş), "1-12, 14" aralığıyla toplu ekleme, silme onayı.
- ✅ Readlist (`pages/readlist.rs`): Plan to Read kuyruğu, sürükle-bırak ve Alt+↑/↓ sıralama (yalnızca değişenler tek `PUT`), iyimser çıkarma, ad/kapaktan manga ayrıntısına geçiş.

![Diziler: tablo](img/faz5-diziler-tablo.png)
![Dizi ayrıntısı](img/faz5-dizi-detay.png)
![Kitap araması](img/faz5-kitap-arama.png)
![Kitap ayrıntısı](img/faz5-kitap-detay.png)
![Manga kartları](img/faz5-manga-kartlar.png)
![Manga ayrıntısı](img/faz5-manga-detay.png)
![Manga okuyucu](img/faz5-manga-okuyucu.png)
![Kitaplığım](img/faz5-kitapligim.png)
![Kitaplığım: seri ve ciltler](img/faz5-kitapligim-seri.png)
![Readlist](img/faz5-readlist.png)

## Faz 6 — Profil ve istatistik

İstatistik sayfası (grafik çözümü), bildirim merkezi (yoklama, Windows yerel bildirimi). Profil sayfası, anahtar yönetimi, Top 10, öneriler ve görünüm ayarları Faz 4'te tamamlandı.

İlerleme:

- ✅ Ana Sayfa (`pages/home.rs`, web `app/page.tsx`): tarihli karşılama, "Arşivdeki anime" ve "Watchlist'te bekleyen" sayaçları, sıradaki ilk 6 izleme, Kütüphane kısayolları.
- ✅ Bildirim zili (`components/notifications.rs`): okunmamış sayısı, liste, açınca okundu, 5 dakikada bir yoklama, tıklayınca ilgili sayfa. Yerel Worker ve D1'e eklenen bildirimlerle gerçek pencerede denendi.
- ✅ Yeni bildirim gelince işletim sistemi bildirimi (`native/notify.rs`). Bu ortamda D-Bus olmadığından akış günlükten doğrulandı; Windows'ta ekranda görünmesi elle denenecek.
- ➖ Ayrı İstatistikler sayfası yapılmadı: web'de yok, karar "web ile birebir" (16 Aralık 2026). Menüden kaldırıldı; kayıtlı son sayfa o ise Ana Sayfa açılır.
- Headless testler artık kapalı yerel bir porta bağlanır (açılışta istek atan sayfalar üretime gitmez).

![Ana Sayfa](img/faz6-ana-sayfa.png)
![Bildirimler](img/faz6-bildirimler.png)

## Faz 7 — Salon

Teknik deneme önce: libmpv alt pencere (`wid`) ve render API → `use_wgpu` karşılaştırması. Sonra yerel kütüphane, klasör eşleme, bölüm algılama, oynatma, izler, altyazılar, %90 kuralı, devam etme, sonraki bölüm, kısayollar, mini oynatıcı. Biçim destek tablosu gerçek dosyalarla. mpv/FFmpeg LGPL dağıtımı.

İlerleme:

- ✅ Teknik deneme: alt pencere (`wid`) yerine mpv yazılım çizimi seçildi, kare Blitz'in özel bileşenine (`components/video.rs`) resim olarak çiziliyor. Böylece denetimler, menüler ve altyazı katmanı videonun üstünde normal arayüz olarak duruyor. libmpv çalışma anında yükleniyor (`native/mpv.rs`, `libloading`); bulunamazsa Salon anlaşılır bir hata gösterir, uygulamanın geri kalanı etkilenmez.
- ✅ Video kütüphanesi (`src/video_library.rs`): HTTP sunucusu ya da yerel klasör, web ile aynı eşleme ve bölüm kuralları, anahtar kimlik kasasında.
- ✅ Salon sayfası (`pages/salon.rs`) ve oynatıcı (`components/salon_player.rs`): bölüm listesi, otomatik sonraki bölüm, %90'da izlendi kaydı, kaldığın yerden devam, ses/altyazı seçimi ve görünümü, sinema modu, tam ekran, mini oynatıcı, web'deki tüm kısayollar, altyazı bulucu, tanı bilgisi.
- ✅ Salon kenar çubuğundan kaldırıldı, web'deki gibi anime ayrıntısından açılır (`Route::Salon(id)`).
- ✅ Biçim tablosu gerçek dosyalarla (FEATURE_PARITY "Denenen biçimler").
- Yerel Worker, sahte AniList ve `scripts/manga-library.mjs` ile gerçek pencerede denendi: bölüm 1 → 2 → 3 otomatik geçiş ve D1'de izlenen sayısı, ses izi değişimi, Türkçe altyazının varsayılan seçilmesi, tercihin yeniden açılışta kalması, yanlış/doğru erişim anahtarı, kaldığı yerden devam.
- Performans (sanal makine, GPU yok, lavapipe): 1080p24'te bir çekirdeğin ~%120'si, 60 sn'de bellek 350 MB'ta sabit. Gerçek GPU'lu Windows'ta daha düşük olmalı; ölçülecek.
- Lisans: paketteki `libmpv-2.dll` (shinchiro derlemesi) büyük olasılıkla GPL bileşenli. Deneme için yeterli; Faz 8 kurulum paketinde LGPL derlemesi kullanılacak ya da lisans ayrıca incelenecek.

![Salon](img/faz7-salon.png)
![Salon ayarları](img/faz7-salon-ayarlar.png)
![Mini oynatıcı](img/faz7-mini-oynatici.png)

## Faz 8 — Masaüstü cilası

Tepsi, Windows ile başlat, yerel bildirimler, otomatik güncelleme, kurulum paketi (MSI/MSIX ya da Velopack), ikonlar, sürümleme, imzalama, regresyon testleri.

İlerleme:

- ✅ İkon ve exe bilgileri: web'deki uygulama simgesi (`frontend/src/app/icon.svg`) exe'ye, pencereye ve tepsiye; sürüm bilgisi ve Windows manifesti (Per-Monitor v2 DPI, UTF-8, Common Controls 6) `build.rs` ile gömülür.
- ✅ Tek örnek: ikinci açılış çalışan pencereyi öne getirir (`native/desktop`).
- ✅ Sistem tepsisi (`tray-icon`, WebView değil): tıklayınca pencere açılır, menüde "Kiroku'yu aç" ve "Çıkış". "Kapatınca tepside kal" (varsayılan açık): pencere kapatılınca uygulama tepside çalışır, bildirimler gelmeye devam eder; ilk seferinde bilgi bildirimi gösterilir.
- ✅ Windows ile başlat: Ayarlar → Masaüstü; `HKCU\...\Run` kaydı, pencere tepside gizli açılır (`--hidden`).
- ✅ Bildirim kimliği (AUMID `Kiroku.Desktop`): işlem kimliği ve Başlat menüsü kısayolu; Windows toast'ları "Kiroku" adıyla görünür. Taşınabilir exe'de kısayol olmadığından Windows'un varsayılan kimliği kullanılır.
- ✅ Kurulum paketi (NSIS, `desktop/installer/kiroku.nsi`): kullanıcı başına (`%LOCALAPPDATA%\Programs\Kiroku`), yönetici izni istemez; GPU ve CPU exe'leri, `libmpv-2.dll`, lisans metni; Başlat menüsünde "Kiroku" ve "Kiroku (uyumluluk modu)"; Programlar ve Özellikler'den kaldırılır, kullanıcı verisi silinmez. `scripts/build-installer.sh` ile Linux'ta ya da Windows'ta üretilir.
- ✅ Otomatik güncelleme (`src/updater.rs`): deponun GitHub Releases'ından `desktop-vX.Y.Z` yayınları (depo herkese açık, anahtar gerekmez). Açılışta ve 6 saatte bir denetlenir; Ayarlar'da "İndir ve kur" / "Bu sürümü atla". İndirilen dosya SHA-256 ile doğrulanır, sessiz kurulum çalışır ve Kiroku yeniden açılır. Sahte yayın sunucusuyla denendi.
- ✅ Yayın iş akışı (`.github/workflows/desktop-release.yml`): `desktop-vX.Y.Z` etiketi gönderilince test, GPU+CPU derlemesi, libmpv indirme (SHA-256 sabit), kurulum paketi ve GitHub Release.
- ⚠️ Lisans: paketlenen `libmpv-2.dll` x264 ve x265 içerir, yani GPL. Kurulumda lisans metni ve kaynak bağlantıları gösterilir (`installer/LICENSES.txt`).
- ➖ İmzalama yapılmadı: kod imzalama sertifikası gerekir (kişiye ait karar ve maliyet). İmzasız exe ve kurulum SmartScreen uyarısı verir; güncellemenin SHA-256 doğrulaması bütünlüğü sağlar, yayıncı kimliğini değil.
- ➖ Yapılmayanlar: global kısayollar, dosya ilişkilendirme, çökme raporu gönderme (çökme yerel günlüğe yazılıyor). Web'de karşılıkları olmadığı için kapsam dışı bırakıldı.
- Bu ortamda Windows yok: tepsi, tek örnek, Windows ile başlat, kısayol, bildirim kimliği ve kurulum yalnızca derlendi (MinGW ve `clippy --target x86_64-pc-windows-gnu`); Windows'ta elle denenecek.

## Bu PR'da yapılmayanlar

Ürün özelliklerinin hiçbiri (giriş, gerçek veri, düzenleme) yok: Faz 1 renderer'ı ölçer, Faz 2 temeli ve bileşenleri kurar. `fixtures.rs` yalnızca Tasarım sistemi sayfasında ve testlerde kullanılır, üretim verisi olarak kullanılmayacak.
