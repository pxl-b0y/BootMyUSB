# Changelog

## 1.1.0 — 10 December 2026

- Bilingual interface: English and French. The language follows the system
  language. English is the default, French is used when the system is French.
  `BOOTMYUSB_LANG=fr` or `BOOTMYUSB_LANG=en` forces a language.
- The worker process gets the same language as the window.
- README in English and in French.

## 1.0.0 — 10 December 2026

First published version.

- Native window (egui/eframe) on Linux and Windows. No browser opens.
- USB drive and SD card detection with `lsblk` and `blkid`. The system disk is
  excluded.
- Raw write of an ISO, IMG, RAW or VHD image, with a progress bar.
- Check after writing with a SHA-256 hash, computed without any dependency.
- Formatting: FAT32, exFAT, NTFS and ext4, MBR or GPT table, volume name.
- Bad block test with `badblocks` (Linux).
- The password is asked once, at launch. A root helper then stays alive and
  stops with the window.
- Double confirmation before erasing a drive, and a detailed log.
- Packages: deb, rpm, AppImage, Flatpak, Linux archive, Windows zip.
- Automatic Linux and Windows build with GitHub Actions.
