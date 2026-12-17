# Roadmap

Planned improvements for BootMyUSB, in the order they will be done.

## Quick (one evening)

- [x] Hide diskpart windows with `CREATE_NO_WINDOW` in one function (`hide_window()`)
- [x] Check `windows_subsystem = "windows"` in `src/main.rs` (already set on line 1)
- [ ] Update the README: Windows is tested, with the Windows version used
      (waiting: Windows version to fill in)
- [x] Clarify the "inspired by Rufus" wording and the license
- [x] Add an honest comparison table (BootMyUSB / Etcher / Ventoy)

## Security

- [x] Replace the 15-minute root helper with one elevation per write (pkexec/polkit)
- [x] Re-check the target disk (serial number, size) right before the write
- [x] Write a log file, not only to the console

## Main feature

- [ ] "Windows install drive" mode: GPT + FAT32
- [ ] Split `install.wim` into `.swm` files (with wimlib)
- [ ] NTFS + UEFI:NTFS alternative for large files
- [ ] Windows 11 options: TPM/RAM bypass, local account (to test on recent versions)

## Later

- [ ] macOS support
- [ ] Replace diskpart with PowerShell or the Win32 API (DeviceIoControl)
- [ ] Demo GIF and published releases
