# BootMyUSB

[English](README.md)

Crée des clés USB amorçables sous Linux et sous Windows.
Un seul fichier à lancer. Une vraie fenêtre native : le navigateur ne s'ouvre pas.

![La fenêtre de BootMyUSB](docs/screenshot.png)

BootMyUSB est **inspiré de [Rufus](https://github.com/pbatard/rufus)**.
Rufus n'existe que pour Windows. BootMyUSB reprend son idée de base et tourne
nativement sous Linux, avec le même code sous Windows.

BootMyUSB est un code indépendant : il ne partage aucun code avec Rufus. Les
deux sont des logiciels libres sous licence GPL-3.0-or-later. BootMyUSB n'est
pas un projet officiel de Rufus et n'est pas lié à son auteur.

## Langue

L'interface suit la langue du système. L'anglais est la langue par défaut. Le
français s'affiche quand le système est en français.

Pour forcer la langue, utilise `BOOTMYUSB_LANG` :

```bash
BOOTMYUSB_LANG=fr ./bootmyusb
BOOTMYUSB_LANG=en ./bootmyusb
```

## Lancer

**Linux**

```bash
./bootmyusb
```

**Windows**

Double-clique sur `BootMyUSB.exe`.

## Les droits administrateur

Écrire sur un disque demande les droits root. La fenêtre reste celle de ton
compte. Le mot de passe n'est jamais demandé au lancement. Il est demandé pour
chaque écriture :

- Linux : `pkexec` ouvre la fenêtre de mot de passe du système (polkit) ;
- Windows : la fenêtre UAC s'ouvre.

Le processus d'écriture démarre, écrit, vérifie et s'arrête. Aucun processus
root ne reste actif après l'écriture. Les actions en lecture seule (liste des
clés, empreinte) ne demandent pas de mot de passe.

Le texte sous le titre indique l'état :

- « administrateur » : le programme tourne déjà en root, aucune demande ;
- « droits administrateur demandés à l'écriture » : le mot de passe sera
  demandé au clic sur « Démarrer ».

La progression s'affiche dans la fenêtre. Si tu annules la fenêtre de mot de
passe, la fenêtre le dit. Fermer la fenêtre pendant une écriture arrête
l'écriture.

## Journal

Chaque écriture est enregistrée dans un fichier journal, avec la date et
l'heure sur chaque ligne. La fenêtre montre le chemin en bas du cadre Journal.
Sous Linux, le fichier est `~/.cache/bootmyusb/bootmyusb.log`. Quand il dépasse
2 Mo, il devient `bootmyusb.log.1`.

## Installer

**Linux, sans mot de passe administrateur**

```bash
./install.sh
```

Cela copie le programme dans `~/.local/bin`, ajoute une entrée au menu des
applications et l'icône. Ensuite, lance « BootMyUSB » depuis le menu.

**Windows**

Rien à installer. Pose `BootMyUSB.exe` où tu veux et lance-le.

## Paquets

| Format | Fichier | Installation |
|---|---|---|
| AppImage | `BootMyUSB-1.2.0-x86_64.AppImage` | `chmod +x` puis double-clic |
| Debian / Ubuntu | `bootmyusb_1.2.0_amd64.deb` | `sudo apt install ./bootmyusb_1.2.0_amd64.deb` |
| Fedora / openSUSE | `bootmyusb-1.2.0-1.x86_64.rpm` | `sudo dnf install ./bootmyusb-1.2.0-1.x86_64.rpm` |
| Flatpak | `BootMyUSB-1.2.0-x86_64.flatpak` | `flatpak install --user ./BootMyUSB-1.2.0-x86_64.flatpak` |
| Archive Linux | `bootmyusb-1.2.0-linux-x86_64.tar.gz` | décompresse, puis `./install.sh` |
| Windows | `BootMyUSB-1.2.0-windows-x64.zip` | décompresse, puis `BootMyUSB.exe` |

Les paquets publiés sont compilés sur Ubuntu 26.04 (glibc 2.43). Sur une
distribution plus ancienne, recompile avec `make deb`, `make rpm` ou
`make appimage` : les paquets utiliseront alors la glibc de ta machine.

### Flatpak

```bash
flatpak install --user ./BootMyUSB-1.2.0-x86_64.flatpak
flatpak run io.github.bootmyusb.BootMyUSB
```

Le bac à sable Flatpak n'a pas les droits root. La fenêtre le dit et le bouton
« Démarrer » reste grisé. Le Flatpak sert à consulter les clés, choisir une
image et calculer une empreinte. Pour écrire, prends le `.deb`, le `.rpm` ou
l'AppImage.

## Fonctions

- Détection des clés USB et des cartes SD. Le disque système est exclu.
- Écriture d'une image ISO, IMG, RAW ou VHD en mode brut.
- Barre de progression pendant l'écriture.
- Vérification après écriture : SHA-256 de l'image comparé au contenu du disque.
- Formatage seul : FAT32, exFAT, NTFS, ext4 (ext4 sous Linux seulement),
  table MBR ou GPT, nom du volume.
