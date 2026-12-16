# Renderer değerlendirmesi ve mimari karar kapısı (Faz 1)

Tarih: 15 Aralık 2026. Sürüm bilgileri crates.io'dan bu tarihte alındı; Blitz ve Dioxus Native hızlı değişiyor, Faz 2'ye başlarken yeniden kontrol edilmeli.

## 1. Özet ve öneri

**Öneri: Dioxus Native (Blitz + Vello/wgpu), `=0.8.0-alpha.4` sürümüne tam sabitlenmiş olarak, koşullu onayla.** Prototip bu yığında yazıldı; Linux'ta gerçek bir pencerede (wgpu/Vulkan ve CPU renderer) uçtan uca çalıştı ve Windows için çapraz derlendi. Windows 10/11'de elle doğrulama (§6) henüz yapılmadı; karar kapısının son adımı o.

Kısa gerekçe:

- Talimatın iki zorunlu şartı (Dioxus bileşen modeli + WebView yok) aynı anda yalnızca **Dioxus Native** ile karşılanıyor. Freya artık Dioxus kullanmıyor (§2).
- Kararlı Dioxus 0.7.10'daki Blitz 0.2 sürümü Kiroku için **yetersiz**: Dioxus'a yalnızca `mousemove/down/up`, `click`, `keydown/up/press`, `input`, `ime` olayları iletiliyor; `scroll`, `wheel`, `contextmenu`, `dblclick`, `focus/blur`, `mouseenter/leave`, sürükle-bırak yok. Sanallaştırma, sağ tık menüsü ve sürükle-bırak bu olaylar olmadan yapılamıyor. 0.8 alfa hattı (Blitz 0.3 beta) bunların hepsini ekliyor ve prototipte çalıştıkları gösterildi.
- Bedeli: alfa/beta bağımlılık. Sürümler `=` ile sabit, her yükseltme ayrı bir PR ve headless + e2e testlerle doğrulanacak.

**Karar kapısından geçiş şartları (Windows makinesinde):** §6'daki kontrol listesinin tamamı, özellikle GPU sürümünün açılması, Türkçe ve Japonca metin, IME, kaydırma ve DPI ölçeklemesi. Biri başarısız olursa CPU sürümü yedek yol; ikisi de başarısızsa bu belgeye engel olarak yazılır ve WebView'e geçilmez.

## 2. Değerlendirilen seçenekler

| Seçenek | Dioxus bileşen modeli | WebView yok | Olgunluk (Aralık 2026) | Windows | Sonuç |
| --- | --- | --- | --- | --- | --- |
| **Dioxus Native 0.7.10** (Blitz 0.2, Vello 0.6) | ✅ | ✅ | Kararlı etiketli ama Blitz 0.2 olay seti dar | wgpu DX12/Vulkan | ❌ Olay eksikleri (§1) |
| **Dioxus Native 0.8.0-alpha.4** (Blitz 0.3.0-beta.6, anyrender, Vello GPU/CPU, isteğe bağlı Skia) | ✅ | ✅ | Alfa; son sürüm 27 Kasım 2026, Blitz beta.7 9 Aralık | wgpu; CPU softbuffer yedeği | ✅ **Önerilen** |
| **Freya 0.5.4 / 0.6 alfa** (Skia) | ❌ 0.4'ten beri kendi reaktif modeli; Dioxus'a bağımlılığı yalnızca `dx` sıcak yeniden yükleme aracı | ✅ (isteğe bağlı WRY WebView eklentisi var, kullanılmazsa yok) | Kararlı 0.5.x, çok aktif | OpenGL, yazılım yedeği | ⚠️ Dioxus şartını karşılamıyor; en güçlü yedek |
| **Freya 0.3.x** (Dioxus 0.6 üzerinde) | ✅ (eski Dioxus) | ✅ | Bakımı bitmiş hat | — | ❌ Eski sürüme kilitlenmek |
| Dioxus Desktop (WRY/WebView2) | ✅ | ❌ | Kararlı | — | ❌ Yasak |
| Dioxus TUI / Blitz `blitz-html` tek başına | — | ✅ | — | — | ❌ Uygun değil |

