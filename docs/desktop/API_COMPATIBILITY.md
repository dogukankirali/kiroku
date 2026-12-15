# API uyumluluğu (Kiroku Masaüstü ↔ Cloudflare Worker)

Bu belge, masaüstü istemcisinin konuşacağı **mevcut** backend sözleşmesini kaynak koddan çıkarır. Kaynak: `worker/src/*.ts` (Hono rotaları), `worker/migrations/*.sql`, `frontend/src/Services/*.ts`, `extension/background.js`. README yalnızca özet; çelişki olursa kod geçerlidir. Masaüstü uygulaması **hiçbir uç noktayı değiştirmez ve yeni uç nokta istemez** (Faz 1–2). Faz 3'te gereken olası backend eklemeleri en altta "Açık konular" bölümünde ayrıca listelenmiştir; hiçbiri onaysız yapılmaz.

## 1. Genel kurallar

| Konu | Davranış (kod) | Masaüstü için sonuç |
| --- | --- | --- |
| Taban adres | Tüm API `/api` altında, site ile aynı Worker (`wrangler.jsonc` → `run_worker_first: ["/api/*"]`). Üretim: `https://app.dogukankirali.com/api` | Sunucu adresi ayarlardan değiştirilebilir olmalı (yerel `wrangler dev` → `http://127.0.0.1:8787/api`). |
| CORS | `origin: "*"`, başlıklar `Content-Type, Authorization` | Yerel istemci için CORS önemsiz; sorun yok. |
| Kimlik | `Authorization: Bearer <token>`. Token ya JWT (HS256, 24 saat) ya da `kk_` önekli uzun ömürlü eklenti anahtarı (`api_tokens`, SHA-256 özetiyle aranır). `requireAuth` ikisini de kabul eder. | Masaüstü için önerilen: `kk_` anahtarı (bkz. §2). |
| Hata gövdesi | Tutarsız: `{ "message": "..." }` (çoğu uç), `{ "error": "..." }` (auth middleware, watchlist, get-anime-by-id), `{ "success": false, "error": "..." }` (update-episode). 404 bilinmeyen `/api/*` → `{ "message": "Bulunamadı" }`, 500 → `{ "message": "Sunucu hatası oluştu" }`. Mesajlar Türkçe. | Rust istemcisi gövdede `message` → `error` sırasıyla arar; ikisi de yoksa HTTP durumunu gösterir. |
| 401 | Başlık yok: `{"error":"Yetkilendirme başlığı eksik"}`; geçersiz/süresi dolmuş: `{"error":"Geçersiz veya süresi dolmuş token"}` | Oturum düşürülüp giriş ekranına dönülür (web de aynısını yapıyor: `AuthService` 401 interceptor). |
| 403 | Admin gereken uçlarda `{"error":"Bu işlem için admin yetkisi gerekiyor"}` | Admin işlemleri `isAdmin` false iken arayüzde gizlenir. |
| Alan adları | Gövde okuma **büyük/küçük harf duyarsız** (`util.ts → field()`, Go backend'inden miras). Yanıtlar uç noktaya göre farklı: anime = **PascalCase**, diziler/filmler/kitaplar/kullanıcı = **camelCase**, watchlist sarmalayıcısı = **snake_case**. | Her kaynak için ayrı serde modeli; `rename_all` tek tip varsayılmaz. |
| Boş değerler | Çoğu yanıt `null` yerine `""`, `0`, `false` döndürür (`toAnime`, `toScreen`, `toBook`). İstisnalar: `lastLogin` (`null` olabilir), `animeId` (bildirimde `null`), `lastUsedAt`. | Tüm alanlar `#[serde(default)]`; `Option` yalnızca belgelenmiş `null` alanlarda. |
| Tarihler | Kullanıcı tarihleri `YYYY-MM-DD` (boş = sil, bitiş < başlangıç → 400). Zaman damgaları ISO-8601 UTC (`strftime('%Y-%m-%dT%H:%M:%fZ')`). `StartDate` (anime) `YYYY`, `YYYY-MM` ya da `YYYY-MM-DD`. Dizi `year` serbest metin ("2019–"). | Tarih alanları `String` olarak taşınır, yalnızca gösterimde ayrıştırılır; geçersiz biçim istemcide doğrulanır. |
| Sayılar | ID'ler tam sayı (SQLite INTEGER). Puanlar `REAL` 0–10, ondalıklı olabilir (`Score: 8` ya da `8.5`). `WatchStatus` (anime) **tam sayı = izlenen bölüm**, `-1` = "bitti, bölüm sayısı bilinmiyor" (eski veri). | `i64` ID, `f64` puan. |
| Enum'lar | Anime durumu serbest metin (AniList: `FINISHED`, `RELEASING`, `NOT_YET_RELEASED`…; filtre `LIKE`). Dizi/film `watchStatus` ∈ `WATCHING, COMPLETED, PAUSED, DROPPED, PLANNING` ya da `""`; kitap `readStatus` ∈ `READING, COMPLETED, PAUSED, DROPPED, PLANNING` ya da `""`. Geçersiz değer → 400. | Rust enum + `Unknown(String)` yedeği (anime durumu); diziler/kitaplar için kapalı enum + boş durum. |
| Eski yollar | `LEGACY_PATHS` camelCase yolları (`/api/getAnimeTable` …) yeni karşılıklarına çevirir. | Masaüstü yalnızca yeni kebab-case yolları kullanır. |

## 2. Kimlik doğrulama

| Uç | Gövde | Yanıt |
| --- | --- | --- |
| `POST /auth/register` | `{username (≥3), email (@ içermeli), password (≥6), firstName?, lastName?}` | 201 `User + token`; 409 kullanıcı adı/e-posta kullanımda |
| `POST /auth/login` | `{username, password}` (**yalnızca kullanıcı adı**) | 200 `User + token` (JWT, 24 saat, yenileme yok); 401 |
| `POST /auth/extension-token` | `{username (kullanıcı adı **ya da e-posta**), password, name?}` | 200 `{token: "kk_…", username, isAdmin}`; 401 |
| `GET/POST/DELETE /profile/tokens` | POST `{name}`; DELETE `?id=` | Liste `[{id, name, createdAt, lastUsedAt}]`; anahtar yalnızca oluşturulurken bir kez görünür |
| `POST /auth/forgot-password`, `/auth/reset-password` | `{email}` / `{token, password}` | Sıfırlama bağlantısı web sitesine (`/reset-password?token=`) gider |
| `GET /auth/google/enabled|start|callback` | Tarayıcı yönlendirmesi + `httpOnly` state çerezi; başarıda web `/login#…` adresine döner | **Masaüstünde doğrudan kullanılamaz** (bkz. Açık konular) |

`User` (camelCase): `id, username, email, firstName, lastName, isActive, isAdmin, lastLogin (null|ISO), avatarUrl, bio, showRecommendations, notifyNewEpisodes, createdAt, updatedAt, token?`.

**Masaüstü önerisi:** Giriş ekranı kullanıcı adı/e-posta + şifre alır ve `POST /auth/extension-token` ile `name: "Kiroku Masaüstü (<bilgisayar adı>)"` anahtarı üretir. Anahtar Windows Kimlik Bilgisi Yöneticisi'nde (`keyring` crate, Windows Credential Manager) saklanır; şifre saklanmaz. Neden JWT değil: JWT 24 saatte düşer ve yenileme ucu yok; `kk_` anahtarı Profil sayfasında görünür ve iptal edilebilir, bu yüzden web ile aynı güvenlik modelinde kalır. Bu, mevcut bir uç noktanın **amacı dışında** kullanımı değil: uç uzun ömürlü istemci anahtarı üretmek için var, adı eklentiden kalma. Kullanıcı bilgisi ardından `GET /profile` ile alınır.

**Faz 3'te uygulandı** (`desktop/src/api/auth.rs`, `state/session.rs`), yerel `wrangler dev` ile entegrasyon testinde doğrulandı (`desktop/tests/api_integration.rs`):

- Giriş: `extension-token` → `GET /profile` → `GET /profile/tokens` listesinden aynı adlı en yeni anahtarın `id`'si saklanır (çıkışta iptal için).
- Çıkış: `DELETE /profile/tokens?id=` ardından yerel kayıt silinir; sunucuya ulaşılamazsa yerel kayıt yine silinir ve anahtar Profil'den iptal edilebilir.
- 401 gövdeleri `{error: "Yetkilendirme başlığı eksik" | "Geçersiz veya süresi dolmuş token"}`; anahtarla gelen 401 oturumu düşürür. Bilinmeyen yol 404 `{message: "Bulunamadı"}`.
- Kayıt 409 mesajı ("Bu kullanıcı adı zaten kullanılıyor") ve şifre sıfırlamada hesabın var olup olmadığını belli etmeyen aynı yanıt olduğu gibi gösterilir.
- `extension-token` `lastLogin`'i güncellemez (Worker'a dokunulmadı).

