//! Windows backend for BootMyUSB.
//!
//! Not tested on a real Windows machine yet. The commands follow the
//! documented behaviour of diskpart, PowerShell and raw device paths.

use crate::{i18n, run, run_stream, Ctx, Disk, Part};
use std::fs::{File, OpenOptions};
use std::os::windows::process::CommandExt;
use std::process::Command;

/// No console window for the child process (diskpart, powershell...).
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn sandboxed() -> bool {
    false
}

/// Single place that hides the console windows on Windows.
pub fn hide_window(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

pub fn command(prog: &str, args: &[&str]) -> (String, Vec<String>) {
    (
        prog.to_string(),
        args.iter().map(|s| s.to_string()).collect(),
    )
}

fn powershell(script: &str) -> (i32, String) {
    run(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )
}

fn disk_arg(id: &str) -> String {
    id.to_string()
}

pub fn is_admin() -> bool {
    let (code, _) = run("net", &["session"]);
    code == 0
}

pub fn list_disks() -> Vec<Disk> {
    let (code, out) = powershell(
        "Get-Disk | Where-Object { $_.BusType -eq 'USB' -or $_.BusType -eq 'Removable' } | \
         ForEach-Object { \"$($_.Number)|$($_.FriendlyName)|$($_.Size)|$($_.SerialNumber)|$($_.BusType)\" }",
    );
    if code != 0 {
        return Vec::new();
    }
    let mut disks = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 3 {
            continue;
        }
        let num = f[0].trim().to_string();
        if num.is_empty() {
            continue;
        }
        let model = f[1].trim().to_string();
        let size: u64 = f[2].trim().parse().unwrap_or(0);
        let serial = f.get(3).unwrap_or(&"").trim().to_string();
        let tran = f.get(4).unwrap_or(&"usb").trim().to_lowercase();
        let mut parts = Vec::new();
        let (pc, pout) = powershell(&format!(
            "Get-Partition -DiskNumber {} -ErrorAction SilentlyContinue | \
             ForEach-Object {{ \"$($_.PartitionNumber)|$($_.DriveLetter)|$($_.Size)\" }}",
            num
        ));
        if pc == 0 {
            for pl in pout.lines() {
                let pf: Vec<&str> = pl.split('|').collect();
                if pf.len() < 3 {
                    continue;
                }
                let letter = pf[1].trim();
                let psize: u64 = pf[2].trim().parse().unwrap_or(0);
                parts.push(Part {
                    path: if letter.is_empty() {
                        i18n::tf(
                            format!("Disque {} partition {}", num, pf[0].trim()),
                            format!("Disk {} partition {}", num, pf[0].trim()),
                        )
                    } else {
                        format!("{}:", letter)
                    },
                    fstype: String::new(),
                    size: psize,
                    mounts: if letter.is_empty() {
                        Vec::new()
                    } else {
                        vec![format!("{}:\\", letter)]
                    },
                });
            }
        }
        disks.push(Disk {
            id: num.clone(),
            name: i18n::tf(
                format!("Disque {} — {}", num, model),
                format!("Disk {} — {}", num, model),
            ),
            model,
            size,
            tran,
            serial,
            parts,
        });
    }
    disks
}

/// Checks that the target disk is still the same (size, serial number).
pub fn check_target(dev: &str, serial: &str, size: u64) -> Result<(), String> {
    if size == 0 && serial.is_empty() {
        return Ok(());
    }
    let disks = list_disks();
    let Some(d) = disks.iter().find(|d| d.id == dev) else {
        return Err(i18n::tf(
            format!("La cible {} n'est plus là. Écriture annulée.", dev),
            format!("Target {} is gone. Write cancelled.", dev),
        ));
    };
    if size != 0 && d.size != size {
        return Err(i18n::tf(
            format!(
                "La taille de {} a changé ({} au lieu de {}). Écriture annulée.",
                dev,
                d.size,
                size
            ),
            format!(
                "The size of {} changed ({} instead of {}). Write cancelled.",
                dev, d.size, size
            ),
        ));
    }
    if !serial.is_empty() && !d.serial.is_empty() && d.serial != serial {
        return Err(i18n::tf(
            format!("Le disque {} a changé (numéro de série différent). Écriture annulée.", dev),
            format!("Disk {} changed (different serial number). Write cancelled.", dev),
        ));
    }
    Ok(())
}

pub fn open_device(dev: &str) -> Result<File, String> {
    let path = format!(r"\\.\PhysicalDrive{}", disk_arg(dev));
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| {
            i18n::tf(
                format!("Ouverture de {} impossible : {}", path, e),
                format!("Cannot open {}: {}", path, e),
            )
        })
}

fn diskpart(script: &str, ctx: &Ctx) -> Result<(), String> {
    let dir = std::env::temp_dir();
    let file = dir.join(format!("bootmyusb-{}.txt", std::process::id()));
    std::fs::write(&file, script).map_err(|e| {
        i18n::tf(
            format!("Écriture du script : {}", e),
            format!("Cannot write the script: {}", e),
        )
    })?;
    let path = file.to_string_lossy().to_string();
    let code = run_stream("diskpart", &["/s", &path], ctx);
    let _ = std::fs::remove_file(&file);
    if code != 0 {
        return Err(i18n::tf(
            format!("diskpart a échoué (code {}).", code),
            format!("diskpart failed (code {}).", code),
        ));
    }
    Ok(())
}

pub fn prepare_target(dev: &str, _image_mode: bool, ctx: &Ctx) -> Result<(), String> {
    ctx.log(i18n::t(
        "Démontage des volumes avec diskpart.",
        "Unmounting the volumes with diskpart.",
    ));
    diskpart(&format!("select disk {}\nclean\n", dev), ctx)
}

pub fn badblocks(_dev: &str, _ctx: &Ctx) -> Result<(), String> {
    Err(i18n::t(
        "Le test des blocs n'est pas disponible sous Windows.",
        "The block test is not available on Windows.",
    )
    .to_string())
}

pub fn format(dev: &str, fs: &str, label: &str, scheme: &str, ctx: &Ctx) -> Result<(), String> {
    let fs_name = match fs {
        "FAT32" => "fat32",
        "exFAT" => "exfat",
        "NTFS" => "ntfs",
        "ext4" => {
            return Err(i18n::t(
                "ext4 n'est pas lisible par Windows.",
                "Windows cannot read ext4.",
            )
            .to_string())
        }
        other => {
            return Err(i18n::tf(
                format!("Système de fichiers inconnu : {}", other),
                format!("Unknown file system: {}", other),
            ))
        }
    };
    let mut script = format!("select disk {}\nclean\n", dev);
    if scheme == "GPT" {
        script.push_str("convert gpt\n");
    } else {
        script.push_str("convert mbr\n");
    }
    script.push_str("create partition primary\n");
    let clean_label: String = label.chars().filter(|c| c.is_alphanumeric() || *c == ' ').take(11).collect();
    if clean_label.is_empty() {
        script.push_str(&format!("format fs={} quick\n", fs_name));
    } else {
        script.push_str(&format!("format fs={} quick label=\"{}\"\n", fs_name, clean_label));
    }
    script.push_str("assign\n");
    diskpart(&script, ctx)?;
    let _ = run("cmd", &["/C", "echo.", ">", "nul"]);
    ctx.log(i18n::tf(
        format!("Disque {} formaté en {}.", dev, fs),
        format!("Disk {} formatted as {}.", dev, fs),
    ));
    Ok(())
}

