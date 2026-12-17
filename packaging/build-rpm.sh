#!/usr/bin/env bash
# Construit dist/bootmyusb-<version>-1.x86_64.rpm
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$here"
VERSION="$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)"
BIN="target/release/bootmyusb"
DIST="$PWD/dist"
[ -x "$BIN" ] || { echo "Compile d'abord : cargo build --release" >&2; exit 1; }
command -v rpmbuild >/dev/null || { echo "rpmbuild absent : sudo apt install rpm" >&2; exit 1; }

top="$(mktemp -d)"
trap 'rm -rf "$top"' EXIT

mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
cp "$BIN" "$top/SOURCES/bootmyusb"
cp packaging/bootmyusb.desktop "$top/SOURCES/bootmyusb.desktop"
cp packaging/bootmyusb.svg "$top/SOURCES/bootmyusb.svg"
cp packaging/io.github.bootmyusb.BootMyUSB.policy "$top/SOURCES/io.github.bootmyusb.BootMyUSB.policy"

cat > "$top/SPECS/bootmyusb.spec" <<EOF
Name:           bootmyusb
Version:        $VERSION
Release:        1
Summary:        Crée des clés USB amorçables depuis une image ISO
License:        GPL-3.0-or-later
URL:            https://github.com/nt-b3st/BootMyUSB
BuildArch:      x86_64
Requires:       parted dosfstools
Recommends:     exfatprogs ntfs-3g polkit polkit-policy

%description
BootMyUSB écrit une image ISO/IMG sur une clé USB, vérifie la copie avec
une empreinte SHA-256, et formate la clé en FAT32, exFAT, NTFS ou ext4
avec une table MBR ou GPT.
Inspiré de Rufus, avec son propre code, pour Linux et Windows.

%install
mkdir -p %{buildroot}%{_bindir}
mkdir -p %{buildroot}%{_datadir}/applications
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
mkdir -p %{buildroot}%{_datadir}/polkit-1/actions
install -m 755 %{_sourcedir}/bootmyusb %{buildroot}%{_bindir}/bootmyusb
install -m 644 %{_sourcedir}/bootmyusb.desktop %{buildroot}%{_datadir}/applications/bootmyusb.desktop
install -m 644 %{_sourcedir}/bootmyusb.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/bootmyusb.svg
install -m 644 %{_sourcedir}/io.github.bootmyusb.BootMyUSB.policy %{buildroot}%{_datadir}/polkit-1/actions/io.github.bootmyusb.BootMyUSB.policy

%files
%{_bindir}/bootmyusb
%{_datadir}/applications/bootmyusb.desktop
%{_datadir}/icons/hicolor/scalable/apps/bootmyusb.svg
%{_datadir}/polkit-1/actions/io.github.bootmyusb.BootMyUSB.policy

%changelog
* Thu Dec 10 2026 BootMyUSB <bootmyusb@localhost> - $VERSION-1
- Première version.
EOF

rpmbuild -bb --define "_topdir $top" --define "_build_id_links none" \
  "$top/SPECS/bootmyusb.spec" >/dev/null

mkdir -p "$DIST"
cp "$top"/RPMS/x86_64/*.rpm "$DIST/bootmyusb-${VERSION}-1.x86_64.rpm"
echo "Paquet créé : $DIST/bootmyusb-${VERSION}-1.x86_64.rpm"
