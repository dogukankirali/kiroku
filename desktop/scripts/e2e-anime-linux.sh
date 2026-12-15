#!/usr/bin/env bash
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
xdotool mousemove 420 300; shot 02-kart-uzerinde 1
wheel_down() { xdotool mousemove 800 500; for _ in $(seq 1 "$1"); do xdotool click 5; done; }
wheel_down 30; shot 03-kaydirma-sonraki-sayfa 3
grep -c "get-anime-table" /tmp/wrangler.log > /dev/null 2>&1 || true
xdotool mousemove 420 300 click 1; shot 04-ayrinti 1.5
xdotool key Escape; sleep 0.8
# Tablo görünümü
xdotool mousemove "${TABLE_X:-1150}" "${HEAD_Y:-106}" click 1; shot 05-tablo 3
# Filtreler → "Tamamlandı"
xdotool mousemove "${FILTER_X:-765}" "${HEAD_Y:-103}" click 1; shot 06-filtreler 1.5
# "Film" çipi: sunucu filtresi, liste ve sayaç değişir
xdotool mousemove 640 291 click 1; shot 07-film-filtresi 2.5
# Çipe tekrar basınca filtre kalkar; Filtreler düğmesi paneli kapatır
xdotool mousemove 640 291 click 1; sleep 2
xdotool mousemove "${FILTER_X:-765}" "${HEAD_Y:-103}" click 1; sleep 1.2
# İkinci satırı düzenle (web AnimeForm): bölüm tamamla, puan, kaydır, tarih, not, kaydet
xdotool mousemove 1258 287 click 1; shot 08-duzenleme 1.5
xdotool mousemove 754 331 click 1; sleep 0.4
xdotool mousemove 800 430 click 1; sleep 0.4
xdotool mousemove 780 500; for _ in $(seq 1 8); do xdotool click 5; done; shot 09a-form-alt 1
# "Başladım" takvimi: aç, bir gün seç; sonra notlar
xdotool mousemove 745 642 click 1; shot 09b-takvim 1
xdotool mousemove "${DAY_X:-572}" "${DAY_Y:-419}" click 1; sleep 0.5
xdotool mousemove 780 500; for _ in $(seq 1 8); do xdotool click 5; done; sleep 0.5
xdotool mousemove 782 675 click 1; sleep 0.3; xdotool type --delay 40 "Masaustunden not"; shot 09c-form-son 0.6
# Kaydet (tam kayıt: bölüm, puan, tarih, not), sonra yeniden açıp kalıcılığı gör
xdotool mousemove 1055 765 click 1; shot 09-kaydedildi 2.5
xdotool mousemove 1258 287 click 1; sleep 1.5
xdotool mousemove 780 500; for _ in $(seq 1 8); do xdotool click 5; done; shot 09d-yeniden-acildi 1
xdotool key Escape; sleep 0.8
# İlk satırdaki "Watchlist'e ekle"
xdotool mousemove 1225 214 click 1; shot 10-watchlist 2.5
# Üst çubuk araması (web SearchBox): Ana Sayfa'da Ctrl+K, yaz, öneri listesi
xdotool key Escape; sleep 0.5
xdotool key alt+1; sleep 1
xdotool key ctrl+k; sleep 0.5
xdotool type --delay 60 "Yerel Anime 3"; shot 11-arama-listesi 1.5
xdotool key Down Down; shot 12-arama-secim 0.8
xdotool key Return; shot 13-aramadan-ayrinti 2.5
xdotool key Escape; sleep 0.8
# Seçim yokken Enter: Anime sayfası aramayla süzülür
xdotool key ctrl+k; sleep 0.5
xdotool key ctrl+a BackSpace; xdotool type --delay 60 "Anime 4"; sleep 1.2
xdotool key Return; shot 14-tum-sonuclar 2.5
# Fareyle öneri seçimi
xdotool key alt+1; sleep 1
xdotool mousemove 1100 33 click 1; sleep 0.4
xdotool type --delay 60 "Yerel Anime 6"; sleep 1.5
xdotool mousemove 1100 "${HIT_Y:-80}" click 1; shot 15-fareyle-secim 2.5
echo "tamam"