- Test des blocs défectueux avec `badblocks` (Linux seulement, destructif).
- Journal détaillé de chaque commande, enregistré dans un fichier journal.
- Liste des disques lue sans les droits root ; seule l'écriture les demande.
- Interface en anglais ou en français, selon la langue du système.

## Comparer

Vue simple, d'après la documentation de chaque projet (décembre 2026) :

| | BootMyUSB | [balenaEtcher](https://etcher.io) | [Ventoy](https://www.ventoy.net) |
|---|---|---|---|
| Écrit une ISO/IMG sur une clé USB | Oui, en mode brut | Oui, en mode brut | Non : copie les fichiers ISO sur une clé Ventoy |
| Plusieurs ISO sur une même clé | Non | Non | Oui |
| Formate en FAT32, exFAT, NTFS, ext4 | Oui | Non | Non |
| Vérifie après écriture (SHA-256) | Oui | Oui | Non |
| Partition persistante Linux | Non | Non | Oui |
| Clé d'installation Windows sans TPM | Non (prévu) | Non | Non |
| Interface | Fenêtre native (Rust) | Application Electron | Ventoy2Disk |
| Linux | Oui | Oui | Oui |
| Windows | Se compile, pas essayé sur une vraie machine | Oui | Oui |
| macOS | Non | Oui | Non |
| Licence | GPL-3.0-or-later | Apache-2.0 | GPL-3.0 |

## Construire soi-même

Il faut Rust stable (<https://rustup.rs>) et, sous Linux, les paquets de
développement X11, Wayland et OpenGL :

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev
```

```bash
make build           # binaire Linux : target/release/bootmyusb
make test            # tests unitaires
make windows         # binaire Windows : target/x86_64-pc-windows-gnu/release/bootmyusb.exe
make package         # archives dans dist/
make deb             # dist/bootmyusb_1.2.0_amd64.deb
make rpm             # dist/bootmyusb-1.2.0-1.x86_64.rpm
make appimage        # dist/BootMyUSB-1.2.0-x86_64.AppImage
make flatpak         # dist/BootMyUSB-1.2.0-x86_64.flatpak
make packages        # les quatre paquets Linux
```

La cible `windows` demande le lien MinGW :
`sudo apt install gcc-mingw-w64-x86-64`.

Les cibles `rpm` et `flatpak` demandent `rpm` et `flatpak-builder`.

## Structure du dépôt

```
src/main.rs            programme : interface, écriture, vérification, journal, worker
src/i18n.rs            détection de la langue, textes anglais et français
src/sys/linux.rs       disques, montage, formatage, badblocks, droits
src/sys/windows.rs     disques, formatage, UAC
packaging/             scripts deb, rpm, AppImage, Flatpak et ressources
docs/                  capture d'écran
install.sh             installation dans ~/.local, sans root
.github/workflows/     compilation automatique Linux et Windows
```

## Sécurité

- Le disque qui porte `/` n'apparaît jamais dans la liste.
- Rien n'est écrit sans la case de confirmation cochée, puis une seconde
  confirmation avec le nom et la taille du disque.
- La taille et le numéro de série du disque sont revérifiés juste avant
  l'écriture. Si la clé a changé, l'écriture est annulée.
- Les partitions de la clé sont démontées avant l'écriture.
- Le mot de passe est demandé pour chaque écriture (`pkexec` sous Linux,
  UAC sous Windows).
- Un verrou empêche deux écritures en même temps sur la même clé.
- Le fichier journal garde une trace datée de chaque écriture.

## Limites

- Pas de clé Windows 11 sans TPM, pas de Windows To Go.
- Pas de téléchargement d'ISO Microsoft.
- Pas de partition persistante Linux, pas d'image VHD/FFU en sortie.
- Les images `.gz`, `.xz` ou `.zip` ne sont pas décompressées à la volée.
- Écriture en mode brut uniquement : le chargeur d'amorçage n'est pas modifié.
- Windows : le programme se compile, mais l'écriture et le formatage n'ont pas
  encore été essayés sur une vraie machine Windows.

## État des tests

Testé sur Ubuntu 26.04 : détection des clés, écriture d'une ISO Windows 10,
démarrage du PC sur la clé, formatage, deb, rpm, AppImage et Flatpak.
Les tests unitaires couvrent SHA-256, la lecture des tâches, les dates et le
journal.

## Contribuer

Les rapports de bogues et les propositions sont bienvenus. Lis
[CONTRIBUTING.md](CONTRIBUTING.md) avant d'envoyer une modification.

## Licence

GPL-3.0-or-later. Voir [LICENSE](LICENSE).

C'est la même licence que Rufus. BootMyUSB n'utilise que son propre code et les
bibliothèques Rust listées dans `Cargo.lock`.
