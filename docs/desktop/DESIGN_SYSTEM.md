# Kiroku Masaüstü tasarım sistemi (taslak, Faz 1)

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

4 px ızgarası: `--space-1..6` = 4, 8, 12, 16, 24, 32. Köşe: 6 (menü öğesi), 10 (kart, girdi, düğme), 14 (modal). Kenar çubuğu 232 / 72 px (daraltılmış). Üst çubuk 68 px. Kart 160×300, afiş 160×240 (2:3). Izgara: sütun 160, aralık 18 yatay / 24 dikey. Sanallaştırma bu sabit satır yüksekliğine (324 px) dayanır (`app.rs::ROW_HEIGHT`); değişirse ikisi birlikte değişir.

## İkonlar

Kendi çizimimiz 24×24, 1.75 çizgi, yuvarlak uç, satır içi SVG (`components.rs::Icon`). Aynı çizgi ağırlığı her yerde; dolu ikon yok. Faz 2'de lisansı uygun bir set (ör. Lucide, ISC) değerlendirilebilir.

## Bileşen durumları

Her etkileşimli bileşen: varsayılan, hover (`--surface-2/3`), aktif/seçili (`--accent-wash` ya da 2 px `--accent` çerçeve), odak (`--accent` çerçeve; klavye odağı her zaman görünür), devre dışı (%40 opaklık, imleç yok), yükleniyor (iskelet: `--surface-2` blokları), hata (`--danger` metin + yeniden dene).

## Bileşen listesi ve durum

| Bileşen | Faz 1 | Not |
| --- | --- | --- |
| AppShell, Sidebar, NavigationItem, TopBar, PageHeader | Prototip | `app.rs`, `components.rs` |
| MediaCard, MediaGrid, MediaPoster, StatusBadge | Prototip | Sanallaştırılmış ızgara |
| SearchInput | Prototip | `placeholder` Blitz'te görünmüyor → kendi etiketi |
| Dropdown, ContextMenu, Modal, Toast | Prototip | |
| FilterChip | Prototip | Durum çipleri |
| MediaTable, MediaMetadata, RatingControl, FilterPanel, Tooltip, ConfirmationDialog, LoadingSkeleton, EmptyState (prototipte basit), Pagination, TabBar, SettingsPanel, UserAvatar, StatCard | Faz 2 | |

## Hareket

Blitz'te CSS geçişleri doğrulanmadı (RENDERER_EVALUATION L2). İlke: hareket bilgi taşır (modal açılışı 120–160 ms opaklık + 8 px kayma, hover anında). Destek yoksa animasyon eklenmez; titreşimli ya da yarım animasyon yerine anlık değişim tercih edilir.

## Ekran görüntüleri

Prototip, Linux'ta gerçek pencerede (wgpu + Vello, Xvfb):

![Açılış](img/prototip-acilis.png)
![Ayrıntı modalı](img/prototip-modal.png)
![Sağ tık menüsü](img/prototip-sag-tik.png)
![Ctrl+K arama](img/prototip-arama.png)
![Dar pencere, daraltılmış kenar çubuğu](img/prototip-dar-pencere.png)
