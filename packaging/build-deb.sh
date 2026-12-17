#!/usr/bin/env bash
# Construit dist/bootmyusb_<version>_amd64.deb
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
VERSION="$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)"
BIN="target/release/bootmyusb"
DIST="dist"
[ -x "$BIN" ] || { echo "Compile d'abord : cargo build --release" >&2; exit 1; }

root="$(mktemp -d)"
chmod 755 "$root"
trap 'rm -rf "$root"' EXIT

install -Dm755 "$BIN" "$root/usr/bin/bootmyusb"
install -Dm644 packaging/bootmyusb.desktop "$root/usr/share/applications/bootmyusb.desktop"
install -Dm644 packaging/bootmyusb.svg "$root/usr/share/icons/hicolor/scalable/apps/bootmyusb.svg"
install -Dm644 packaging/io.github.bootmyusb.BootMyUSB.policy "$root/usr/share/polkit-1/actions/io.github.bootmyusb.BootMyUSB.policy"
install -d "$root/usr/share/doc/bootmyusb"

size="$(du -sk "$root/usr" | cut -f1)"
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: bootmyusb
Version: $VERSION
Architecture: amd64
Maintainer: BootMyUSB <bootmyusb@localhost>
Section: utils
Priority: optional
Installed-Size: $size
Depends: libc6 (>= 2.43)
Recommends: parted, dosfstools, exfatprogs, ntfs-3g, e2fsprogs, pkexec, polkitd
Homepage: https://github.com/nt-b3st/BootMyUSB
Description: Crée des clés USB amorçables depuis une image ISO
 BootMyUSB écrit une image ISO/IMG sur une clé USB, vérifie la copie
 avec une empreinte SHA-256, et formate la clé en FAT32, exFAT, NTFS
 ou ext4 avec une table MBR ou GPT.
 .
 Inspiré de Rufus, avec son propre code, pour Linux et Windows.

EOF

cat > "$root/usr/share/doc/bootmyusb/copyright" <<'EOF'
BootMyUSB
Code indépendant, inspiré de Rufus (https://github.com/pbatard/rufus),
sans aucun code de Rufus.
Licence : GPL-3.0-or-later.
Le texte complet de la licence se trouve dans /usr/share/common-licenses/GPL-3.
EOF

gzip -9n -c README.md > "$root/usr/share/doc/bootmyusb/README.md.gz"
gzip -9n -c /dev/null > "$root/usr/share/doc/bootmyusb/changelog.gz" || true

mkdir -p "$DIST"
fakeroot dpkg-deb --root-owner-group -Zxz -b "$root" "$DIST/bootmyusb_${VERSION}_amd64.deb" >/dev/null
echo "Paquet créé : $DIST/bootmyusb_${VERSION}_amd64.deb"
