#!/usr/bin/env bash
# Anime ayrıntı sayfasını gerçek pencerede, yerel Worker ve sahte AniList ile dener: üst çubuk
# aramasından açma, AniList bilgileri, kaydırma, spoiler etiketleri, ilişkili animeye geçiş,
# geri dönüş. Kullanıcının arşivinde QUERY ile bulunan bir anime olmalı.
# Kullanım: DISPLAY=:99 KIROKU_ANILIST_URL=http://127.0.0.1:8001 scripts/e2e-detail-linux.sh <binary> <çıktı> <kullanıcı> <şifre>
set -euo pipefail
BIN=${1:-target/release/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-detail}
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
shot() { sleep "${2:-1.2}"; import -window root -crop 1360x860+0+0 "$OUT/$1.png"; echo "✓ $1"; }
wheel() { xdotool mousemove 800 600; for _ in $(seq 1 "$1"); do xdotool click 5; done; }

xdotool type --delay 40 "$USER_NAME"; xdotool mousemove 1054 514 click 1; sleep 0.5
xdotool type --delay 40 "$PASS"; xdotool key Return; sleep 4
xdotool mousemove 1100 33 click 1; sleep 0.3; xdotool type --delay 50 "${QUERY:-yerel anime 25}"; sleep 1.5
xdotool key Down Return; shot 01-ayrinti 4
wheel 24; shot 02-bilgiler-fragman 1.5
wheel 30; shot 03-iliskili-karakterler 1.5
wheel 30; sleep 1; xdotool mousemove 1237 420 click 1; shot 04-spoiler 0.8
xdotool mousemove 822 650 click 1; shot 05-iliskili-anime 4
xdotool key alt+Left; shot 06-geri 3
