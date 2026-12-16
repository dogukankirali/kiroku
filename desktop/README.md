# Kiroku Masaüstü

Kiroku'nun Rust ile yazılan, WebView kullanmayan masaüstü uygulaması. Arayüz Dioxus ile yazılır ve **Dioxus Native** (Blitz + Vello, wgpu) ile doğrudan GPU'da çizilir: Electron, Tauri, WebView2, Chromium ya da JavaScript yok. Web uygulamasıyla aynı Cloudflare Worker'ı kullanır.

Durum: **Faz 8** (tepsi, Windows ile başlat, güncelleme, kurulum paketi). Plan: [docs/desktop/IMPLEMENTATION_PLAN.md](../docs/desktop/IMPLEMENTATION_PLAN.md), renderer kararı: [RENDERER_EVALUATION.md](../docs/desktop/RENDERER_EVALUATION.md).

## Gereksinimler

- Rust 1.88+ (`rustup`)
- Windows: Visual Studio Build Tools 2022, "C++ ile masaüstü geliştirme" (rustls'in `aws-lc-sys` bağımlılığı C derler)
- Linux: `libxkbcommon-x11-0`, Vulkan sürücüsü ya da CPU renderer
- Salon (video) için libmpv, çalışma anında yüklenir, derlemede gerekmez. Windows: `libmpv-2.dll` exe'nin yanında ([mpv-player-windows/libmpv](https://sourceforge.net/projects/mpv-player-windows/files/libmpv/), `mpv-dev-x86_64-*.7z`). Linux: `libmpv2` paketi. Bulunamazsa yalnızca Salon hata gösterir

## Çalıştırma

```bash
cd desktop
cargo run --release                                          # GPU (wgpu + Vello)
cargo run --release --no-default-features --features cpu     # CPU renderer
cargo run --release --features perf-log                      # kare/aşama süreleri
```

Ortam değişkenleri (hepsi isteğe bağlı):

| Değişken | Ne yapar |
| --- | --- |
| `KIROKU_LOG` | Log filtresi, ör. `debug` ya da `kiroku_desktop=trace` |
| `KIROKU_HOME` | Tercih ve logları bu klasöre yazar (taşınabilir kullanım, testler) |
| `KIROKU_API_ORIGIN` | Sunucu kökü; varsayılan `https://app.dogukankirali.com`, yerel Worker için `http://localhost:8787` |
| `KIROKU_DEMO_ITEMS` | Tasarım sistemi ızgarasındaki örnek kayıt sayısı (varsayılan 240) |
| `KIROKU_CREDENTIALS` | Yalnızca test/geliştirme: `memory` (kalıcı değil) ya da `file` (yapılandırma klasöründe `dev-session.json`, düz metin). Varsayılan sistem kimlik deposu (Windows Kimlik Bilgisi Yöneticisi) |
| `KIROKU_TEST_API` | `cargo test --test api_integration` için yerel Worker adresi, ör. `http://127.0.0.1:8787`; yalnızca localhost kabul edilir, boşsa test atlanır |

Dosyalar (Windows): tercihler `%APPDATA%\Kiroku\Kiroku\config\prefs.json`, loglar `%LOCALAPPDATA%\Kiroku\Kiroku\data\logs\` (günlük, son 7 gün). Loglarda parola, belirteç ya da çerez bulunmaz.

## Kısayollar

| Kısayol | İş |
| --- | --- |
| `Ctrl K` ya da `/` | Arama (aramalı sayfalarda) |
| `Ctrl B` | Kenar çubuğunu daralt/aç |
| `Alt ←` / `Alt →`, farenin geri/ileri tuşları | Geri / ileri |
| `Alt 1…9` | Kenar çubuğundaki sayfalar |
| `←/→/↑/↓`, `PageUp/PageDown`, `Ctrl Home/End` | Izgarada seçim |
| `↑/↓`, `Enter`/`Boşluk`, `→/←` | Tabloda satır seçimi, satırı aç/kapat |
| `Enter` / çift tık | Ayrıntı |
| `Shift F10`, Menü tuşu, sağ tık | Bağlam menüsü |
| `Alt ↑/↓` | Sıralanabilir listede taşı |
| `Esc` | Menü/modal kapat, aramadan çık |

Salon oynatıcısı web ile aynı tuşları kullanır: `Boşluk`/`K` oynat/duraklat, `J`/`L` ve `←/→` sar, `↑/↓` ses, `M` sessiz, `C` altyazı, `F` tam ekran, `T` sinema modu, `I` mini oynatıcı, `<`/`>` hız, `N`/`P` sonraki/önceki bölüm, `0…9` yüzde konuma git.

## Kod yapısı

`src/`: `app.rs` (kök, kısayollar), `router.rs`, `theme/` (token'lar + CSS), `components/` (bileşen başına modül, her biri kendi CSS'iyle), `pages/`, `api/` (istemci, kimlik uçları), `state/` (tercihler, arayüz durumu, oturum), `native/` (klasörler, pencere olayları, kimlik deposu), `logging.rs`, `error.rs`, `config.rs`. Ayrıntı: [ARCHITECTURE.md](../docs/desktop/ARCHITECTURE.md) §3, bileşenler: [DESIGN_SYSTEM.md](../docs/desktop/DESIGN_SYSTEM.md).

## Testler

```bash
cargo test                                                   # birim + headless yerleşim/çizim/animasyon
cargo test --release --test headless -- --nocapture perf     # performans sayıları
DISPLAY=:99 scripts/e2e-linux.sh target/release/kiroku-desktop /tmp/e2e   # Linux: Xvfb + xdotool ile gerçek pencere, 20 adım
DISPLAY=:99 scripts/e2e-table-linux.sh target/release/kiroku-desktop /tmp/e2e-table  # Anime tablosu: önizleme, açılır satır, sıralama, sütun taşıma/genişlik, görünüm ayarları, sayfalama, klavye
KIROKU_API_ORIGIN=http://127.0.0.1:8787 DISPLAY=:99 scripts/e2e-auth-linux.sh target/release/kiroku-desktop /tmp/e2e-auth <kullanıcı> <şifre>  # Giriş: yanlış şifre, giriş, yeniden açılış, çıkış, loglarda anahtar yok
KIROKU_API_ORIGIN=http://127.0.0.1:8787 DISPLAY=:99 scripts/e2e-anime-linux.sh target/release/kiroku-desktop /tmp/e2e-anime <kullanıcı> <şifre>  # Anime: kart ızgarası, sonsuz kaydırma, ayrıntı, tablo, filtre, düzenleyip kaydetme, watchlist'e ekleme, üst çubuk araması
KIROKU_ANILIST_URL=http://127.0.0.1:8001 DISPLAY=:99 scripts/e2e-anime-admin-linux.sh target/release/kiroku-desktop /tmp/e2e-admin <yönetici> <şifre>  # Yönetici: Yeni anime (sahte AniList), ekleme, silme, tek ve toplu senkron
KIROKU_ANILIST_URL=http://127.0.0.1:8001 DISPLAY=:99 scripts/e2e-lists-linux.sh target/release/kiroku-desktop /tmp/e2e-lists <kullanıcı> <şifre>  # Watchlist sıralama, çıkarma, tamamla; Waitlist ekleme, taşıma
KIROKU_API_ORIGIN=http://127.0.0.1:8787 DISPLAY=:99 scripts/e2e-palette-linux.sh target/release/kiroku-desktop /tmp/e2e-palette <yönetici> <şifre>  # Komut paleti: anime araması, sayfa süzme, Yeni anime, Ctrl+K ile açma/kapama
KIROKU_ANILIST_URL=http://127.0.0.1:8001 DISPLAY=:99 scripts/e2e-detail-linux.sh target/release/kiroku-desktop /tmp/e2e-detail <kullanıcı> <şifre>  # Ayrıntı sayfası: AniList bilgileri, spoiler etiketleri, ilişkili animeye geçiş, geri
KIROKU_TEST_API=http://127.0.0.1:8787 cargo test --test api_integration   # yerel wrangler dev'e karşı kayıt/giriş/profil/iptal
```

Uygulama girişsizken yalnızca giriş ekranını gösterir; `e2e-linux.sh` ve `e2e-table-linux.sh` kabuğu sınamak için çevrimdışı bir deneme oturumu yerleştirir (sunucu olarak kapalı yerel port). Headless testler `AppProps { signed_in: Some(user), .. }` ile başlar.

Entegrasyon ve giriş e2e'si için yerel Worker: `cd worker && cp .dev.vars.example .dev.vars && npm ci && npx wrangler d1 migrations apply DB --local && npx wrangler dev --port 8787`. Test kullanıcısını kayıt ekranından ya da entegrasyon testinden oluşturun; üretim sunucusu testlerde kullanılmaz.

Headless testler ekran görüntülerini `target/tmp/screenshots/` altına yazar. CI: `.github/workflows/desktop.yml` (Windows runner: fmt, clippy, test, GPU+CPU .exe, WebView denetimi; exe'ler iş artefaktı olarak indirilebilir).

## Windows için çapraz derleme (Linux'tan)

```bash
rustup target add x86_64-pc-windows-gnu    # + apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

## Kurulum paketi ve yayın

```bash
# apt install nsis   (Windows'ta: choco install nsis)
scripts/build-installer.sh 0.1.0 kiroku-gpu.exe kiroku-cpu.exe libmpv-2.dll out/
# → out/Kiroku-Setup-0.1.0.exe ve .sha256
```

Yayın: `desktop/Cargo.toml` sürümünü artır, birleştir, `git tag desktop-vX.Y.Z && git push origin desktop-vX.Y.Z`. `.github/workflows/desktop-release.yml` paketi üretip GitHub Release açar; kurulu uygulamalar yeni sürümü kendileri bulur.

Komut satırı: `--hidden` (tepside gizli başla), `--register` / `--unregister` (Başlat menüsü kısayolu; kurulum paketi çağırır), `--quit` (çalışan Kiroku'yu kapat). Testlerde `KIROKU_UPDATE_URL` (yayın listesi) ve `KIROKU_PODNAPISI_URL` sahte sunucuya çevrilebilir.

## Sürüm sabitleme

`dioxus`, `dioxus-native` ve `blitz-*` alfa/beta sürümlerdedir ve `=` ile sabitlenmiştir. Yükseltme ayrı bir PR'da, `cargo test` ve e2e betiğiyle doğrulanarak yapılır.
