#!/usr/bin/env bash
# Kiroku kurulum paketini (NSIS) üretir ve SHA-256 dosyasını yazar.
#
#   scripts/build-installer.sh <sürüm> <gpu.exe> <cpu.exe> <libmpv-2.dll> <çıktı klasörü>
#
# Çıktı: <çıktı>/Kiroku-Setup-<sürüm>.exe ve .exe.sha256 (otomatik güncelleme ikisini de bekler).
# makensis yolu MAKENSIS ile değiştirilebilir (Windows: "C:/Program Files (x86)/NSIS/makensis.exe").
set -euo pipefail
[ $# -eq 5 ] || { echo "kullanım: $0 <sürüm> <gpu.exe> <cpu.exe> <libmpv-2.dll> <çıktı>" >&2; exit 2; }
VERSION=$1 GPU=$2 CPU=$3 DLL=$4 OUT=$5
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "sürüm X.Y.Z olmalı: $VERSION" >&2; exit 2; }
HERE=$(cd "$(dirname "$0")/.." && pwd)
MAKENSIS=${MAKENSIS:-makensis}
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
cp "$GPU" "$STAGE/kiroku.exe"
cp "$CPU" "$STAGE/kiroku-cpu.exe"
cp "$DLL" "$STAGE/libmpv-2.dll"
cp "$HERE/installer/LICENSES.txt" "$STAGE/LICENSES.txt"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
NAME="Kiroku-Setup-$VERSION.exe"
# NSIS yolları Windows'ta ters bölüyle de çalışır; mutlak yol veriyoruz
STAGE_ARG=$STAGE
if command -v cygpath >/dev/null 2>&1; then STAGE_ARG=$(cygpath -w "$STAGE"); OUT_ARG=$(cygpath -w "$OUT/$NAME"); else OUT_ARG="$OUT/$NAME"; fi
(cd "$HERE/installer" && "$MAKENSIS" -V2 -DVERSION="$VERSION" -DSRCDIR="$STAGE_ARG" -DOUTFILE="$OUT_ARG" kiroku.nsi)
(cd "$OUT" && sha256sum "$NAME" > "$NAME.sha256")
echo "$OUT/$NAME"
cat "$OUT/$NAME.sha256"
