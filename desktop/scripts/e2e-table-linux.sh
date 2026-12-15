#!/usr/bin/env bash
# Anime tablosunu gerçek pencerede dener (Xvfb + xdotool): kapak önizlemesi, satır açma,
# sıralama, sütun sürükleme ve genişlik, tablo görünümü ayarları, sayfalama, tür filtresi.
# Koordinatlar 1360×860 pencere ve Tasarım sistemi → Tablo sekmesi içindir.
# Kullanım: DISPLAY=:99 scripts/e2e-table-linux.sh <binary> <çıktı-klasörü>
set -euo pipefail
BIN=${1:-target/debug/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-table}
mkdir -p "$OUT"
export KIROKU_HOME="$OUT/home"
rm -rf "$KIROKU_HOME"
# Uygulama girişsizken yalnızca giriş ekranını gösterir. Kabuğu sınamak için çevrimdışı bir oturum
# yerleştirilir: sunucu kapalı bir yerel port, profil alınamaz, oturum "çevrimdışı" sürer.
# (Giriş akışının kendisi scripts/e2e-auth-linux.sh'ta yerel Worker'a karşı denenir.)
export KIROKU_API_ORIGIN=http://127.0.0.1:9 KIROKU_CREDENTIALS=file
mkdir -p "$KIROKU_HOME/config"
echo '{"http://127.0.0.1:9":"{\"token\":\"kk_e2e_cevrimdisi\",\"token_id\":null,\"username\":\"e2e\",\"is_admin\":true}"}' > "$KIROKU_HOME/config/dev-session.json"
"$BIN" >> "$OUT/app.log" 2>&1 &
APP=$!
trap 'kill $APP 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do
  WIN=$(xdotool search --name '^Kiroku$' 2>/dev/null | head -1 || true)
  [ -n "${WIN:-}" ] && break
  sleep 0.5
done
[ -n "${WIN:-}" ] || { echo "pencere açılmadı"; exit 1; }
xdotool windowmove "$WIN" 0 0
xdotool windowfocus --sync "$WIN" || true
sleep 4
shot() { sleep "${2:-1.2}"; import -window root "$OUT/$1.png"; echo "✓ $1"; }
pref() { grep -A3 "\"$1\"" "$KIROKU_HOME/config/prefs.json" | tr -d ' \n'; echo; }

xdotool mousemove 104 765 click 1; sleep 1.5
xdotool mousemove 540 150 click 1; shot 01-tablo 2
# Kapağın üzerine gel: büyük önizleme
xdotool mousemove 345 305; shot 02-kapak-onizleme
# Satırı aç (soldaki ok)
xdotool mousemove 289 303 click 1; shot 03-satir-acik 1.5
xdotool mousemove 289 303 click 1; sleep 0.8
# Puan başlığına tıkla: artan, yeniden: azalan
xdotool mousemove 903 247 click 1; shot 04-puan-artan
xdotool mousemove 903 247 click 1; shot 05-puan-azalan
# İsim sütununu genişlet (sağ kenardaki tutamaç); pay, payı olan ilk komşudan alınır
xdotool mousemove 591 247 mousedown 1; sleep 0.2
for x in 605 620 641; do xdotool mousemove $x 247; sleep 0.15; done
xdotool mouseup 1; shot 06-genislik
# Durum başlığını sürükleyip Türler'in üstüne bırak
xdotool mousemove 692 247 mousedown 1; sleep 0.2
for x in 660 760 900 1050 1100; do xdotool mousemove $x 247; sleep 0.15; done
shot 07-sutun-surukleniyor 0.6
xdotool mouseup 1; shot 08-sutun-tasindi
# Tablo görünümü: 20 satır, Türler sütununu gizle
xdotool mousemove 1248 201 click 1; shot 09-gorunum-ayarlari
xdotool mousemove 343 280 click 1; sleep 0.6
xdotool mousemove 922 280 click 1; sleep 0.6
shot 10-ayarlar-secildi 0.4
pref table_rows_per_page
pref table_hidden_columns
xdotool mousemove 1248 201 click 1; sleep 0.6
# Sonraki sayfa
xdotool mousemove 1253 817 click 1; shot 11-sayfa-2
# Klavye: gövdeye odaklan, ↓↓ Enter ile aç
xdotool mousemove 700 400 click 1; sleep 0.8; xdotool key Down; sleep 0.5; xdotool key Return; shot 12-klavye-ac 1.5
grep -i panic "$OUT/app.log" && { echo "panik var"; exit 1; } || true
echo "tamam"
