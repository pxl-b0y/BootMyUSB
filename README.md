# BootMyUSB

[Français](README.fr.md)

Create bootable USB drives on Linux and Windows.
One file to run. A real native window: no browser opens.

![The BootMyUSB window](docs/screenshot-en.png)

BootMyUSB is **inspired by [Rufus](https://github.com/pbatard/rufus)**.
Rufus only runs on Windows. BootMyUSB takes its basic idea and runs natively
on Linux, with the same code on Windows.

BootMyUSB is an independent code base: it shares no code with Rufus. Both are
free software under the GPL-3.0-or-later licence. BootMyUSB is not an official
Rufus project and is not linked to its author.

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

Double-click `BootMyUSB.exe`.

## Administrator rights

Writing to a disk needs root rights. The window still runs as your account.
The password is never asked at launch. It is asked for each write:

- Linux: `pkexec` opens the system password box (polkit);
- Windows: the UAC prompt opens.

The writer process starts, writes, checks and ends. No root process stays
alive after the write. Read-only actions (drive list, hash) need no password.

The text under the title shows the state:

- "administrator": the program already runs as root, no prompt;
- "admin rights asked when writing": the password will be asked on Start.

Progress appears in the window. If you cancel the password box, the window
says so. Closing the window during a write stops the write.

## Log file

Every write is saved in a log file with a date and time for each line. The
window shows the path at the bottom of the log panel. On Linux the file is
`~/.cache/bootmyusb/bootmyusb.log`. When it passes 2 MB, it becomes
`bootmyusb.log.1`.

## Install

**Linux, without an administrator password**

```bash
./install.sh
```

This copies the program to `~/.local/bin`, adds an application menu entry and
the icon. Then start "BootMyUSB" from the menu.

**Windows**

Nothing to install. Put `BootMyUSB.exe` where you want and run it.

## Packages

| Format | File | Install |
|---|---|---|
| AppImage | `BootMyUSB-1.2.0-x86_64.AppImage` | `chmod +x`, then double-click |
| Debian / Ubuntu | `bootmyusb_1.2.0_amd64.deb` | `sudo apt install ./bootmyusb_1.2.0_amd64.deb` |
| Fedora / openSUSE | `bootmyusb-1.2.0-1.x86_64.rpm` | `sudo dnf install ./bootmyusb-1.2.0-1.x86_64.rpm` |
| Flatpak | `BootMyUSB-1.2.0-x86_64.flatpak` | `flatpak install --user ./BootMyUSB-1.2.0-x86_64.flatpak` |
| Linux archive | `bootmyusb-1.2.0-linux-x86_64.tar.gz` | unpack, then `./install.sh` |
| Windows | `BootMyUSB-1.2.0-windows-x64.zip` | unpack, then `BootMyUSB.exe` |

The published packages are built on Ubuntu 26.04 (glibc 2.43). On an older
distribution, rebuild with `make deb`, `make rpm` or `make appimage`: the
packages then use the glibc of your machine.

### Flatpak

```bash
flatpak install --user ./BootMyUSB-1.2.0-x86_64.flatpak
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
- Detailed log of each command, saved in a log file.
- The drive list is read without root rights; only the write asks for them.
- Interface in English or French, following the system language.

## Compare

Simple view, from each project's documentation (December 2026):

| | BootMyUSB | [balenaEtcher](https://etcher.io) | [Ventoy](https://www.ventoy.net) |
|---|---|---|---|
| Writes an ISO/IMG to a USB drive | Yes, raw | Yes, raw | No: copies ISO files onto a Ventoy drive |
| Several ISOs on one drive | No | No | Yes |
| Format as FAT32, exFAT, NTFS, ext4 | Yes | No | No |
| Check after writing (SHA-256) | Yes | Yes | No |
| Persistent Linux partition | No | No | Yes |
| Windows install drive without TPM | No (planned) | No | No |
| Interface | Native window (Rust) | Electron app | Ventoy2Disk |
| Linux | Yes | Yes | Yes |
| Windows | Builds, not tried on a real machine | Yes | Yes |
| macOS | No | Yes | No |
| Licence | GPL-3.0-or-later | Apache-2.0 | GPL-3.0 |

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
make deb             # dist/bootmyusb_1.2.0_amd64.deb
make rpm             # dist/bootmyusb-1.2.0-1.x86_64.rpm
make appimage        # dist/BootMyUSB-1.2.0-x86_64.AppImage
make flatpak         # dist/BootMyUSB-1.2.0-x86_64.flatpak
make packages        # the four Linux packages
```

The `windows` target needs the MinGW linker:
`sudo apt install gcc-mingw-w64-x86-64`.

The `rpm` and `flatpak` targets need `rpm` and `flatpak-builder`.

## Repository layout

```
src/main.rs            program: interface, writing, checking, log, worker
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
- The drive size and serial number are checked again just before any write.
  If the drive changed, the write is cancelled.
- The drive partitions are unmounted before writing.
- The password is asked for each write (`pkexec` on Linux, UAC on Windows).
- A lock stops two writes at the same time on the same drive.
- The log file keeps a dated record of each write.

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
The unit tests cover SHA-256, task file reading, dates and the log file.

## Contributing

Bug reports and proposals are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md)
before you send a change.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

The GPL-3.0-or-later licence is the same licence as Rufus. BootMyUSB only
uses its own code and the Rust libraries listed in `Cargo.lock`.