Kaynaklar: crates.io sürüm ve bağımlılık verisi (`dioxus-native`, `blitz-*`, `freya`, `freya-core`), Dioxus Native platform sayfası, Freya 0.4 duyurusu (https://docs.freyaui.dev/posts/0.4).

### 2.1 Dioxus Native 0.8 alfa: ne var

- Pencere: winit `0.31.0-beta.4` (beta). Renderer seçimi derleme özelliğiyle: `vello-gpu` (wgpu; Windows'ta DX12/Vulkan), `vello-cpu-softbuffer` (CPU), `skia` (deneysel). Prototip `gpu` (varsayılan) ve `cpu` özelliklerini sunuyor.
- CSS motoru: Servo'nun Stylo'su (özel değişkenler `var()`, seçiciler, `:hover`, `:focus-within`, medya sorguları), yerleşim: Taffy (flexbox, grid, block, absolute). Metin: Parley + fontique (sistem fontları, `woff`), `text-overflow: ellipsis` çalışıyor.
- Olaylar (Dioxus'a iletilen): pointer/mouse ailesi, `click`, `dblclick`, `contextmenu`, `wheel`, `scroll`, `scrollend`, `resize` (ResizeObserver), `focus/blur`, klavye, `input`, IME, sürükle (`dragover`/`drop`: dosya bırakma), pointer capture.
- Dioxus 0.8 kancaları: `use_window_event` (ham winit olayları), `KeyboardShortcut`, `use_window`, `use_wgpu` (özel wgpu çizimi: video için önemli, §5).
- Erişilebilirlik: AccessKit (`accessibility` özelliği; Windows UI Automation). Ekran okuyucu ile **test edilmedi**.

## 3. Prototip: neler doğrulandı

Kod: `desktop/` (Rust 2024, bağımsız workspace). Çalıştırma: `desktop/README.md`.

| Gereksinim | Nasıl | Sonuç (Linux, Xvfb) |
| --- | --- | --- |
| Yerel pencere | winit, 1360×860, min boyut | ✅ |
| GPU çizimi | wgpu + Vello (Mesa lavapipe yazılım Vulkan sürücüsüyle; gerçek GPU yok) | ✅ Çiziyor. Gerçek GPU performansı Windows'ta ölçülecek |
| CPU yedeği | `--no-default-features --features cpu` | ✅ Pencere açılıp aynı arayüzü çizdi |
| Kenar çubuğu, daraltma | Ctrl+B ve düğme | ✅ |
| Kaydırılabilir ızgara, tek kaydırma çubuğu | `.content { overflow-y: auto }` | ✅ Fare tekerleği, `onscroll` değeri durum çubuğunda |
| Sanallaştırma | `onscroll` + `onresize` ile yalnızca görünür satırlar | ✅ 5000 kayıtta 36–48 kart çiziliyor |
| Görsel yükleme | Raster PNG (`data:` URI) afişler; AniList HTTPS kapakları için düğme | ✅ `data:` PNG; ⚠️ HTTPS kapaklar burada denenemedi (sanal makinede AniList ağı kapalı), Windows'ta denenecek |
| Metin | Türkçe (ı, İ, ş, ğ), Japonca (記録), kalın/ince, kırpma | ✅ Linux'ta CJK fontuyla. Log uyarısı: ICU4X'te Çince/Japonca satır bölme modeli yok (`complex-scripts` özelliği açılmadı) → uzun Japonca başlıkların satır kaydırması kontrol edilmeli |
| Arama girdisi | `<input>` + `oninput`, Ctrl+K ile odak | ✅ Filtreleme anlık. ⚠️ `placeholder` metni görünmüyor |
| Modal | Overlay + `stop_propagation`, Esc ve dış tıklama ile kapanma | ✅ |
| Açılır menü | Özel bileşen, dış tıklama yakalayıcı | ✅ |
| Sağ tık menüsü | `oncontextmenu` + işaretçi koordinatı | ✅ |
| Klavye | ←/→/↑/↓ seçim, Enter, Esc, Ctrl+K, Ctrl+B | ✅ (bkz. odak notu §4) |
| Fare | tıklama, çift tıklama, hover stilleri | ✅ |
| Pencere boyutu değişimi | `xdotool windowsize` → `onresize` → sütun sayısı | ✅ 6 → 3 sütun |
| SVG ikonlar | Satır içi `<svg>` | ✅ |
| WebView yok | `cargo tree` (wry/webview/tao/webkit yok); Windows .exe içe aktarım tablosu | ✅ WebView2Loader.dll yok; yalnızca dxgi, dwrite, user32, uiautomationcore vb. |

Kanıtlar: `cargo test` (12 test: modeller, sabit veri, sanal pencere hesabı, headless yerleşim/çizim), `scripts/e2e-linux.sh` (11 adım, ekran görüntüleri PR açıklamasında).

### 3.1 Performans (headless, CPU, 4 çekirdekli sanal makine, `--release`, 1360×860)

| Senaryo | DOM düğümü | İlk kurulum + yerleşim | CPU ile tam kare çizimi | Yeniden yerleşim (tüm ağaç kirli) |
| --- | --- | --- | --- | --- |
| 240 kayıt, sanallaştırma açık | 762 | 46 ms | 10 ms | 1,1 ms |
| 5000 kayıt, sanallaştırma açık | 764 | 90 ms | 12 ms | 1,4 ms |
| 240 kayıt, sanallaştırma kapalı | 3 587 | 75 ms | 8 ms | 4,7 ms |
| 1500 kayıt, sanallaştırma kapalı | 21 025 | 347 ms | 10 ms | 34 ms |

Yorum: Sanallaştırma ile düğüm sayısı arşiv boyutundan bağımsız. Sanallaştırmasız 1500 kart yeniden yerleşimde 34 ms (60 fps bütçesinin iki katı) → büyük listelerde sanallaştırma zorunlu. Tablo görünümü web'deki gibi sunucu tarafında sayfalı (sayfa başına en fazla 100 satır), bu yüzden sanallaştırma gerekmiyor. Ölçüm: `cargo test --release --test headless -- --nocapture perf`. GPU kare süresi ve bellek: Windows'ta `--features perf-log` ile ölçülecek.

Faz 2 kabuğuyla (kenar çubuğu, üst çubuk, sayfa başlığı, sekmeler, araç çubuğu dahil; Tasarım sistemi → Kart ızgarası), aynı makine:

| Senaryo | DOM düğümü | İlk kurulum + yerleşim | CPU çizim | Yeniden yerleşim |
| --- | --- | --- | --- | --- |
| 240 kayıt, sanal | 739 | 54 ms | 9 ms | 0,5 ms |
| 5000 kayıt, sanal | 746 | 184 ms | 7 ms | 0,7 ms |
| 240 kayıt, sanal değil | 3 649 | 87 ms | 8 ms | 1,7 ms |
| 1500 kayıt, sanal değil | 21 087 | 431 ms | 8 ms | 9,4 ms |

İlk kurulum Faz 1'den uzun çünkü 5000 örnek afişin (PNG data URI) üretimi ve sıralaması da bu süreye giriyor; gerçek veride afişler ağdan gelecek. Yeniden yerleşim süreleri düştü. Anime tablosu web gibi sayfalı (en fazla 100 satır), bu yüzden sanallaştırılmıyor; 10 000 örnek kayıtta bir sayfa çiziliyor.

## 4. Bulunan sınırlamalar ve geçici çözümler

| # | Sınırlama | Etki | Çözüm / durum |
| --- | --- | --- | --- |
| L1 | Bağımlılıklar alfa/beta (dioxus 0.8 alfa, blitz 0.3 beta, winit 0.31 beta) | API kırılmaları | `=` sabitleme, yükseltme başına PR + testler |
| L2 | ~~CSS `transition`/`animation` desteği belirsiz~~ | | **Faz 2: çalışıyor.** `@keyframes` ve `transition` headless testle zamana göre doğrulandı (`css_keyframe_animation_progresses`, `css_transition_interpolates_width`) |
| L3 | `placeholder` görünmüyor | Arama/formlar | Boşken üstte gösterilen etiket (kendi bileşen) |
| L4 | Odak hiçbir öğede değilken klavye olayları kök `<html>`'e gidiyor; odaklı öğe DOM'dan kalkınca klavye olayları kayboluyor; programla verilen odakta `focus`/`blur` olayı yok | Global kısayollar | Faz 2: kısayollar kabukta (olaylar odaklı öğeden kabuğa kabarcıklanıyor). Modal/menü/ızgara/tablo kalkarken ve sayfa değişince `Ui::focus_shell()` odağı geri verir; metin girdisi bayrağı elle güncellenir |
| L5 | Japonca satır bölme modeli yok (ICU4X uyarısı) | Uzun Japonca başlıklar | `complex-scripts` özelliği denenmeli (ikili boyutu artar) |
| L6 | HTML5 `draggable` sürükle-bırak uygulama içinde yok | Watchlist sıralama | **Faz 2: çözüldü.** `SortableList` fare olaylarıyla (mousedown/move/up + `user-select: none`); gerçek pencerede e2e ile doğrulandı, klavye karşılığı Alt+↑/↓ |
| L7 | Yerel `<select>`, tarih seçici, tooltip yok/sınırlı | Formlar | Kendi bileşenlerimiz (prototipte açılır menü örneği) |
| L8 | Erişilebilirlik (AccessKit) ekran okuyucuyla test edilmedi | Erişilebilirlik | Windows Ayrıcı (Narrator) ile §6'da |
| L9 | `reqwest`'in rustls'i `aws-lc-sys` (C) derliyor | Windows MSVC derlemesinde C araç zinciri ister | Visual Studio Build Tools (C++); MinGW ile çapraz derleme burada çalıştı |
| L10 | Grafik kütüphanesi yok | İstatistikler | `plotters` SVG çıktısı → satır içi SVG, ya da `use_wgpu`/Vello ile özel çizim (Faz 6 denemesi) |
| L11 | İkili boyutu: sürüm .exe 43 MB (strip'li, GPU) | Dağıtım | LTO, `opt-level="z"` denemesi Faz 8 |
| L12 | **İsabet testi kaydırma kabının kırpmasını hesaba katmıyor** (`blitz-dom` `Node::hit_inner`): yukarı kaydırılmış ve görünmeyen içerik, üstündeki başlık/sekmelere yapılan tıklamaları alıyor | Kaydırınca başlıktaki sekme, açılır menü tıklanamıyordu (Faz 2 e2e'de bulundu) | Kaydırma kabının çevresindeki sabit parçalar `position: relative; z-index: 2`: pozitif z-index'li öğeler isabet testinde önce denenir. e2e'de regresyon adımı var (09). Blitz'e hata bildirimi önerilir |
| L13 | `pointer-events: none`, `user-select: none`, `position: fixed` | | Çalışıyor (Faz 2'de kullanıldı) |
| L14 | `<input type="password">` metni **maskelemiyor** (Faz 3'te bulundu) | Şifre ekranda açık görünürdü | `TextField { password }`: girdinin yazısı saydam (`caret-color` ile imleç görünür), üstünde eş genişlikli fontla • katmanı; göz düğmesi açıp kapatır. Headless ve e2e testte doğrulandı |
| L15 | CSS `text-transform: uppercase` Türkçe değil ("İSIM") | Büyük harfli etiketler | `utils::text::tr_upper` (i→İ, ı→I) metinde uygulanır |
| L16 | Üst çubuğun içindeki `position: absolute` açılır menü, kardeşi olan `position: fixed` tıklama yakalayıcının altında kalıyor (z-index'i daha yüksek olsa da) | Hesap menüsü tıklanamıyordu (e2e'de bulundu). Faz 5'te aynı sorun tüm `Dropdown`larda görüldü (Anime sıralama, Diziler/Kitaplar filtreleri) | Menü de `position: fixed` (bağlam menüsü gibi). `Dropdown` Faz 5'ten beri tetikleyicinin `get_client_rect` dikdörtgeninden konumlanan sabit menü kullanıyor (`dropdown_menu_style`, aşağı sığmazsa yukarı açılır). `Modal` içinde açılış animasyonunun `transform`u sabit torunların kapsayıcısı olduğundan orada mutlak konum kalır (`InModal` bağlamı). e2e regresyon adımı: `e2e-auth-linux.sh` menüden çıkış |
| L17 | Hata ayıklama derlemesi + yazılım çizimi (lavapipe) sürekli animasyonda (giriş ekranı mozaiği) girdiyi geciktiriyor | Yalnızca geliştirme ortamı | Sürüm derlemesi akıcı; e2e betikleri sürüm ikilisiyle çalıştırılır. "Hareketi azalt" tercihi animasyonu kapatır |
| L18 | Odaklanamayan bir öğeye tıklamak odağı boşa düşürür; tıklama yayılımı durdurulmuşsa kabuk odağı geri alamaz ve klavye kısayolları ölür | Orta | Satır/kart işlem düğmelerinin kapsayıcısı yayılımı kendisi durdurur ve odağı kabuğa geri verir (`cell-actions`, `acard-actions`) |
| L19 | Çok satırlı `<textarea>` düzenleyicisi ilk kurulurken metni `value` niteliğinden değil içerikten alıyor; sonradan gelen `value` değişiklikleri işleniyor | Var olan not/özet düzenleme penceresi açılınca boş görünürdü (Faz 5'te bulundu) | `TextField { multiline }` ilk değeri ayrıca içerik olarak da yazar; sonraki güncellemeler `value` ile |
| L20 | Boş, `position: fixed` bir kap (bildirim alanı `.toast-host`) yüksekliği sıfır olsa da alt kenarı boyunca tıklamaları yutuyor | Manga okuyucunun alt çubuğunda kaydırıcının sağ yarısı tıklanmıyordu (Faz 5'te bulundu); uygulamanın her yerinde aynı bölge etkiliydi | `.toast-host { pointer-events: none }`, bildirimlerin kendisi `pointer-events: auto` |
| L21 | `blitz_dom` yüklenen her görselin adresini INFO düzeyinde yazıyor, `data:` adresleri dahil (satır başına onlarca KB) | Okuyucuda günlük dosyası dakikada MB'larca büyüyordu | Varsayılan günlük süzgecinde `blitz_dom=warn` |

## 5. Native oynatma seçenekleri (Salon, Faz 7)

| Seçenek | Lisans | Biçimler | Blitz ile entegrasyon | Değerlendirme |
| --- | --- | --- | --- | --- |
| **libmpv** (`libmpv2` 7.0.1) | mpv LGPL-2.1+ (GPL derlemesi de var); FFmpeg LGPL/GPL derlemeye bağlı | FFmpeg'in tüm kapsayıcıları (MP4, MKV, WebM), libass ile ASS/SSA, SRT, VTT, PGS | (a) `wid` ile Salon alanına konumlanan alt HWND, (b) render API (OpenGL FBO ya da yazılım) → `use_wgpu` dokusu | **Önerilen.** (a) en basit ve en verimli; arayüz kontrolleri ayrı bir üst pencere/katman ister. (b) tam bütünleşik ama OpenGL↔wgpu paylaşımı Windows'ta zor; yazılım render 1080p'de CPU maliyetli |
| mpv harici süreç (JSON IPC) | Aynı | Aynı | Ayrı pencere ya da `--wid` | Yedek; en düşük entegrasyon riski |
| GStreamer (`gstreamer-rs`) | LGPL | Eklentilere bağlı | appsink → doku | Windows dağıtımı ağır |
| FFmpeg + kendi oynatıcı (`ffmpeg-next`) | LGPL/GPL | Geniş | Kendi senkronizasyonu | Çok iş; önerilmez |

FFmpeg/mpv dağıtımı: LGPL derlemesi dinamik bağlanır (`mpv-2.dll`), kaynak/teklif bildirimi ve lisans metni kurulum paketine eklenir; GPL bileşenli (x264 vb.) derleme kullanılmaz.

**Faz 7'de seçilen yol: libmpv yazılım çizimi + Blitz özel bileşeni.** `libmpv2` crate'i yerine kendi küçük bağlayıcımız (`native/mpv.rs`) var: libmpv çalışma anında `libloading` ile yüklenir (Windows'ta exe'nin yanındaki `libmpv-2.dll`), derleme sırasında mpv gerekmez. mpv `MPV_RENDER_API_TYPE_SW` ile `rgb0` biçiminde bir arabelleğe çizer; arabellek `blitz_dom::Widget` olarak (`object` öğesi) Vello sahnesine resim olarak verilir. mpv'nin güncelleme geri çağrısı pencereye yeniden çizim isteği gönderir; duraklatılmışken sarma gibi komutlardan sonra birkaç kare zorla çizilir. Alt pencere (`wid`) yolu seçilmedi, çünkü denetimler, ayar menüsü ve altyazı videonun üstünde normal arayüz olarak durmalı (web ile aynı deneyim); OpenGL↔wgpu doku paylaşımı Windows'ta riskli. Bedeli CPU: sanal makinede (GPU yok) 1080p24'te bir çekirdeğin ~%120'si, düşen kare 90 sn'de 1/2. Gerçek GPU'lu Windows'ta ölçülecek; yetersiz kalırsa önce mpv donanım çözme (`hwdec`), sonra GPU doku yolu denenecek.

Denenen biçimler FEATURE_PARITY "Denenen biçimler" tablosunda. PGS/VobSub, Windows DLL'i ve ses çıkışı denenmedi. Paketteki `libmpv-2.dll` (shinchiro derlemesi) x264 ve x265 içerdiği için GPL'dir; kurulum paketi lisans metnini ve kaynak bağlantılarını gösterir (`desktop/installer/LICENSES.txt`).

## 6. Windows 10/11'de yapılacak doğrulama (bekliyor)

Sanal makinede Windows çalıştırılamadığı için bu adımlar kişinin bilgisayarında yapılmalı. İki yol var:

**A. Hazır .exe ile (en hızlı):** Kiroku proje dosyalarındaki `desktop-prototype/kiroku-desktop-gpu.exe` ve `kiroku-desktop-cpu.exe` (bu daldan MinGW ile çapraz derlendi; yalnızca Windows sistem DLL'lerine bağlı, kurulum gerekmez; imzasız olduğu için SmartScreen "Ek bilgi → Yine de çalıştır" ister). SHA-256: GPU `9f1ec3a2…add899b`, CPU `d505a705…cbc4b4f`.

**B. Kaynaktan:**
```powershell
# Bir kez: Rust (https://rustup.rs) ve Visual Studio Build Tools 2022 "C++ ile masaüstü geliştirme"
git fetch origin claude/project-thread-u80uet
git checkout claude/project-thread-u80uet
cd desktop
cargo test                      # 12 test geçmeli
cargo run --release             # GPU (wgpu/DX12)
cargo run --release --no-default-features --features cpu   # CPU yedeği
cargo run --release --features perf-log                    # kare süreleri konsola
$env:KIROKU_PROTO_ITEMS=5000; cargo run --release           # büyük arşiv
```

Kontrol listesi (her satıra ✅/❌ ve Windows sürümü, GPU modeli, ekran ölçeği):

1. Pencere açılıyor, başlık "Kiroku", kenar çubuğu, üst çubuk, kart ızgarası ve alttaki durum çubuğu görünüyor; durum çubuğu "Renderer: GPU (wgpu + Vello)" diyor.
2. %125 / %150 ekran ölçeğinde metin ve ikonlar net, düzen bozulmuyor; pencere iki farklı DPI'lı ekran arasında taşınınca yeniden ölçekleniyor.
3. Türkçe karakterler (İ, ı, ş, ğ, ç, ö, ü) ve sol üstteki "記", "記録" doğru görünüyor (Yu Gothic UI/Meiryo).
4. Fare tekerleği ve dokunmatik yüzeyle ızgara akıcı kayıyor; durum çubuğundaki "Kaydırma" değeri artıyor; tek bir kaydırma çubuğu var.
5. Karta tıkla → mor çerçeve; ←/→/↑/↓ seçimi taşıyor; Enter ayrıntı modalını açıyor; Esc kapatıyor; modal dışına tıklamak kapatıyor.
6. "Ada göre (A-Z)" açılır menüsü açılıyor, "Puana göre" seçilince sıralama değişiyor.
7. Ctrl+K arama kutusuna odaklanıyor; Türkçe Q klavyede "kaze", "ı", "ğ" yazılabiliyor; liste anında süzülüyor.
8. Japonca IME (Microsoft IME) ile arama kutusuna "きおく" yazılabiliyor (aday penceresi doğru yerde).
9. Karta sağ tık → menü imlecin yanında; "Tamamlandı olarak işaretle" rozeti değiştiriyor.
10. Pencere küçültülüp büyütülünce sütun sayısı değişiyor, tam ekran (Win+↑) ve simge durumuna küçültme sorunsuz.
11. Bulut ikonu (AniList) → 50 gerçek kapak HTTPS'ten yükleniyor ve kartlarda görünüyor.
12. `KIROKU_PROTO_ITEMS=5000` ile kaydırma akıcı; Görev Yöneticisi'nde GPU ve bellek kullanımı not edildi (boşta ve kaydırırken).
13. CPU sürümü de 1–11'i geçiyor (GPU sürücüsü sorunlu makineler için yedek).
14. Ayrıcı (Narrator, Win+Ctrl+Enter) kenar çubuğu öğelerini okuyor mu (bilgi amaçlı).

Sonuçlar bu dosyanın §7'sine eklenecek.

## 7. Windows sonuçları

15 Aralık 2026, kişinin Windows makinesi, GPU sürümü (`kiroku-desktop-gpu.exe`, MinGW çapraz derleme):

| # | Madde | Sonuç |
| --- | --- | --- |
| 1 | Pencere açılıyor, GPU renderer | ✅ |
| 2 | Netlik / DPI | ✅ "iyi gibi" (ölçek oranı belirtilmedi) |
| 3 | Türkçe ve Japonca metin | Ayrıca belirtilmedi |
| 4 | Kaydırma | ✅ |
| 5 | Klavye (oklar, Enter, Esc) | ✅ |
| 6 | Açılır menü, sıralama | ✅ |
| 7 | Ctrl+K arama, Türkçe yazma | ✅ |
| 8 | Sağ tık menüsü | ✅ |
| 9–10 | Yeniden boyutlandırma, tam ekran | ✅ |
| 11 | AniList'ten gerçek HTTPS kapaklar | ✅ |
| — | Ctrl+B kenar çubuğu | ✅ |
| 8 (IME), 12 (5000 kayıt), 13 (CPU), 14 (Narrator) | Denenmedi |

Sonuç: renderer karar kapısı **geçildi**; kişi Dioxus Native 0.8 alfayı (sabit sürüm) seçti. Geri bildirim: masaüstü deneyimi web uygulamasıyla "birebir" olmalı; kapsamı (görünüm mü, özellikler mi) netleştiriliyor.
