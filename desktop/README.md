# Kiroku Masaüstü (Faz 1 prototipi)

Kiroku'nun Rust ile yazılan, WebView kullanmayan masaüstü uygulamasının renderer prototipi. Arayüz Dioxus ile yazılır ve **Dioxus Native** (Blitz + Vello, wgpu) ile doğrudan GPU'da çizilir: Electron, Tauri, WebView2, Chromium ya da JavaScript yok.

Bu sürüm yalnızca renderer'ı ölçer: veriler sentetiktir, giriş ve sunucu bağlantısı yoktur (Faz 3). Değerlendirme ve karar: [docs/desktop/RENDERER_EVALUATION.md](../docs/desktop/RENDERER_EVALUATION.md).

## Gereksinimler

- Rust 1.88+ (`rustup`)
- Windows: Visual Studio Build Tools 2022, "C++ ile masaüstü geliştirme" (rustls'in `aws-lc-sys` bağımlılığı C derler)
- Linux: `libxkbcommon-x11-0`, Vulkan sürücüsü ya da CPU renderer

## Çalıştırma

```bash
cd desktop
cargo run --release                                          # GPU (wgpu + Vello)
cargo run --release --no-default-features --features cpu     # CPU renderer
cargo run --release --features perf-log                      # kare/aşama süreleri
KIROKU_PROTO_ITEMS=5000 cargo run --release                  # büyük arşiv (PowerShell: $env:KIROKU_PROTO_ITEMS=5000)
```

Kısayollar: `Ctrl K` arama · `←/→/↑/↓` seçim · `Enter` ayrıntı · `Esc` kapat · `Ctrl B` kenar çubuğu · sağ tık menü · çift tık ayrıntı. Üst çubuktaki bulut ikonu AniList'ten 50 gerçek kapak yükler (internet gerekir).

## Testler

```bash
cargo test                                                   # birim + headless yerleşim/çizim
cargo test --release --test headless -- --nocapture perf     # performans sayıları
DISPLAY=:99 scripts/e2e-linux.sh target/debug/kiroku-desktop /tmp/e2e   # Linux: Xvfb + xdotool ile gerçek pencere
```

Headless testler ekran görüntüsünü `target/tmp/screenshots/` altına yazar.

## Windows için çapraz derleme (Linux'tan)

```bash
rustup target add x86_64-pc-windows-gnu    # + apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

## Sürüm sabitleme

`dioxus`, `dioxus-native` ve `blitz-*` alfa/beta sürümlerdedir ve `=` ile sabitlenmiştir. Yükseltme ayrı bir PR'da, `cargo test` ve e2e betiğiyle doğrulanarak yapılır.