## 3. Anime

`toAnime()` (PascalCase): `ID, Name, EnglishName, AnimeStatus, WatchStatus, TotalNumberOfEpisodes, IsMovie, Genre ("A, B"), Score, MALScore, Notes, AnimeLink, MALAnimeLink, Cover, Series, SeriesName, PlanToWatch, InMyList, AnilistID, NextEpisode, NextEpisodeAt, AiredEpisodes, StartedAt, FinishedAt, WaitList, StartDate`. Rust karşılığı ve testleri: `desktop/src/models.rs`.

- `Cover` ya tam URL ya da base64 saklananlar için **göreli** `/api/anime-cover?id=N` → istemci sunucu kökünü ekler (`Anime::cover_url`). `/anime-cover` girişsiz, `ETag` + `Cache-Control: public, max-age=86400`; masaüstü görsel önbelleği `If-None-Match` göndermeli.

| Uç | Ayrıntı |
| --- | --- |
| `POST /get-anime-table?page&count&orderBy&order` | `count` 1–1000 (vars. 10), `page` ≥1, `order=asc|desc`. `orderBy` ∈ `ID, Name, AnimeStatus, WatchStatus, TotalNumberOfEpisodes, IsMovie, Score, MALScore, Genre, Series, SeriesName, PlanToWatch, Notes, NextEpisodeAt`. Gövde `{filterArray: [{key, value, operand?}]}`; anahtarlar: `Name` (ad/İngilizce ad LIKE), `AnimeStatus` (**yalnızca tek değer seçiliyse** uygulanır), `IsMovie`, `PlanToWatch` (bool dizi), `Score`/`TotalNumberOfEpisodes` (`operand` ∈ `< > = <= >= != <>`, değer 0 ise yok sayılır), `WatchStatus` (tam eşitlik), `Genre` (herhangi biri), `Series` (ad listesi). Yanıt `{data: Anime[], pagination: {itemCount, currentPage, totalItemCount, itemsPerPage, totalPageCount}}`. Not: katalog **tüm kullanıcılar için ortaktır**; liste kullanıcının kaydı olmayan animeleri de döndürür (`InMyList: false`). |
| `GET /get-anime-by-id?id` | `{status: "success", data: Anime}`; 404 `{error}` |
| `POST /create-anime` | Aynı **ad** varsa günceller (katalog alanlarını yalnızca admin; dolu alanlar), yoksa ekler. Kullanıcı alanlarından yalnızca dolu olanlar yazılır. Yanıt `{message: "OK"}` (ID dönmez → istemci adla yeniden arar). Türler yalnızca `genres` tablosunda **var olan** adlarla bağlanır (web gibi Türkçeye çevrilmiş adlar gönderilir). Masaüstü: "Yeni anime" sonrası liste baştan alınır. |
| `POST /update-anime-table` | **Dikkat:** gövdedeki kullanıcı alanları (`Score, WatchStatus, PlanToWatch, Notes`) **eksikse 0/false/"" olarak yazılır** (`userFields()` varsayılanları). Web `{...anime, WatchStatus}` biçiminde tüm kaydı gönderiyor. Masaüstü de her zaman tam `Anime` nesnesini göndermeli; kısmi gövde kullanıcının puanını ve notlarını siler. `WaitList`, `StartedAt`, `FinishedAt` yalnızca gövdede varsa yazılır. Admin ise katalog alanları da yazılır (kapak `/anime-cover?id=` ise korunur). |
| `POST /my-anime/dates` | `{ID, StartedAt, FinishedAt}` |
| `DELETE /delete-anime?id` | Yalnızca admin (`all()` → her yöntem) |
| `POST /anime/update-episode` | Eklentinin ucu: `{name: "<Ad> Bölüm N", watchStatus?, score?}`; adla eşleştirir. Masaüstü kullanmaz (ID ile `update-anime-table` kullanır). |
| `POST /update-finished-anime-status` | `-1` kayıtları bölüm sayısına çevirir |
| `GET|POST /get-genres` | `[{ID, name}]` |
| `GET /get-series` | `[{id, name, value, label}]` |
| `GET /anime-showcase?count` | Girişsiz kapak listesi (giriş ekranı mozaiği) |
| Admin senk.: `GET /sync/pending`, `POST /sync/batch`, `GET /covers/pending`, `POST /covers/batch`, `GET /titles/english/pending`, `POST /titles/english/batch` | AniList sorgusu **istemcide** yapılır, sonuç Worker'a yazılır (`AnimeServices.ts`). Masaüstü aynı akışı Rust'ta uygular. |

