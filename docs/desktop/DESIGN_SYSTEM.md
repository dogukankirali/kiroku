# Kiroku Masaüstü tasarım sistemi (Faz 2)

Yön: karanlık öncelikli, sinematik ve sakin bir kişisel arşiv. Afişler sahnenin yıldızı; arayüz geri çekilir. Japon esintisi süs olarak değil, ölçü ve boşlukta: az çizgi, geniş nefes payı, tek bir sınırlı vurgu rengi, marka işareti olarak "記" (kiroku'nun ilk kanjisi). Web uygulamasının MUI görünümünden bilinçli olarak ayrışır; ortak olan yalnızca mor ailesinden vurgu.

Token'ların kaynağı tek yer: `desktop/src/theme.rs` (`color::*` sabitleri + `GLOBAL_CSS` içindeki CSS değişkenleri). Bileşenler ham hex yazmaz.

## Renk

| Token | Değer | Kullanım |
| --- | --- | --- |
| `--bg` | `#0E0F13` | Uygulama zemini ("sumi" mürekkep siyahı, hafif mavi) |
| `--surface-1` | `#14161C` | Kenar çubuğu, durum çubuğu, modal |
| `--surface-2` | `#1B1E26` | Girdi, açılır menü, kart zemini |
| `--surface-3` | `#242833` | Hover, seçili satır, bildirim |
| `--hairline` | `#2A2E3A` | 1 px ayraçlar (yalnızca gerektiğinde) |
| `--text` | `#ECEAF2` | Birincil metin (kâğıt beyazı) |
| `--text-muted` | `#A3A1B3` | İkincil metin |
| `--text-faint` | `#6E6C80` | Metadata, pasif ikon |
| `--accent` | `#8B7CF6` | Seçim, odak, birincil düğme, ilerleme ("fuji" moru) |
| `--accent-soft` | `#C4B8FF` | Aktif ikon, vurgulu etiket |
| `--accent-wash` | `rgba(139,124,246,.14)` | Aktif gezinme zemini, açık çip |
| `--success` `--warning` `--danger` `--info` | `#4CC38A` `#E8B04B` `#EF6B73` `#6BA8F0` | Durum rozetleri: Tamamlandı, Ara verildi/puan, Bırakıldı, İzleniyor |

Kurallar: vurgu ekranda aynı anda en fazla birkaç yerde; degrade yok (afişlerin kendisi dışında); gölge yalnızca yüzen katmanlarda (menü, modal). Kontrast: `--text` / `--bg` ≈ 16.1:1, `--text-muted` ≈ 7.6:1, `--accent` ≈ 5.8:1, `--text-faint` ≈ 3.8:1 (WCAG AA gövde metni için yetersiz; yalnızca ikincil metadata ve pasif ikon). Aydınlık tema Faz 6'da aynı token adlarıyla.

## Tipografi

Bundled font Faz 2'de seçilecek (lisans: OFL). Aday: **Inter** (UI, sayılar için `tnum`), Japonca için **Noto Sans JP** (OFL) gömülü alt küme. Şimdilik sistem yığını: Segoe UI Variable → Segoe UI → Yu Gothic UI/Meiryo.

| Rol | Boyut / ağırlık | Örnek |
| --- | --- | --- |
| Display | 28/700 | Ayrıntı başlığı (büyük ekran) |
| Sayfa başlığı | 20/650 + üstünde 11 px aralıklı "kicker" | "KÜTÜPHANE / Anime" |
| Bölüm başlığı | 16/600 | "Devam ettiklerin" |
| Gövde | 14/400, satır 1.45 | Açıklama, notlar |
| Kart başlığı | 13.5/600, tek satır, `ellipsis` | |
| Metadata | 12/400 `--text-faint` | "2009 · TV · 16/48 bölüm" |
| Etiket | 11/600, harf aralığı 1–1.5 px, büyük harf | "DURUM", "PUAN" |
| Sayısal | 15–28/600, tablo rakamları | İstatistik kartları, puan rozeti |

## Boşluk, köşe, ölçüler

4 px ızgarası: `--space-1..6` = 4, 8, 12, 16, 24, 32. Köşe: 6 (menü öğesi), 10 (kart, girdi, düğme), 14 (modal). Kenar çubuğu 232 / 72 px (daraltılmış). Üst çubuk 68 px. Kart 160×300, afiş 160×240 (2:3). Izgara: sütun 160, aralık 18 yatay / 24 dikey. Anime tablosu satırı en az 72 px (web ile aynı: 56 px kapak + dolgu). Sanallaştırma bu sabit ölçülere dayanır: değerler tek yerde, `theme/tokens.rs::layout` içinde; ızgara ve tablo CSS'i (`components/media.rs::css()`, `table.rs::css()`) bu sabitlerden üretilir, elle iki yerde tutulmaz. Renkler `tokens.rs` ve `base.css`'te aynı adla durur, `css_variables_match_tokens` testi eşleşmeyi korur.

## İkonlar

Kendi çizimimiz 24×24, 1.75 çizgi, yuvarlak uç, satır içi SVG (`components/icon.rs`, 35 ikon). Aynı çizgi ağırlığı her yerde; tek dolu ikon puan yıldızı.

## Bileşen durumları

Her etkileşimli bileşen: varsayılan, hover (`--surface-2/3`), aktif/seçili (`--accent-wash` ya da 2 px `--accent` çerçeve), odak (`--accent` çerçeve; klavye odağı her zaman görünür), devre dışı (%40 opaklık, imleç yok), yükleniyor (iskelet: `--surface-2` blokları), hata (`--danger` metin + yeniden dene).

## Bileşen listesi ve durum

Hepsi Faz 2'de yazıldı; "Tasarım sistemi" sayfasında (kenar çubuğunun altı) tüm durumlarıyla görülebilir.

| Bileşen | Dosya | Durumlar / davranış |
| --- | --- | --- |
| AppShell | `app.rs` | Kabuk, global kısayollar, sayfa geçişinde odak |
| Sidebar, NavigationItem | `components/shell.rs` | Etkin, hover, odak; daraltılmışken ipucu; Alt+1…9 |
| TopBar, PageHeader | `components/shell.rs` | Geri/ileri (devre dışı durumlu), bölüm + başlık, arama yuvası |
| Button, IconButton | `components/button.rs` | Birincil, ikincil, hayalet, tehlike; devre dışı, yükleniyor; Enter/Space |
| SearchInput, TextField | `components/input.rs` | Kendi yer tutucusu, temizle, kısayol ipucu; hata, ipucu, devre dışı |
| Dropdown | `components/menu.rs` | ↑/↓/Enter/Esc, dışarı tıklayınca kapanır, sağa/sola hizalı, devre dışı |
| ContextMenu | `components/menu.rs` | Fare ve Shift+F10/Menü tuşu; pencere kenarında ters açılır; devre dışı ve tehlike öğeleri |
| Modal, ConfirmationDialog | `components/overlay.rs` | Odak alır, Esc/arka plan kapatır; onayda Enter, meşgul durumu |
| Toast (ToastHost) | `components/toast.rs` | Bilgi/başarı/hata, en fazla 3, hata 6 s |
| Tooltip | `components/tooltip.rs` | Hover ve klavye odağı (saf CSS) |
| FilterChip, FilterPanel | `components/filter.rs` | Seçili, sayaç, devre dışı; panelde etkin sayısı + Temizle |
| TabBar | `components/tabs.rs` | Sayaçlı sekmeler, ←/→ |
| Pagination | `components/pagination.rs` | Üç noktalı sayfa düğmeleri, uçlarda devre dışı |
| RatingControl | `components/rating.rs` | 0–100 (web'deki gibi), sürükle, ←/→ ±1, Shift ±10, Home/End |
| StatusBadge, UserAvatar, StatCard | `components/badge.rs` | 5 izleme durumu rengi; baş harf ya da görsel; ilerleme çubuklu sayaç |
| SettingsPanel, SettingsRow, Toggle | `components/settings.rs` | Anahtar: açık/kapalı/devre dışı, geçişli |
| MediaPoster, MediaMetadata, MediaCard, MediaGrid | `components/media.rs` | Sanal ızgara, yön tuşları + PageUp/Down + Ctrl+Home/End, seçimi görünür tutan kaydırma |
| AnimeTable | `components/table.rs` | Web'deki `/anime` tablosunun birebir karşılığı: Kapak, İsim, Durum, İlerleme, Bölüm, Puan, Format, Türler, İşlemler; başlığa tıklayıp sıralama, başlığı sürükleyip sütun taşıma, tutamaçla genişlik, açılır satır, kapak önizlemesi, sayfalama (10/20/50/100), ↑/↓ + Enter |
| AnimeDetailPanel | `components/anime_panel.rs` | Açılan satırdaki özet (web `AnimeDetailPanel`) |
| TableViewSettings | `components/table.rs` | Sayfa başına satır ve görünen sütunlar (en az 2), yerel tercihte saklanır |
| GenreChips | `components/table.rs` | Türkçe tür adı, web ile aynı renk karması, ilk N + "+N" |
| LoadingSkeleton (CardSkeleton, RowSkeleton), EmptyState, ErrorState | `components/feedback.rs` | Gerçek ölçüde iskelet; eylemli boş durum; yeniden dene |
| SortableList | `components/sortable.rs` | Fareyle sürükle (canlı yer açma), Alt+↑/↓ |

Kurallar:

- Bileşenler ham renk yazmaz, `var(--…)` kullanır. Sınıf adları bileşen önekiyle yazılır: Faz 2'de rozetin `overlay` sınıfı modalın `.overlay` kuralıyla çakışıp tam ekran oldu; bu yüzden genel adlar (`overlay`, `active`…) yalnızca kendi bileşeniyle birlikte seçicide kullanılır.
- Büyük harfle gösterilen etiketler (`t-label`, tablo başlıkları) `utils::text::tr_upper` ile yazılır: CSS `text-transform` dil bilmediği için "Filtreler"i "FILTRELER" yapıyor (Türkçe büyük harf: i → İ, ı → I).
- Kaydırma kabının çevresindeki sabit parçalar (kenar çubuğu, üst çubuk, sayfa başlığı, araç çubuğu, tablo başlığı, modal başlık/altlığı) `position: relative; z-index: 2` taşır; neden: RENDERER_EVALUATION L12.
- Etkileşimli öğeler `user-select: none` (sürüklerken metin seçilmesin), dekoratif katmanlar `pointer-events: none`.

## Hareket

Stylo'nun CSS `@keyframes` animasyonları ve `transition` geçişleri Blitz'te çalışıyor; iki headless test zamana göre ara değerleri ölçüyor (opaklık t=0 → 0, t=0.3 s → 0.68, sonda 1; genişlik 100 → 300 → 500 px). Süreler: `--motion-fast` 120 ms (menü, bildirim, anahtar), `--motion-base` 180 ms (modal, sayfa geçişi). Ortak animasyonlar `base.css`'te: `k-fade-in`, `k-rise-in` (opaklık + 8 px kayma), `k-shimmer` (iskelet), `k-spin`. Ayarlar → "Hareketi azalt" tüm animasyon ve geçişleri kapatır. İlke: hareket bilgi taşır, hover anında değişir.

## Ekran görüntüleri

Faz 2, headless (Vello CPU, `cargo test` üretir):

![Tasarım sistemi](img/faz2-headless-tasarim-sistemi.png)
![Sanal kart ızgarası](img/faz2-headless-izgara.png)
![Anime tablosu, web ile aynı sütunlar](img/faz2-pencere-tablo.png)

![Açılmış satır](img/faz2-pencere-tablo-acik.png)
![Ayarlar, daraltılmış kenar çubuğu](img/faz2-headless-ayarlar-dar.png)
![API'ye bağlanmamış sayfanın durumu](img/faz2-headless-ana-sayfa.png)

Faz 2, gerçek pencerede (wgpu + Vello, Xvfb, `scripts/e2e-linux.sh`):

![Onay iletişim kutusu](img/faz2-pencere-05-onay.png)
![Ayrıntı modalı](img/faz2-pencere-11-ayrinti-modal.png)
![Sağ tık menüsü](img/faz2-pencere-13-sag-tik.png)
![Ctrl+K arama](img/faz2-pencere-14-arama.png)
![Sürükle-bırak sonrası](img/faz2-pencere-16-birakildi.png)
![Daraltılmış kenar çubuğu](img/faz2-pencere-17-ayarlar-dar.png)

Faz 1 prototipi:

![Açılış](img/prototip-acilis.png)
![Ayrıntı modalı](img/prototip-modal.png)
![Sağ tık menüsü](img/prototip-sag-tik.png)
![Ctrl+K arama](img/prototip-arama.png)
![Dar pencere, daraltılmış kenar çubuğu](img/prototip-dar-pencere.png)
