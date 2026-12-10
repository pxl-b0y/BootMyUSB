# BootMyUSB

[Français](README.fr.md)

Create bootable USB drives on Linux and Windows.
One file to run. A real native window: no browser opens.

![The BootMyUSB window](docs/screenshot-en.png)

BootMyUSB is **derived from [Rufus](https://github.com/pbatard/rufus)** (GPL-3.0).
Rufus only runs on Windows. BootMyUSB takes its basic features and runs
natively on Linux, with the same code on Windows.

## Language

The interface follows the system language. English is the default. French is
used when the system is in French.

To force a language, set `BOOTMYUSB_LANG`:

```bash
BOOTMYUSB_LANG=fr ./bootmyusb
BOOTMYUSB_LANG=en ./bootmyusb
```

## Run

**Linux**

```bash
./bootmyusb
```

**Windows**

Double-click `bootmyusb.exe`.

## Administrator rights

Writing to a disk needs root rights. The window still runs as your account.

At launch, BootMyUSB opens a terminal and starts a helper with `sudo` (Linux)
or with the UAC prompt (Windows). You type your password once. The helper stays
alive: later writes ask for nothing.

The text under the title shows the state:

- "administrator": the program already runs as root, no prompt;
- "administrator (helper ready)": the password is already given;
- "administrator rights asked at launch": type the password in the terminal, or
  click "Grant rights".

You can close the terminal after typing the password. To stop the helper, close
BootMyUSB. It also stops alone after 15 minutes without work.

Progress appears in the window and in the terminal. If the helper is gone, the
bar says so: close and start BootMyUSB again.

## Install

**Linux, without an administrator password**

```bash
./install.sh
```

This copies the program to `~/.local/bin`, adds an application menu entry and
the icon. Then start "BootMyUSB" from the menu.

**Windows**

Nothing to install. Put `bootmyusb.exe` where you want and run it.

## Packages

| Format | File | Install |
|---|---|---|
| AppImage | `BootMyUSB-1.1.0-x86_64.AppImage` | `chmod +x`, then double-click |
| Debian / Ubuntu | `bootmyusb_1.1.0_amd64.deb` | `sudo apt install ./bootmyusb_1.1.0_amd64.deb` |
| Fedora / openSUSE | `bootmyusb-1.1.0-1.x86_64.rpm` | `sudo dnf install ./bootmyusb-1.1.0-1.x86_64.rpm` |
| Flatpak | `BootMyUSB-1.1.0-x86_64.flatpak` | `flatpak install --user ./BootMyUSB-1.1.0-x86_64.flatpak` |
| Linux archive | `bootmyusb-1.1.0-linux-x86_64.tar.gz` | unpack, then `./install.sh` |
| Windows | `BootMyUSB-1.1.0-windows-x64.zip` | unpack, then `bootmyusb.exe` |

The published packages are built on Ubuntu 26.04 (glibc 2.43). On an older
distribution, rebuild with `make deb`, `make rpm` or `make appimage`: the
packages then use the glibc of your machine.

### Flatpak

```bash
flatpak install --user ./BootMyUSB-1.1.0-x86_64.flatpak
flatpak run io.github.bootmyusb.BootMyUSB
```

The Flatpak sandbox has no root rights. The window says so and the "Start"
button stays grey. The Flatpak is for looking at drives, choosing an image and
computing a hash. To write, use the `.deb`, the `.rpm` or the AppImage.

## Features

- Finds USB drives and SD cards. The system disk is excluded.
- Writes an ISO, IMG, RAW or VHD image in raw mode.
- Progress bar during the write.
- Check after writing: SHA-256 of the image compared with the disk content.
- Format only: FAT32, exFAT, NTFS, ext4 (ext4 on Linux only), MBR or GPT
  partition table, volume name.
- Bad block test with `badblocks` (Linux only, destructive).
- Detailed log of each command.
- The drive list is read without root rights; only the write asks for them.
- Interface in English or French, following the system language.

## Build it yourself

You need stable Rust (<https://rustup.rs>) and, on Linux, the X11, Wayland and
OpenGL development packages:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev
```

```bash
make build           # Linux binary: target/release/bootmyusb
make test            # unit tests
make windows         # Windows binary: target/x86_64-pc-windows-gnu/release/bootmyusb.exe
make package         # archives in dist/
make deb             # dist/bootmyusb_1.1.0_amd64.deb
make rpm             # dist/bootmyusb-1.1.0-1.x86_64.rpm
make appimage        # dist/BootMyUSB-1.1.0-x86_64.AppImage
make flatpak         # dist/BootMyUSB-1.1.0-x86_64.flatpak
make packages        # the four Linux packages
```

The `windows` target needs the MinGW linker:
`sudo apt install gcc-mingw-w64-x86-64`.

The `rpm` and `flatpak` targets need `rpm` and `flatpak-builder`.

## Repository layout

```
src/main.rs            program: interface, writing, checking, root helper
src/i18n.rs            language detection, English and French texts
src/sys/linux.rs       drives, mounting, formatting, badblocks, rights
src/sys/windows.rs     drives, formatting, UAC
packaging/             deb, rpm, AppImage and Flatpak scripts and resources
docs/                  screenshot
install.sh             install into ~/.local, without root
.github/workflows/     automatic Linux and Windows build
```

## Safety

- The disk that holds `/` never appears in the list.
- Nothing is written until the confirmation box is ticked, then a second
  confirmation with the drive name and size.
- The drive partitions are unmounted before writing.
- The write runs in a separate process, started with `sudo` or UAC.
- A lock stops two writes at the same time on the same drive.

## Limits

- No Windows 11 drive without TPM, no Windows To Go.
- No download of Microsoft ISO files.
- No Linux persistent partition, no VHD/FFU image as output.
- `.gz`, `.xz` and `.zip` images are not unpacked on the fly.
- Raw write only: the boot loader is not changed.
- Windows: the program builds, but writing and formatting have not been tried
  on a real Windows machine yet.

## Test state

Tested on Ubuntu 26.04: drive detection, writing a Windows 10 ISO, booting the
PC from the drive, formatting, deb, rpm, AppImage and Flatpak.
The unit tests cover the SHA-256 implementation and task file reading.

## Contributing

Bug reports and proposals are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md)
before you send a change.

## License

GPL-3.0-or-later, like Rufus. See [LICENSE](LICENSE).

BootMyUSB is not an official Rufus project and is not linked to its author.
