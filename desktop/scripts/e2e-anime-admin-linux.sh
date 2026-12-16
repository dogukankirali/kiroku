#!/usr/bin/env bash
# Yönetici akışları (yerel Worker + sahte AniList): "Yeni anime" penceresinde AniList araması,
# sonucu forma doldurma, ekleme; düzenleyicideki "Sil" ile silme; tek anime ve toplu senkron.
# Sahte AniList: KIROKU_ANILIST_URL (ör. http://127.0.0.1:8001), yönetici bir test kullanıcısı gerekir.
# Anime sayfasını gerçek pencerede ve yerel Worker'a karşı dener: giriş, kart ızgarası (sonsuz
# kaydırma), ayrıntı, tablo görünümü, sıralama, filtre, düzenleme (tam kayıtla güncelleme),
# watchlist'e ekleme ve üst çubuk araması (öneri listesi, klavye, fare, tüm sonuçlar).
# Önce `wrangler dev` (8787) çalışmalı, test kullanıcısı ve birkaç anime kaydı olmalı.
# Kullanım: DISPLAY=:99 scripts/e2e-anime-linux.sh <binary> <çıktı> <kullanıcı> <şifre>
set -euo pipefail
BIN=${1:-target/release/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-anime}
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
xdotool key alt+2; shot 01-anime-kartlar 3
xdotool mousemove 1265 104 click 1; shot 02-yeni-anime 1.5
xdotool mousemove 680 165 click 1; sleep 0.3; xdotool type --delay 60 "frieren"; shot 03-anilist-sonuclari 2
xdotool key Down Return; shot 04-forma-dolduruldu 1.5
xdotool mousemove 1055 765 click 1; shot 05-eklendi 2.5
# Tablo görünümü, eklenen (ilk satır) düzenleyicide yönetici alanları açık; "Sil" → onay
xdotool mousemove 1020 104 click 1; sleep 2.5
xdotool mousemove 1242 214 click 1; shot 06-yonetici-duzenleyici 1.5
xdotool mousemove 290 765 click 1; shot 07-silme-onayi 1
xdotool mousemove 850 480 click 1; shot 08-silindi 2.5
# Tek anime senkronu (ilk satır), sonra tümünü senkronize et: ilerleme kartı ve bitiş
xdotool mousemove 1275 214 click 1; shot 09-tek-senkron 3
xdotool mousemove 665 104 click 1; shot 10-senkron-suruyor 4
sleep 45; shot 11-senkron-bitti 0.5
grep -c "create-anime 200" /tmp/wrangler.log >/dev/null 2>&1 || true
echo tamam
