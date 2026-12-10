#!/usr/bin/env bash
# Construit dist/BootMyUSB-<version>-x86_64.AppImage
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
VERSION="$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)"
BIN="target/release/bootmyusb"
DIST="$PWD/dist"
[ -x "$BIN" ] || { echo "Compile d'abord : cargo build --release" >&2; exit 1; }

cache="packaging/.cache"
tool="$cache/appimagetool-x86_64.AppImage"
mkdir -p "$cache"
if [ ! -x "$tool" ]; then
  echo "Téléchargement de appimagetool…"
  curl -fsSL -o "$tool" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$tool"
fi

appdir="$(mktemp -d)"
chmod 755 "$appdir"
trap 'rm -rf "$appdir"' EXIT

mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
         "$appdir/usr/share/icons/hicolor/scalable/apps"
install -m 755 "$BIN" "$appdir/usr/bin/bootmyusb"
install -m 644 packaging/bootmyusb.svg "$appdir/bootmyusb.svg"
install -m 644 packaging/bootmyusb.desktop "$appdir/bootmyusb.desktop"

cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/bootmyusb" "$@"
EOF
chmod +x "$appdir/AppRun"

mkdir -p "$DIST"
rm -f "$DIST/BootMyUSB-${VERSION}-x86_64.AppImage"
ARCH=x86_64 "$tool" --appimage-extract-and-run "$appdir" \
  "$DIST/BootMyUSB-${VERSION}-x86_64.AppImage" >/dev/null 2>&1 \
  || ARCH=x86_64 "$tool" "$appdir" "$DIST/BootMyUSB-${VERSION}-x86_64.AppImage"
chmod +x "$DIST/BootMyUSB-${VERSION}-x86_64.AppImage"
echo "Paquet créé : $DIST/BootMyUSB-${VERSION}-x86_64.AppImage"
