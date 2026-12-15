#!/usr/bin/env bash
# Prototipi gerçek bir pencerede (Xvfb + xdotool) sürer ve her adımda ekran görüntüsü alır.
# Windows'taki elle doğrulamanın Linux karşılığıdır; winit → Blitz → Dioxus olay zincirini uçtan uca dener.
# Kullanım: DISPLAY=:99 scripts/e2e-linux.sh <binary> <çıktı-klasörü>
set -euo pipefail
BIN=${1:-target/debug/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e}
mkdir -p "$OUT"
"$BIN" > "$OUT/app.log" 2>&1 &
APP=$!
trap 'kill $APP 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do
  WIN=$(xdotool search --name '^Kiroku$' 2>/dev/null | head -1 || true)
  [ -n "${WIN:-}" ] && break
  sleep 0.5
done
[ -n "${WIN:-}" ] || { echo "pencere açılmadı"; cat "$OUT/app.log"; exit 1; }
xdotool windowfocus --sync "$WIN" || true
sleep 4
shot() { sleep "${2:-1.2}"; import -window root "$OUT/$1.png"; echo "✓ $1"; }

shot 01-acilis
# Fare tekerleği ile içerik alanını kaydır (onscroll + sanallaştırma)
xdotool mousemove 800 500; for _ in $(seq 1 12); do xdotool click 5; done
shot 02-kaydirildi
for _ in $(seq 1 12); do xdotool click 4; done
# Karta tıkla (seçim), klavye ile sağa iki adım, Enter ile modal
xdotool mousemove 343 250 click 1; sleep 0.4
xdotool key Right Right
shot 03-klavye-secim
xdotool key Return
shot 04-modal
xdotool key Escape
shot 05-modal-kapandi 0.8
# Açılır menü ve seçim
xdotool mousemove 1100 33 click 1
shot 06-acilir-menu
xdotool mousemove 1100 117 click 1
shot 07-puana-gore
# Ctrl+K ile arama ve yazma
xdotool key ctrl+k; sleep 0.3
xdotool type --delay 60 'kaze'
shot 08-arama
xdotool key Escape; sleep 0.3
xdotool key ctrl+a 2>/dev/null || true
# Sağ tık menüsü
xdotool mousemove 343 250 click 3
shot 09-sag-tik
xdotool key Escape; sleep 0.3
# Pencere boyutu değişimi
xdotool windowsize "$WIN" 980 700
shot 10-yeniden-boyut 2
# Ctrl+B ile kenar çubuğunu daralt
xdotool key ctrl+b
shot 11-kenar-cubugu-dar
echo "bitti: $OUT"
