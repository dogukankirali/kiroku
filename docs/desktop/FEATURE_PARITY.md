# Özellik eşliği: Web → Masaüstü

> **Kural (Doğukan, 15 Aralık 2026):** Özellikler ve davranış web'le **birebir** aynı olacak; görünüm masaüstüne özgü yeni tasarım (DESIGN_SYSTEM.md). Aşağıdaki her satır, web'deki davranışla yan yana karşılaştırılarak "tamam" sayılır; eksik bir davranış faz kapanışını engeller.

Kaynak: `frontend/src/app/**` (sayfalar), `frontend/src/components/**`, `frontend/src/lib/**`, worker rotaları. "Web'de" sütunu bugünkü davranışı, "Masaüstü" sütunu hedefi ve fazı gösterir. Durum: **⬜ yapılmadı** (Faz 1 sonunda tüm ürün özellikleri bu durumda; prototip yalnızca renderer'ı doğrular).

## Kabuk ve gezinme

| Özellik | Web'de (kaynak) | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Kenar çubuğu, bölümler, aktif durum | `components/layout/Sidebar.tsx`, `config/navigation.tsx` | Daraltılabilir kenar çubuğu, Ctrl+B | 2 | Prototipte var (sabit veri) |
| Üst çubuk, sayfa başlığı | `Navbar.tsx` | Web gibi yalnızca sayfa başlığı; sağ üstte avatar → hesap menüsü (kullanıcı adı, e-posta, Profil, Çıkış yap; ↑/↓, Enter, Esc). Geri/ileri düğmeleri tarayıcının düğmelerinin karşılığı | 3 | ✅ |
| Hesap menüsünde yönetici öğeleri (Notlardan içe aktar, Açık sekmelerden watchlist'e) | `Navbar.tsx`, `NotesImportDialog` | Özellikleri gelince menüye eklenir | 4 | ⬜ |
| Bildirim zili | `NotificationBell.tsx` | Üst çubukta, avatarın solunda | 6 | ⬜ |
| Kenar çubuğu alt kısmı | `Sidebar.tsx` UserCard + sürüm + « / » | Kullanıcı kartı (kullanıcı adı, Yönetici / Kullanıcı) → Profil; altında sürüm ve daraltma düğmesi (Ctrl+B) | 3 | ✅ |
| Üst çubuk araması (`SearchBox`): 2+ karakterde 200 ms sonra ilk 8 anime, kapak ve "Film / N bölüm · durum", ↑/↓, Enter, "Tüm sonuçları göster" | `Navbar.tsx`, `CommandPalette.tsx` `useAnimeSearch` | Aynı (`pages/search.rs`), her sayfada. Enter seçili animenin ayrıntı sayfasını açar, seçim yoksa Anime sayfası aramayla süzülür | 4 | ✅ |
| Komut paleti (`Ctrl K`) | `CommandPalette.tsx` (cmdk) | `pages/palette.rs`: Ctrl+K aç/kapat, üst çubuktaki "Ctrl K" ipucu da açar; Animeler (2+ harf, 200 ms, ilk 8; seçince Anime sayfasında aranır), İşlemler (yönetici: "Yeni anime ekle"), Sayfalar (+ Profil), Hesap ("Çıkış yap"); cmdk gibi bulanık süzme, ↑/↓ döngülü, Enter, Esc. "CSV ile toplu içe aktar" içe aktarma gelince eklenecek | 4 | 🟡 |
| Tema: aydınlık/karanlık, 20 vurgu rengi | `profile/AppearanceSettings.tsx`, `theme/customTheme.ts`, `localStorage` | Karanlık öncelikli; vurgu seçimi yerel tercih | 6 | ⬜ |
| Ana sayfa (sayaçlar, watchlist önizleme) | `app/page.tsx` | `pages/home.rs`: tarihli karşılama, iki sayaç, sıradaki ilk 6 izleme, Kütüphane kısayolları | 6 | ✅ |

## Anime

| Özellik | Web'de | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Grid + tablo görünümü, ızgara boyutu | `app/anime/page.tsx`, `AnimeGrid.tsx`, `CollapsibleTableV2/*`; görünüm `localStorage` | Kart ızgarası (`components/anime_grid.rs`: 5–10 sütun, sanal pencere, puan ve MAL rozetleri, watchlist işareti, üstüne gelince işlemler) ve `AnimeTable`; görünüm ve sütun sayısı tercihlerde | 4 | ✅ |
| Sonsuz kaydırma / sayfalama | `get-anime-table` `page/count` | Izgarada 24'lük sayfalarla sonsuz kaydırma, tabloda sayfalama; ikisi de `get-anime-table` | 4 | ✅ |
| Arama, filtre (tür, format, durum, puan, bölüm, seri), sıralama | `TableFilters/*`; filtreler sunucuda (`filterArray`) | Aynı `filterArray` sözleşmesi (`api/anime.rs`); filtre paneli (yayın durumu, format, watchlist, puan, bölüm sayısı, türler); üst çubuk araması (Enter) ad filtresine bağlı. Seri filtresi henüz yok | 4 | 🟡 |
| Sütun gizleme / satır sayısı | `TableViewSettings.tsx`, `localStorage` | Yerel tercih | 4 | ✅ |
| Ayrıntı, düzenleme, silme (admin) | `anime/detail`, `AnimeDetailPanel/Modal`, `AnimeEditorDialog`, `AnimeForm` | Ayrıntı modalı; düzenleyici web `AnimeForm` ile aynı alanlarda (kapak yükleme/URL, yayın durumu, TV/Film, bölüm ve "Tamamlandı", 0–100 puan, çoklu tür, seri, MAL puanı, Watchlist/Waitlist, linkler, notlar); tam kayıtla `update-anime-table`; yönetici değilse katalog alanları kilitli; yöneticiye "Sil" ve onay. Ayrıntı sayfası (`pages/anime_detail.rs`): AniList'ten konu, bilgiler, sıralamalar, bağlantılar, ilişkili animeler (arşivdeyse kendi sayfası), karakterler, spoiler'lı etiketler, öneriler. Fragman gömülmez (WebView yok): küçük resim, tıklayınca tarayıcıda açılır. "Salon'da izle" düğmesi (Faz 7) | 4 | ✅ |
| İzleme tarihleri | `WatchDates.tsx` → `/my-anime/dates` | "Başladım" / "Bitirdim": GG.AA.YYYY yazarak ya da takvimden; ileri tarih ve başlamadan önce bitiş yok; 2000-01-01 "Eski kayıt" ipucu; kayıtla birlikte gider | 4 | ✅ |
| Notlar, not içe aktarma | `NotesImportDialog.tsx`, `notesEvents.ts` | Notlar düzenleyicide çok satırlı alan (✅); notlardan içe aktarma: 6 | 4/6 | 🟡 |
| Toplu içe aktarma (CSV), dışa aktarma (CSV/XLSX) | `BulkImportDialog`, `ExportMenu`, `lib/animeCsv.ts`, `write-excel-file` | Yerel dosya diyaloğu (`rfd`) + Rust CSV/XLSX | 6 | ⬜ |
| AniList ile anime ekleme (arama) | `Services/anilist.ts` (tarayıcıdan GraphQL) | "Yeni anime" (yönetici): doğrudan AniList araması (`anilist.rs`, en az 3 harf, 400 ms), sonuç forma yazılır (türler Türkçeye çevrilir), `create-anime` | 4 | ✅ |
| AniList toplu senkron (admin): eksik bilgi, kapak, İngilizce ad | `AnimeServices.syncPending…`, `SyncProgressIndicator.tsx` | Başlıkta senkron düğmesi (çalışırken "durdur"); web ile aynı sıra: serisiz animeler (8'li) → kapak yükseltme → İngilizce adlar, gruplar arası 2 sn, AniList hız sınırında bekleme; sağ altta ilerleme kartı, iş sayfa değişince sürer. Satırda tek anime senkronu (`force`) | 4 | ✅ |
| Seri ilişkileri / başlık | `lib/seriesTitle.ts`, `lib/anilistDetail.ts` | Aynı mantık Rust'a taşınır | 4 | ⬜ |
| Kapak rengi çıkarımı | `hooks/useCoverColor.ts` (canvas) | Görsel çözülürken Rust'ta baskın renk | 5 | ⬜ |

## Watchlist / Waitlist

| Özellik | Web'de | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Plan to Watch listesi, sürükle-bırak sıralama | `app/watchlist/page.tsx`, dnd-kit → `PUT /watchlist/order` (toplu) | `pages/watchlist.rs`: aynı satırlar (sıra, kapak, çipler, ilerleme), `SortableList` ile fare sürükleme ve Alt+↑/↓; yalnızca değişen sıralar tek `PUT` ile; iyimser "Listeden çıkar"; "İzledim, tamamla" düzenleyiciyi web'deki gibi Watchlist modunda açar (`WatchStatus -1`, PTW kapalı); pencereye dönünce sessiz yenileme | 4 | ✅ |
| Trigger'larla PTW senkronu | D1 trigger'ları | Değişmez; istemci yalnızca yeniler | 4 | ✅ |
| Waitlist, yayın bilgisi | `app/waitlist/page.tsx`, `NextEpisodeAt` | `pages/waitlist.rs`: yayın durumu ve "N. bölüm · tarih" / "Başlangıç: …" / "Tarih belli değil"; AniList'te yayınlanmamışlarda arama (boşsa en çok beklenenler) ve "Ekle"; "Watchlist'e taşı", "Waitlist'ten çıkar" | 4 | ✅ |

## Diziler, filmler, kitaplar, manga

| Özellik | Web'de | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Dizi/film grid+tablo, filtre, puan, durum, bölüm, notlar, tarihler | `components/screen/*`, `ScreenService.ts` | `pages/screen.rs` | 5 | ✅ |
| OMDb araması (IMDb) | Worker `/imdb/*` | Aynı uçlar | 5 | ✅ |
| Kitaplar: başlık/yazar/ISBN, sayfa ilerlemesi | `components/book/*`, `BookService.ts` | `pages/books.rs` | 5 | ✅ |
| Open Library (tarayıcıdan), Google Books (Worker) | `BookService.ts` | Open Library doğrudan Rust'tan, Google Books Worker'dan | 5 | ✅ |
| Manga listesi, filtreler, tablo, AniList araması, yönetici AniList Sync | `app/manga/*`, `components/manga/*` | `pages/manga.rs`, `anilist_manga.rs` | 5 | ✅ |
| Manga ayrıntısı, bölüm listesi, bölüm ekleme, MangaDex bağlama/içe aktarma (yönetici) | `components/manga/MangaDetail*` | `pages/manga_detail.rs` | 5 | ✅ (MangaDex uçtan uca denenmedi: bu ortamdan erişim yok) |
| Bölüm kaynakları: WebDAV / HTTP dizini / yerel klasör, kütüphane senkronu | `lib/chapterPages.ts`, `lib/cbz.ts` | `manga_library.rs` (`zip`, `roxmltree`); parola işletim sisteminin kimlik deposunda | 5 | ✅ (yerel klasör gerçek pencerede, WebDAV/HTTP ayrıştırıcıları birim testleriyle) |
| Okuyucu: CBZ ve MangaDex, dikey/sayfa sayfa, RTL, konum hafızası, ilerleme kaydı | `components/manga/Reader*` | `pages/manga_reader.rs` | 5 | ✅ CBZ içinde yalnızca JPEG, PNG, WebP, GIF sayfalar |
| "Güncele gel" (eklentiyle bölüm yakalama) | `lib/extensionBridge.ts` | Yok: tarayıcı eklentisine bağlı | — | ➖ |
| Kitaplığım: seri/cilt takibi, istek listesi, aralıkla ekleme | `components/library/ShelfLibrary.tsx`, `/library/*` | `pages/library.rs`, `api/library.rs` | 5 | ✅ |
| Readlist: Plan to Read kuyruğu, sürükle-bırak sıralama | `app/readlist/page.tsx` | `pages/readlist.rs` (Watchlist'in `SortableList`'i) | 5 | ✅ |

## Kimlik

| Özellik | Web'de | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Girişsizken uygulamanın kapalı olması | `Layout.tsx` (AUTH_ROUTES tam ekran), `ProtectedRoute` (girişsiz → `/login`) | Girişsizken kenar çubuğu, üst çubuk ve sayfalar çizilmez; yalnızca tam ekran giriş düzeni. Açılışta oturum sorulurken bekleme ekranı | 3 | ✅ |
| Giriş düzeni (`AuthShell`): solda kayan kapak mozaiği (`/anime-showcase`, 1 hafta önbellek) ve başlık, sağda form; dar pencerede yalnızca form | `components/auth/AuthShell.tsx` | Aynı | 3 | ✅ |
| Giriş (kullanıcı adı ya da e-posta + şifre) | `app/login`, `AuthContext` (JWT, `localStorage`) | Aynı ekran; `kk_` anahtarı Windows Kimlik Bilgisi Yöneticisi'nde. İlk alan odaklı açılır | 3 | ✅ |
| Kayıt, doğrulama mesajları, şifre gücü | `app/register` | Aynı kurallar ve mesajlar; güç etiketi + 4 parçalı çubuk, "Eşleşmiyor" uyarısı | 3 | ✅ |
| Şifremi unuttum | `app/forgot-password` | Aynı uç; sıfırlama bağlantısı web'de açılır | 3 | ✅ |
| Oturumun sürmesi, süresi dolunca çıkış | JWT 24 saat, 401'de çıkış | Anahtar iptal edilene kadar; 401'de çıkış + bildirim; ağ yokken çevrimdışı | 3 | ✅ |
| Çıkış | Token silinir | Anahtar sunucuda iptal edilir ve yerelden silinir | 3 | ✅ |
| Google ile giriş | `/auth/google/*` | Worker eklemesi gerekir, karar bekliyor | 3 | ⬜ |

## Profil, istatistik, öneriler, bildirimler

| Özellik | Web'de | Masaüstü | Faz |
| --- | --- | --- | --- |
| Profil başlığı ve sayaçlar | `app/profile/page.tsx` | `pages/profile.rs`: avatar, ad, @kullanıcı adı, Yönetici rozeti, hakkında, "… tarihinden beri üye"; Anime / Tamamlanan / Ort. puan (web ilk 1000 kayıttan, masaüstü tüm sayfalardan hesaplar) | 4 | ✅ |
| Profil düzenleme, avatar, bio, şifre | `app/profile/page.tsx` → `PUT /profile` | Aynı alanlar, doğrulamalar ve metinler; "Görsel yükle" dosya penceresiyle 256 px kare JPEG data URL; "Şifremi unuttum" hesabın e-postasına sıfırlama bağlantısı gönderen pencereyi açar | 4 | ✅ |
| Eklenti anahtarları yönetimi | `/profile/tokens` | Liste, yeni anahtar (yalnızca bir kez gösterilir, panoya kopyalama), iptal; bu bilgisayarın anahtarı "Bu bilgisayar" diye işaretlenir, iptal edilirse onay sorulur ve oturum kapanır | 4 | ✅ |
| En yüksek puanlı 10 | `/profile/top-anime` | Aynı (kart tıklanınca ayrıntı sayfası) | 4 | ✅ |
| Sana özel öneriler | `DiscoverRecommendations.tsx`, `lib/discover.ts` | `src/discover.rs`: aynı algoritma (zevk profili, tohumlar, tür keşfi, devam sezonu kuralı, ağırlıklı rastgele seçim, son iki seçki cezası); Karıştır, İzleneceklere ekle, İzledim, İlgilenmiyorum (bu bilgisayarda saklanır), AniList'te aç | 4 | ✅ |
| Rewatch çarkı | `RewatchWheel.tsx` | SVG dilimler, kare kare dönen çark (4,6 s, aynı eğri), tür filtresi, kazanan kartı; "Hareketi azalt" açıksa çark anında durur | 4 | ✅ |
| Görünüm (tema, 20 vurgu rengi) | `AppearanceSettings.tsx` | Karanlık/Aydınlık ve aynı 20 renk; seçim bu bilgisayarda saklanır, yeniden başlatmadan uygulanır ("Mor" masaüstünün kendi tonu) | 4 | ✅ |
| İstatistikler | Profil ve ana sayfada sayaçlar (ayrı sayfa yok) | Web gibi: sayaçlar Ana Sayfa'da ve Profil'de. Ayrı İstatistikler sayfası **yapılmadı** (Doğukan, 16 Aralık 2026: "web ile birebir kalsın"); menüden kaldırıldı | 6 | ✅ |
| Uygulama içi bildirimler | `NotificationBell.tsx` → `/notifications` | `components/notifications.rs`: üst çubukta zil, okunmamış sayısı (99+), son 30 bildirim, açınca hepsi okundu, 5 dakikada bir yoklama, bildirime tıklayınca ilgili sayfa (web adresi uygulama içi sayfaya çevrilir) | 6 | ✅ |
| Web Push | `lib/push.ts`, `public/sw.js` | **Yok** (tarayıcıya özgü); yerine yoklamada yeni bildirim gelince işletim sistemi bildirimi (`native/notify.rs`, `notify-rust`: Windows'ta WinRT toast). Uygulama kapalıyken bildirim gelmez; tepside çalışma Faz 8 | 6 | ✅ (Windows'ta ekranda görünmesi elle denenecek) |
| Bildirim tercihi, yayın takibi (admin) | `/profile`, `/admin/airing` | Aynı anahtarlar ve "Deneme bildirimi gönder" (kayıtlı tarayıcılara gider). "Bu cihazı ekle" yok: masaüstü tarayıcı değil, yerel bildirim Faz 6 | 4 | ✅ |

## Salon

| Özellik | Web'de | Masaüstü | Faz | Durum |
| --- | --- | --- | --- | --- |
| Giriş noktası | Anime ayrıntısındaki "Salon'da izle" (`/salon?anime=`); kenar çubuğunda yok | Aynı: ayrıntı sayfasındaki düğme (`SalonButton`), menüde Salon yok, açıkken Anime seçili | 7 | ✅ |
| Kütüphane kaynağı | HTTP dosya sunucusu (`scripts/manga-library.mjs`, Caddy) ya da File System Access API (`lib/videoLibrary.ts`) | Aynı HTTP sunucusu (adres + erişim anahtarı; anahtar işletim sistemi kimlik kasasında, günlükte `key=***`) ya da doğrudan yerel klasör (izin istemi yok) | 7 | ✅ |
| Klasör ↔ anime eşleme | Ad eşleşmesi (NFKD), seçim `localStorage` (`kirokuSalonFolders`) | Aynı eşleşme kuralları (`video_library::match_folder`), seçim `prefs.json`; tek alt klasöre iniş, "Başka klasör", "Klasörü değiştir" | 7 | ✅ |
| Bölüm algılama | `parseEpisodeFile` düzenli ifadeleri, doğal sıralama | Aynı düzenli ifadeler ve sıralama; yan altyazı (Türkçe önce) | 7 | ✅ |
| Oynatıcı: oynat/duraklat, sarma, hız, ses, tam ekran, sinema modu, mini oynatıcı | `SalonPlayer.tsx` (`<video>`) | libmpv (yazılım çizimi → Blitz özel bileşeni, bkz. RENDERER_EVALUATION §5). Mini oynatıcı: pencere 480×318, her zaman üstte; Esc ya da düğmeyle geri döner | 7 | ✅ |
| Klavye kısayolları | Boşluk/K, F, T, I, M, C, J/L, ←/→, ↑/↓, <, >, N, P, 0–9, Esc; videoya tıklayınca oynat/duraklat, çift tık tam ekran; düğmelerde `title` ipucu | Aynı tuşlar ve tıklamalar; yazı alanındayken ve Ctrl/Alt ile devre dışı. Düğmelerin üzerine gelince kısayollu ipucu | 7 | ✅ |
| Ses izleri | ffprobe/ffmpeg sunucuda; tarayıcı yalnızca ilk sesi çalar | mpv tüm izleri doğrudan seçer, ffmpeg dönüştürme gerekmez; dil tercihi saklanır | 7 | ✅ |
| Altyazı seçimi ve görünümü | Dönüştürülmüş VTT, boyut/konum/arka plan/renk | Aynı seçenekler (mpv `sub-scale`, `sub-pos`, `sub-color`, `sub-back-color`); denetimler görünürken altyazı yukarı kalkar; ASS stilleri korunur | 7 | ✅ |
| Altyazı arama (Podnapisi/OpenSubtitles/AniSub) | `SubtitleFinder.tsx` + sunucu `/__subs/`; yalnızca HTTP kütüphanesinde, ayarlar menüsünde | HTTP kütüphanesinde aynı sunucu uçları. Yerel klasörde de var (web'de yok): uygulama Podnapisi'de arar, zip'ten bölüm numarası eşleşen dosyayı alır, Türkçe Windows-1254'ü UTF-8'e çevirir, videonun yanına `<ad>.<dil>.srt` yazar (`src/subtitle_search.rs`). Düğme oynatıcının altında da görünür | 7 | ⚠️ Sahte Podnapisi sunucusuyla uçtan uca denendi (arama, indirme, kaydetme, oynatıcıda görünme); gerçek siteye bu ortamdan erişilemedi. RAR paketleri açılmaz |
| %90 izlenince bölüm sayısı artar | `app/salon/page.tsx` (`WATCHED_AT = 0.9`, `update-anime-table` tam kayıtla) | Aynı eşik, tam kayıtla güncelleme, bildirim | 7 | ✅ |
| Kaldığın yer, sonraki bölüm | `localStorage` (`kirokuSalon`) | `config/salon-positions.json` (4 sn'de bir, %90'da silinir, en çok 1000 kayıt); bitince sonraki bölüm | 7 | ✅ |
| Tanı bilgisi | Yok (tarayıcı) | Ayarlar → "Tanı bilgisi…": mpv sürümü, codec'ler, düşen kare, adres anahtarı gizli; "Kopyala" | 7 | ✅ (masaüstüne özgü) |

### Denenen biçimler

Hepsi uygulamanın kendi mpv yolundan (`examples/format_probe.rs`) Linux'ta libmpv 0.37 ile denendi: kare çizildi, ses izi seçildi, altyazı çizildi. Gerçek pencerede 1080p24 H.264 + SRT 90 sn'de 1/2 düşen kare.

| Dosya | Video | Ses | Altyazı | Sonuç |
| --- | --- | --- | --- | --- |
| MKV | H.264 8-bit | AAC | SRT (yan dosya) | ✅ |
| MKV | HEVC 10-bit | E-AC-3 ×2 (jpn, eng) | SRT + ASS (gömülü) | ✅ |
| MKV | HEVC | AC-3 | — | ✅ |
| MKV | AV1 10-bit | Opus | — | ✅ |
| MKV | H.264 10-bit | FLAC | — | ✅ |
| MKV | H.264 | TrueHD | — | ✅ |
| MKV | MPEG-2 | DTS | — | ✅ |
| MP4 | H.264 | AAC | mov_text (gömülü) | ✅ |
| MOV | H.264 | AAC | — | ✅ |
| WebM | VP8 | Vorbis | — | ✅ |
| WebM | VP9 | Opus | WebVTT (gömülü) | ✅ |
| AVI | Xvid | AC-3 | — | ✅ |
| Yan altyazı | — | — | `.srt`, `.vtt`, `.ass` | ✅ |

**Denenmedi:** resim altyazılar (PGS, VobSub; elde örnek yok), Windows'taki `libmpv-2.dll` (bu ortamda Windows/Wine yok), ses çıkışı (konteynerde ses aygıtı yok; ses izi seçimi ve çözme denendi). Bunlar desteklenir diye yazılmaz, Windows'ta elle denenecek.

## Masaüstüne özgü (web'de yok)

| Özellik | Masaüstü | Faz | Durum |
| --- | --- | --- | --- |
| Sistem tepsisi, kapatınca tepside kal | `tray-icon` (WebView değil); pencere alt sınıfı WM_CLOSE'u yakalar | 8 | ⚠️ Windows için derlendi, elle denenecek |
| Tek örnek | Adlandırılmış muteks; ikinci açılış pencereyi öne getirir | 8 | ⚠️ Windows'ta denenecek |
| Windows ile başlat | `HKCU\...\Run`, tepside gizli açılış | 8 | ⚠️ Windows'ta denenecek |
| Yerel bildirimler | WinRT toast, AUMID `Kiroku.Desktop` + Başlat menüsü kısayolu | 6, 8 | ⚠️ Windows'ta denenecek |
| Otomatik güncelleme | GitHub Releases, SHA-256 doğrulama, sessiz kurulum | 8 | ✅ Denetim sahte sunucuyla denendi; kurulum adımı Windows'ta denenecek |
| Kurulum paketi | NSIS, kullanıcı başına, kaldırıcı | 8 | ✅ Üretildi; kurulum Windows'ta denenecek |
| Kod imzalama | Sertifika gerekiyor | 8 | ➖ Yapılmadı |
| Global kısayollar, dosya ilişkilendirme, çökme raporu gönderme | Kapsam dışı (web'de karşılığı yok) | — | ➖ |

## Karar bekleyen kapsam

| Modül | Web'de | Not |
| --- | --- | --- |
| **Manga** (liste, readlist, bölüm kaynakları, MangaDex okuyucu, CBZ) | `app/manga/*`, `components/manga/*`, `lib/cbz.ts`, `lib/mangadex.ts`, `lib/chapterPages.ts` | **Dahil (Doğukan, 15 Aralık 2026: "birebir olsun").** Kenar çubuğunda Medya altında; Faz 5'te web'le aynı özelliklerle. ✅ Tamamlandı. |
| **Kitaplığım** (fiziksel ciltler) | `app/library`, `components/library/ShelfLibrary.tsx`, `/library/*` | **Dahil**, Faz 5 (Medya altında). Readlist de dahil (Kütüphane altında, Watchlist gibi sürükle-bırak sıralama). ✅ Tamamlandı. |
| **Manga indirici** | Eklentide (`extension/manga/*`); tarayıcıda çalışması bilinçli (siteler normal ziyaretçi görsün) | Masaüstüne taşınması önerilmez; eklentide kalır. |
| Eklenti köprüsü (manga catch-up) | `lib/extensionBridge.ts`, `window.postMessage` | Masaüstünde karşılığı yok |

## Tarayıcıya bağımlı parçalar (masaüstünde yeniden yazılacak)

`localStorage` (token, görünüm ve oynatıcı tercihleri), File System Access API (Salon yerel klasör), Service Worker + Web Push, `<video>` + Media Source davranışları, `canvas` ile kapak rengi, `window.postMessage` eklenti köprüsü, Google girişi çerez/yönlendirme akışı, `cmdk`, `dnd-kit`, MUI tarih seçicileri, `fflate` (CBZ), `write-excel-file`.
