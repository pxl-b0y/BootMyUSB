#!/usr/bin/env bash
# Installe BootMyUSB dans le dossier personnel de l'utilisateur.
# Aucun droit administrateur n'est demande.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Trouve le binaire : archive precompilee d'abord, puis dossier de compilation.
bin_src=""
for candidate in \
  "$here/bootmyusb" \
  "$here"/bootmyusb-*-linux-x86_64 \
  "$here/target/release/bootmyusb"; do
  if [ -x "$candidate" ]; then
    bin_src="$candidate"
    break
  fi
done

if [ -z "$bin_src" ]; then
  if command -v cargo >/dev/null 2>&1; then
    echo "Binaire absent. Compilation en cours…"
    (cd "$here" && cargo build --release)
    bin_src="$here/target/release/bootmyusb"
  else
    echo "Binaire introuvable et Rust n'est pas installé." >&2
    echo "Télécharge l'archive Linux précompilée, ou installe Rust (https://rustup.rs)." >&2
    exit 1
  fi
fi

icon_src=""
for candidate in "$here/packaging/bootmyusb.svg" "$here/bootmyusb.svg"; do
  if [ -f "$candidate" ]; then
    icon_src="$candidate"
    break
  fi
done

bin_dir="$HOME/.local/bin"
app_dir="$HOME/.local/share/applications"
icon_dir="$HOME/.local/share/icons/hicolor/scalable/apps"

mkdir -p "$bin_dir" "$app_dir" "$icon_dir"
install -m 755 "$bin_src" "$bin_dir/bootmyusb"

icon_line="utilities-terminal"
if [ -n "$icon_src" ]; then
  install -m 644 "$icon_src" "$icon_dir/bootmyusb.svg"
  icon_line="$icon_dir/bootmyusb.svg"
fi

cat > "$app_dir/bootmyusb.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=BootMyUSB
GenericName=Bootable USB creator
Comment=Crée des clés USB amorçables depuis une image ISO
Exec=$bin_dir/bootmyusb
Icon=$icon_line
Terminal=false
Categories=Utility;
Keywords=usb;iso;boot;flash;
StartupNotify=false
EOF

update-desktop-database "$app_dir" >/dev/null 2>&1 || true

echo "BootMyUSB est installé."
echo "Lance-le depuis le menu des applications, ou tape : $bin_dir/bootmyusb"
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "Ajoute $bin_dir à ton PATH pour taper simplement « bootmyusb »." ;;
esac
