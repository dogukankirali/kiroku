#!/usr/bin/env bash
# Komut paletini (Ctrl+K) gerçek pencerede ve yerel Worker'a karşı dener: açma, anime araması
# (↓ + Enter → Anime sayfasında arama), sayfa süzme ("ayar" → Ayarlar), üst çubuktaki "Ctrl K"
# ipucuyla açma, yöneticiye "Yeni anime ekle", Ctrl+K ile kapatma. Yönetici hesabıyla çalıştır.
# Kullanım: DISPLAY=:99 scripts/e2e-palette-linux.sh <binary> <çıktı> <yönetici> <şifre>
set -euo pipefail
BIN=${1:-target/release/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-palette}
USER_NAME=${3:?kullanıcı adı}
PASS=${4:?şifre}
mkdir -p "$OUT"
export KIROKU_HOME="$OUT/home"
export KIROKU_API_ORIGIN=${KIROKU_API_ORIGIN:-http://127.0.0.1:8787}
export KIROKU_CREDENTIALS=file
rm -rf "$KIROKU_HOME"
"$BIN" >> "$OUT/app.log" 2>&1 &
APP=$!
trap 'kill $APP 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do
  WIN=$(xdotool search --name '^Kiroku$' 2>/dev/null | head -1 || true)
  [ -n "${WIN:-}" ] && break
  sleep 0.5
done
xdotool windowmove "$WIN" 0 0
xdotool windowfocus --sync "$WIN" || true
sleep 8
shot() { sleep "${2:-1.2}"; import -window root -crop 1360x860+0+0 "$OUT/$1.png"; echo "✓ $1"; }

xdotool type --delay 40 "$USER_NAME"; xdotool mousemove 1054 514 click 1; sleep 0.5
xdotool type --delay 40 "$PASS"; xdotool key Return; sleep 4
xdotool key ctrl+k; shot 01-palet 1
xdotool type --delay 60 "${QUERY:-yerel}"; sleep 1.2; xdotool key Down; shot 02-animeler 0.5
xdotool key Return; shot 03-anime-aramasi 3
xdotool key ctrl+k; sleep 1; xdotool type --delay 60 "ayar"; shot 04-sayfa-suzme 0.8
xdotool key Return; shot 05-ayarlar 1.5
xdotool mousemove 1247 33 click 1; shot 06-ipucuyla-acildi 1
xdotool type --delay 60 "yeni"; sleep 0.5; xdotool key Return; shot 07-yeni-anime 3
xdotool key Escape; sleep 1
xdotool key ctrl+k; sleep 1; xdotool key ctrl+k; shot 08-ctrl-k-kapatir 1
