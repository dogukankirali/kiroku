#!/usr/bin/env bash
# Giriş akışını gerçek pencerede ve yerel Worker'a karşı dener: yanlış şifre, giriş, yeniden
# açılışta oturumun geri gelmesi (kimlik deposu), çıkış. Önce `wrangler dev` (8787) çalışmalı ve
# test kullanıcısı açılmış olmalı (bkz. tests/api_integration.rs başı).
# Kullanım: DISPLAY=:99 scripts/e2e-auth-linux.sh <binary> <çıktı> <kullanıcı> <şifre>
set -euo pipefail
BIN=${1:-target/debug/kiroku-desktop}
OUT=${2:-/tmp/kiroku-e2e-auth}
USER_NAME=${3:?kullanıcı adı}
PASS=${4:?şifre}
mkdir -p "$OUT"
export KIROKU_HOME="$OUT/home"
export KIROKU_API_ORIGIN=${KIROKU_API_ORIGIN:-http://127.0.0.1:8787}
# Bu kapsayıcıda keyutils süreçler arasında kalıcı değil: geliştirme dosya deposu (Windows'ta Kimlik Bilgileri Yöneticisi)
export KIROKU_CREDENTIALS=file
rm -rf "$KIROKU_HOME"
start_app() {
  "$BIN" >> "$OUT/app.log" 2>&1 &
  APP=$!
  for _ in $(seq 1 60); do
    WIN=$(xdotool search --name '^Kiroku$' 2>/dev/null | head -1 || true)
    [ -n "${WIN:-}" ] && break
    sleep 0.5
  done
  [ -n "${WIN:-}" ] || { echo "pencere açılmadı"; exit 1; }
  xdotool windowmove "$WIN" 0 0
  xdotool windowfocus --sync "$WIN" || true
  sleep 8
}
stop_app() { kill "$APP" 2>/dev/null || true; wait "$APP" 2>/dev/null || true; sleep 1; }
trap 'kill ${APP:-0} 2>/dev/null || true' EXIT
shot() { sleep "${2:-1.2}"; import -window root "$OUT/$1.png"; echo "✓ $1"; }

start_app
# Girişsizken web gibi tam ekran giriş düzeni (kenar çubuğu yok); kullanıcı adı alanı odaklı gelir
# Form dikeyde ortalı: hata kutusu çıkınca alanlar yukarı kayar (koordinatlar buna göre)
shot 01-giris-formu
xdotool type --delay 40 "$USER_NAME"; sleep 0.3
xdotool mousemove 1054 514 click 1; sleep 0.6; xdotool type --delay 40 "yanlis-sifre"; sleep 0.3
xdotool key Return; shot 02-yanlis-sifre 2
xdotool mousemove 1054 544 click 1; xdotool key ctrl+a BackSpace; xdotool type --delay 30 "$PASS"
xdotool mousemove 1217 544 click 1; shot 03-sifre-goster 0.8
xdotool mousemove 1217 544 click 1; sleep 0.4
xdotool mousemove 1054 597 click 1; shot 04-giris-yapildi 2.5
stop_app
start_app; shot 05-yeniden-acilis 1.5
# Web gibi sağ üstteki avatar → hesap menüsü (kullanıcı adı, e-posta, Profil, Çıkış yap)
xdotool mousemove 1315 33 click 1; shot 06-hesap-menusu 1.2
grep -q "oturum geri yüklendi" "$OUT/app.log" && echo "✓ oturum geri yüklendi" || { echo "oturum geri gelmedi"; exit 1; }
# Çıkış: anahtar sunucuda iptal edilir, depo temizlenir
xdotool mousemove 1160 "${LOGOUT_Y:-184}"; sleep 0.5; xdotool click 1; shot 07-cikis 2.5
# Çıkıştan sonra yine tam ekran giriş düzeni
grep -q "çıkış yapıldı" "$OUT/app.log" && echo "✓ çıkış yapıldı" || { echo "çıkış olmadı"; exit 1; }
grep -q "kk_" "$KIROKU_HOME/config/dev-session.json" && { echo "depo temizlenmedi"; exit 1; } || echo "✓ depo temizlendi"
grep -E "kk_[A-Za-z0-9]" "$OUT/app.log" "$KIROKU_HOME"/logs/* && { echo "anahtar loga sızdı"; exit 1; } || echo "✓ loglarda anahtar yok"
grep -F "$PASS" "$OUT/app.log" "$KIROKU_HOME"/logs/* && { echo "şifre loga sızdı"; exit 1; } || echo "✓ loglarda şifre yok"
echo "tamam"