## 4. Watchlist ve Waitlist

- `user_anime.plan_to_watch` ↔ `watch_lists` **D1 trigger'larıyla** senkron (`0002_user_data.sql`: `trg_ptw_insert`, `trg_ptw_on`, `trg_ptw_off`). PTW açılınca listenin sonuna eklenir, kapanınca silinir. Masaüstü sırayı kendisi tutmaz; PTW değiştirdikten sonra `GET /watchlist` ile yeniler.
- `GET /watchlist` → `[{id, anime_id, order_rank, anime: Anime, created_at, updated_at}]` (snake_case sarmalayıcı, PascalCase iç).
- `POST /watchlist` `{anime_id}`; `DELETE /watchlist?id=<watch_lists.id>` (anime ID değil!) PTW'yi de kapatır.
- `PUT /watchlist/order`: tek `{id, order_rank}` ya da toplu `[{id, order_rank}, …]`. Sürükle-bırak sonrası toplu biçim kullanılır (tek istek, D1 batch).
- `POST /watchlist/sync`: trigger'lar varken gereksiz; yalnızca onarım.
- Waitlist (`user_anime.wait_list`, PTW'den bağımsız): `GET /waitlist` → `Anime[]` (yakın yayın tarihi önce), `POST /waitlist {id}`, `DELETE /waitlist/:id`.

## 5. Diziler ve filmler (`/series`, `/movies`)

Ortak katalog `screen_titles(kind)`, kullanıcı verisi `user_screen`. `toScreen()` (camelCase): `id, kind, name, originalName, year, status, totalSeasons, totalEpisodes, runtime, genres[], director, actors, plot, cover, imdbId, imdbRating, imdbLink, syncedAt, score, watchStatus, episodesWatched, planToWatch, notes, startedAt, finishedAt, inMyList`.

- `GET /series?q&status&watch-status(NONE=boş)&genre(tekrarlanabilir)&ptw=1&mine=1&sort&order&page&count(1–500, vars. 48)`; `sort` ∈ `name, year, score, imdb-rating, progress, status, watch-status, updated, added`. Yanıt `{data, pagination: {page, count, total, pages}}` (anime sayfalamasından **farklı adlar**).
- `GET /series/genres` → `string[]`; `GET /series/:id`; `POST /series` (aynı IMDb ID ya da ad varsa yeniden kullanır; 201/200; IMDb kaydı diğer türdeyse 409); `PUT /series/:id` (yalnızca gövdedeki kullanıcı alanları yazılır, `name` varsa ve admin ise katalog); `DELETE /series/:id/mine`; `DELETE /series/:id` (admin).
- OMDb (anahtar Worker'da): `GET /imdb/search?q&type=series|movie` → `[{imdbId, name, year, cover, kind}]`; `GET /imdb/:ttid` → POST gövdesine hazır alanlar. Anahtar yoksa 503 `{message}`.

## 6. Kitaplar (`/books`)

`toBook()` (camelCase): `id, title, subtitle, authors[], publisher, publishedDate, pageCount, isbn, language, genres[], description, cover, googleId, openLibraryKey, googleLink, openLibraryLink, score, readStatus, pagesRead, planToRead, notes, startedAt, finishedAt, inMyList`. Filtreler: `q` (başlık/yazar/ISBN), `read-status`, `genre`, `language`, `ptr=1`, `mine=1`, `sort` (`pages`, `progress`, `read-status` …). Google Books Worker üzerinden: `GET /google-books/search?q` (ISBN otomatik `isbn:`), `GET /google-books/:id`. **Open Library doğrudan istemciden** çağrılıyor (`BookService.ts`: `openlibrary.org/search.json`, `covers.openlibrary.org`); masaüstü de doğrudan çağırır.

## 7. Profil, istatistik, öneriler

- `GET /profile` (`/auth/profile` eşdeğeri) → `User`. `PUT /profile`: yalnızca gönderilen alanlar; `avatarUrl` `https://` ya da <300 KB `data:image/(png|jpeg|webp|gif);base64`; şifre değişimi `currentPassword` ister; `bio` ≤500.
- `GET /profile/top-anime?limit` → `{data: Anime[]}`; `GET /profile/recommendations?limit` → `{enabled, data: (Anime & {Reason})[]}`.
- İstatistikler için ayrı uç yok: web, listelerden hesaplıyor (`app/page.tsx`, `profile/page.tsx`). Masaüstü de mevcut uçlardan hesaplar (ör. `get-anime-table` `count=1000` sayfaları); büyük arşivde maliyet Faz 6'da ölçülecek.

## 8. Bildirimler

- `GET /notifications` → `{unread, items: [{id, animeId|null, title, body, url, read, createdAt}]}` (son 30). `POST /notifications/read` `{id?}` (yoksa hepsi).
- Web Push (`/push/*`, VAPID) **tarayıcıya özgü**: masaüstü Web Push aboneliği yapamaz. Masaüstü `GET /notifications`'ı periyodik yoklar (ör. 5 dk + pencere odaklanınca) ve yeni okunmamışlar için **yerel Windows bildirimi** gösterir. Backend bildirim üretmeye devam eder (cron, `airing.ts`); değişiklik gerekmez.
- Admin: `GET/PUT /admin/airing`, `POST /airing/run`.

## 9. Manga ve fiziksel kitaplık (kapsam notu)

Kodda kullanıcı listesinde olmayan iki modül daha var: **Manga** (`/manga`, `/readlist`, `/manga/:id/chapters`, `/manga/library-sync`, `/mangadex/*` vekil uçları) ve **Kitaplığım** (`/library/series`, `/library/volumes`, `/library/isbn/:isbn`). Talimattaki özellik listesinde yoklar ama web'de aktifler (`config/navigation.tsx`). FEATURE_PARITY.md'de "karar bekliyor" olarak işaretlendi.

## 10. Tarayıcı eklentisi uyumluluğu

Eklenti (`extension/background.js`) `create-anime`, `anime/update-episode`, `manga/digital-progress`, `manga?q=` ve `auth/extension-token` kullanıyor. Masaüstü bu uçları değiştirmediği için eklenti etkilenmez. Masaüstü ↔ eklenti doğrudan köprüsü (web'deki `window.postMessage` → `lib/extensionBridge.ts`, manga "catch-up") masaüstünde yok; o akış yalnızca web'de kalır.

## 11. Açık konular (onay gerektirir, Faz 1'de dokunulmadı)

1. **Google ile giriş:** Akış web çerezine ve `/login#…` yönlendirmesine bağlı. Masaüstü için loopback (`http://127.0.0.1:<port>/callback`) yönlendirmesi + PKCE gerekecek; bu küçük bir Worker eklemesi demek. Öneri: Faz 3'te yalnızca şifreli giriş; Google girişi ayrı bir karar.
2. **`update-anime-table` kısmi güncelleme:** Varsayılanların üzerine yazması bir yarış riski taşır (web ve masaüstü aynı anda farklı alanları düzenlerse son yazan kazanır, diğerinin puanı/notu eski değerle ezilir). Backend değişmeden azaltma: yazmadan hemen önce `get-anime-by-id` ile tazele, sonra tam kaydı gönder.
3. **İstatistik ucu yok:** Büyük arşivlerde istemci tarafı sayım pahalıysa salt-okunur bir `/stats` ucu önerilebilir (yeni uç, mevcut davranışı değiştirmez).
