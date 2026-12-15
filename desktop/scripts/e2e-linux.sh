#!/usr/bin/env bash
# Uygulamayı gerçek bir pencerede (Xvfb + xdotool) sürer ve her adımda ekran görüntüsü alır.
# Windows'taki elle doğrulamanın Linux karşılığıdır; winit → Blitz → Dioxus olay zincirini uçtan uca dener.
# Yazılım (lavapipe) çiziminde hata ayıklama derlemesi yavaştır; ekran görüntüsü beklemeleri buna göre.
# Koordinatlar varsayılan 1360×860 pencere içindir. Pencere yöneticisi olmadan klavye odağı için
# `xdotool windowfocus` gerekir.
# Kullanım: DISPLAY=:99 scripts/e2e-linux.sh <binary> <çıktı-klasörü>
set -euo pipefail
BIN=${1:-target/debug/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e}
mkdir -p "$OUT"
export KIROKU_HOME="$OUT/home"   # tercihler ve loglar buraya yazılır
rm -rf "$KIROKU_HOME"
# Uygulama girişsizken yalnızca giriş ekranını gösterir. Kabuğu sınamak için çevrimdışı bir oturum
# yerleştirilir: sunucu kapalı bir yerel port, profil alınamaz, oturum "çevrimdışı" sürer.
# (Giriş akışının kendisi scripts/e2e-auth-linux.sh'ta yerel Worker'a karşı denenir.)
export KIROKU_API_ORIGIN=http://127.0.0.1:9 KIROKU_CREDENTIALS=file
mkdir -p "$KIROKU_HOME/config"
echo '{"http://127.0.0.1:9":"{\"token\":\"kk_e2e_cevrimdisi\",\"token_id\":null,\"username\":\"e2e\",\"is_admin\":true}"}' > "$KIROKU_HOME/config/dev-session.json"

start_app() {
  "$BIN" >> "$OUT/app.log" 2>&1 &
  APP=$!
  for _ in $(seq 1 60); do
    WIN=$(xdotool search --name '^Kiroku$' 2>/dev/null | head -1 || true)
    [ -n "${WIN:-}" ] && break
    sleep 0.5
  done
  [ -n "${WIN:-}" ] || { echo "pencere açılmadı"; cat "$OUT/app.log"; exit 1; }
  xdotool windowmove "$WIN" 0 0
  xdotool windowfocus --sync "$WIN" || true
  sleep 4
}
trap 'kill ${APP:-0} 2>/dev/null || true' EXIT
shot() { sleep "${2:-1}"; import -window root "$OUT/$1.png"; echo "✓ $1"; }
wheel() { xdotool mousemove 800 500; for _ in $(seq 1 "$2"); do xdotool click "$1"; done; }
pref() { grep "\"$1\"" "$KIROKU_HOME/config/prefs.json" | tr -d ' ,'; }

start_app
shot 01-acilis
# Gezinme ve geçmiş: Alt+2 (Anime), Alt+← geri, Alt+→ ileri
xdotool key alt+2; shot 02-alt2-anime 0.8
xdotool key alt+Left; shot 03-geri 0.8
xdotool key alt+Right; sleep 0.5
# Tasarım sistemi (kenar çubuğunun altı)
xdotool mousemove 104 765 click 1; shot 04-tasarim-sistemi
# Onay iletişim kutusu, Esc ile kapanır
xdotool mousemove 588 230 click 1; shot 05-onay
xdotool key Escape; sleep 0.5
# Açılır menü: tıkla, ↓↓ Enter ile seç
xdotool mousemove 333 526 click 1; shot 06-acilir-menu
xdotool key Down Down Return; shot 07-secildi 0.6
# Puan kaydırıcısını sürükle
xdotool mousemove 700 519 mousedown 1; sleep 0.2
for x in 740 780 801; do xdotool mousemove $x 519; sleep 0.1; done
xdotool mouseup 1; shot 08-puan-surukle 0.6
# Kaydırdıktan sonra başlıktaki sekmeye tıklamak (Blitz isabet testi geçici çözümü)
wheel 5 80; xdotool mousemove 410 150 click 1; shot 09-izgara-sekmesi
# Kart seç, yön tuşları, Enter ile ayrıntı, Esc
xdotool mousemove 343 330 click 1; sleep 0.3
xdotool key Right Right Down; shot 10-klavye-secim 0.6
xdotool key Return; shot 11-ayrinti-modal
xdotool key Escape; sleep 0.5
# Klavyeyle sağ tık menüsü (Shift+F10)
xdotool key shift+F10; shot 12-klavye-sag-tik 1.5
xdotool key Escape; sleep 0.4
# Fareyle sağ tık
xdotool mousemove 700 330 click 3; shot 13-sag-tik 1.5
xdotool key Escape; sleep 0.4
# Ctrl+K arama
xdotool key ctrl+k; sleep 0.3; xdotool type --delay 50 'kaze'; shot 14-arama 0.6
xdotool key Escape Escape; sleep 0.4
# Sürükle-bırak sıralama
xdotool mousemove 673 150 click 1; sleep 1
xdotool mousemove 500 262 mousedown 1; sleep 0.2
for y in 280 320 360 400 420; do xdotool mousemove 500 $y; sleep 0.1; done
shot 15-surukleniyor 0.3
xdotool mouseup 1; shot 16-birakildi 0.6
# Ayarlar + Ctrl+B (odak kalkan öğeden kabuğa dönmeli)
xdotool mousemove 76 670 click 1; sleep 1
xdotool key ctrl+b; shot 17-ayarlar-dar 1.2
xdotool mousemove 33 156; shot 18-ipucu 0.8
# Pencere boyutu değişimi tercihlere yazılır
xdotool windowsize "$WIN" 900 640; shot 19-yeniden-boyut 2
[ "$(pref sidebar_collapsed)" = '"sidebar_collapsed":true' ] || { echo "kenar çubuğu tercihi yazılmadı"; exit 1; }
[ "$(pref window_width)" = '"window_width":900.0' ] || { echo "pencere genişliği yazılmadı: $(pref window_width)"; exit 1; }
# Yeniden aç: boyut, kenar çubuğu ve son sayfa geri gelmeli
kill $APP; sleep 1
start_app
GEOM=$(xdotool getwindowgeometry "$WIN" | grep Geometry | awk '{print $2}')
[ "$GEOM" = "900x640" ] || { echo "pencere boyutu geri yüklenmedi: $GEOM"; exit 1; }
shot 20-yeniden-acilis
ls "$KIROKU_HOME/logs/"kiroku.*.log > /dev/null || { echo "log dosyası yok"; exit 1; }
if grep -qi "panicked" "$OUT/app.log"; then echo "uygulama panikledi"; exit 1; fi
echo "bitti: $OUT"
