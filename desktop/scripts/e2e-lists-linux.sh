#!/usr/bin/env bash
# Watchlist ve Waitlist sayfalarını gerçek pencerede, yerel Worker'a ve sahte AniList'e karşı dener:
# sürükle-bırak sıralama (PUT /watchlist/order), klavyeyle taşıma (Alt+↑), listeden çıkarma,
# "İzledim, tamamla" (düzenleyici Watchlist modunda), Waitlist'e yayınlanmamış anime ekleme,
# Watchlist'e taşıma ve çıkarma. Kullanıcının watchlist'inde en az 5 anime olmalı, waitlist boş olmalı.
# Kullanım: DISPLAY=:99 KIROKU_ANILIST_URL=http://127.0.0.1:8001 scripts/e2e-lists-linux.sh <binary> <çıktı> <kullanıcı> <şifre>
set -euo pipefail
BIN=${1:-target/release/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-lists}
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
shot() { sleep "${2:-1.2}"; xdotool mousemove 1300 820; sleep 0.3; import -window root -crop 1360x860+0+0 "$OUT/$1.png"; echo "✓ $1"; }

xdotool type --delay 40 "$USER_NAME"; xdotool mousemove 1054 514 click 1; sleep 0.5
xdotool type --delay 40 "$PASS"; xdotool key Return; sleep 4
xdotool key alt+3; shot 01-watchlist 3
# 5. satırı tutup 2. sıraya sürükle
xdotool mousemove 700 627 mousedown 1
for y in 610 580 540 500 460 420 380 340 310; do xdotool mousemove 700 $y; sleep 0.05; done
sleep 0.5; import -window root -crop 1360x860+0+0 "$OUT/02-surukleniyor.png"; echo "✓ 02-surukleniyor"
xdotool mouseup 1; shot 03-birakildi 2
# Klavye: 3. satıra bas, Alt+↑ ile bir yukarı taşı
xdotool mousemove 1000 440 click 1; sleep 0.4; xdotool key alt+Up; shot 04-klavye 2
# 4. satırı listeden çıkar
xdotool mousemove 1218 521 click 1; shot 05-cikarildi 2
# 2. satır: "İzledim, tamamla" → düzenleyici (Watchlist modu), Kaydet
xdotool mousemove 1176 309 click 1; shot 06-tamamla-duzenleyici 3
xdotool mousemove 1055 765 click 1; shot 07-tamamla-kaydedildi 2.5
# Waitlist: boş durum, ekleme penceresi, arama, iki sonuç ekle
xdotool key alt+4; shot 08-waitlist-bos 3
xdotool mousemove 1132 112 click 1; shot 09-ekle-penceresi 2.5
xdotool mousemove 680 300 click 1; sleep 0.3; xdotool type --delay 40 "kaiju"; shot 10-arama 1.5
xdotool mousemove 935 370 click 1; sleep 2
xdotool mousemove 935 458 click 1; shot 11-eklendi 2
xdotool key Escape; shot 12-waitlist 1.5
# İlkini Watchlist'e taşı, kalanı çıkar
xdotool mousemove 1166 203 click 1; shot 13-tasindi 2
xdotool mousemove 1208 203 click 1; shot 14-waitlist-cikarildi 2
xdotool key alt+3; shot 15-watchlist-son 3
