#!/usr/bin/env bash
# Construit dist/BootMyUSB-<version>-x86_64.flatpak
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
VERSION="$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)"
DIST="$PWD/dist"
APP_ID="io.github.bootmyusb.BootMyUSB"

command -v flatpak-builder >/dev/null || {
  echo "flatpak-builder absent : sudo apt install flatpak-builder" >&2; exit 1; }

if ! flatpak remotes --user | grep -q flathub; then
  echo "Ajout du dépôt Flathub (utilisateur)…"
  flatpak remote-add --user --if-not-exists flathub \
    https://dl.flathub.org/repo/flathub.flatpakrepo
fi

# Sources copiées sans le dossier target : la compilation se fait dans le SDK,
# pour ne pas dépendre de la glibc de la machine qui fabrique le paquet.
rm -rf build-src
mkdir -p build-src
cp Cargo.toml Cargo.lock build-src/
cp -r src build-src/src
cp packaging/bootmyusb.desktop packaging/bootmyusb.svg \
   packaging/${APP_ID}.metainfo.xml build-src/

mkdir -p "$DIST"
repo="$(mktemp -d)"
trap 'rm -rf "$repo" build-dir build-src' EXIT

flatpak-builder --user --force-clean --repo="$repo" \
  --install-deps-from=flathub --disable-rofiles-fuse build-dir packaging/${APP_ID}.yml

flatpak build-bundle "$repo" \
  "$DIST/BootMyUSB-${VERSION}-x86_64.flatpak" "$APP_ID"
echo "Paquet créé : $DIST/BootMyUSB-${VERSION}-x86_64.flatpak"
