//! Linux backend for BootMyUSB.

use crate::{i18n, Disk, Part, Ctx, run, run_stream};
use std::fs::{File, OpenOptions};
use std::path::Path;

/// True when the program runs inside a Flatpak sandbox.
pub fn in_sandbox() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// True when the program runs inside a Flatpak sandbox.
pub fn sandboxed() -> bool {
    in_sandbox()
}

/// No console window to hide on Linux.
pub fn hide_window(_cmd: &mut std::process::Command) {}

/// Commands must run on the host when the program is sandboxed.
pub fn command(prog: &str, args: &[&str]) -> (String, Vec<String>) {
    let mut full: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    if in_sandbox() {
        let mut v = vec!["--host".to_string(), prog.to_string()];
        v.append(&mut full);
        return ("flatpak-spawn".to_string(), v);
    }
    (prog.to_string(), full)
}

fn field<'a>(map: &'a [(String, String)], key: &str) -> String {
    map.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn parse_pairs(line: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let b: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < b.len() {
        // key
        let start = i;
        while i < b.len() && b[i] != '=' {
            i += 1;
        }
        let key: String = b[start..i].iter().collect::<String>().trim().to_string();
        if i >= b.len() {
            break;
        }
        i += 1; // skip '='
        if i < b.len() && b[i] == '"' {
            i += 1;
            let mut val = String::new();
            while i < b.len() {
                if b[i] == '\\' && i + 1 < b.len() {
                    val.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                if b[i] == '"' {
                    i += 1;
                    break;
                }
                val.push(b[i]);
                i += 1;
            }
            out.push((key, val));
        } else {
            let start = i;
            while i < b.len() && b[i] != ' ' {
                i += 1;
            }
            let val: String = b[start..i].iter().collect();
            out.push((key, val));
        }
        while i < b.len() && b[i] == ' ' {
            i += 1;
        }
    }
    out
}

fn lsblk() -> Vec<Vec<(String, String)>> {
    let (code, out) = run(
        "lsblk",
        &[
            "-P",
            "-b",
            "-o",
            "NAME,PATH,SIZE,TYPE,TRAN,RM,MODEL,SERIAL,PKNAME,MOUNTPOINTS",
        ],
    );
    if code != 0 {
        return Vec::new();
    }
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse_pairs)
        .collect()
}

fn system_disk() -> String {
    let (code, out) = run("findmnt", &["-no", "SOURCE", "/"]);
    if code != 0 || out.trim().is_empty() {
        return String::new();
    }
    let src = out.trim().lines().next().unwrap_or("").trim().to_string();
    let (c2, p) = run("lsblk", &["-no", "PKNAME", &src]);
    if c2 == 0 && !p.trim().is_empty() {
        return format!("/dev/{}", p.trim().lines().next().unwrap_or(""));
    }
    src
}

pub fn is_admin() -> bool {
    let (code, out) = run("id", &["-u"]);
    code == 0 && out.trim() == "0"
}

pub fn list_disks() -> Vec<Disk> {
    let rows = lsblk();
    let sys = system_disk();
    let mut disks = Vec::new();
    for r in &rows {
        if field(r, "TYPE") != "disk" {
            continue;
        }
        let path = field(r, "PATH");
        if path.is_empty() || path == sys {
            continue;
        }
        let tran = field(r, "TRAN").to_lowercase();
        let rm = field(r, "RM") == "1";
        if !rm && !matches!(tran.as_str(), "usb" | "mmc" | "sdcard") {
            continue;
        }
        let name = field(r, "NAME");
        let model = field(r, "MODEL").trim().to_string();
        let size: u64 = field(r, "SIZE").parse().unwrap_or(0);
        let mut parts = Vec::new();
        for c in &rows {
            if field(c, "PKNAME") != name || field(c, "TYPE") == "disk" {
                continue;
            }
            let ppath = field(c, "PATH");
            if ppath.is_empty() {
                continue;
            }
            let (bc, ft) = run("blkid", &["-o", "value", "-s", "TYPE", &ppath]);
            let fstype = if bc == 0 {
                ft.trim().lines().next().unwrap_or("").to_string()
            } else {
                String::new()
            };
            let mounts: Vec<String> = field(c, "MOUNTPOINTS")
                .split('\n')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            parts.push(Part {
                path: ppath,
                fstype,
                size: field(c, "SIZE").parse().unwrap_or(0),
                mounts,
            });
        }
        disks.push(Disk {
            id: path.clone(),
            name: if model.is_empty() {
                path.clone()
            } else {
                format!("{} — {}", path, model)
            },
            model,
            size,
            tran,
            serial: field(r, "SERIAL").trim().to_string(),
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
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(dev)
        .map_err(|e| {
            i18n::tf(
                format!("Ouverture de {} impossible : {}", dev, e),
                format!("Cannot open {}: {}", dev, e),
            )
        })
}

struct DiskParts {
    mounts: Vec<String>,
}

fn mounts_of(dev: &str) -> DiskParts {
    let name = Path::new(dev)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut mounts = Vec::new();
    for r in lsblk() {
        // Le disque lui-même (clé sans table de partitions) et ses partitions.
        let own = field(&r, "NAME") == name;
        if own || field(&r, "PKNAME") == name {
            for m in field(&r, "MOUNTPOINTS").split('\n') {
                let m = m.trim();
                if !m.is_empty() && !mounts.contains(&m.to_string()) {
                    mounts.push(m.to_string());
                }
            }
        }
    }
    DiskParts { mounts }
}

pub fn prepare_target(dev: &str, _image_mode: bool, ctx: &Ctx) -> Result<(), String> {
    let info = mounts_of(dev);
    for mp in &info.mounts {
        ctx.log(i18n::tf(
            format!("Démontage de {}", mp),
            format!("Unmounting {}", mp),
        ));
        let (code, out) = run("umount", &["-l", mp]);
        if code != 0 {
            ctx.log(i18n::tf(
                format!("umount {} : {}", mp, out.trim()),
                format!("umount {}: {}", mp, out.trim()),
            ));
        }
    }
    if !info.mounts.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(800));
    }
    ctx.log(i18n::tf(
        format!("Cible prête : {}", dev),
        format!("Target ready: {}", dev),
    ));
    Ok(())
}

pub fn badblocks(dev: &str, ctx: &Ctx) -> Result<(), String> {
    ctx.progress(0.0, i18n::t("Test des blocs en cours", "Testing blocks"));
    let code = run_stream("badblocks", &["-wsv", "-b", "4096", dev], ctx);
    if code != 0 && !ctx.cancelled() {
        return Err(i18n::tf(
            format!("Le test des blocs a échoué (code {}).", code),
            format!("The block test failed (code {}).", code),
        ));
    }
    Ok(())
}

pub fn format(dev: &str, fs: &str, label: &str, scheme: &str, ctx: &Ctx) -> Result<(), String> {
    ctx.progress(0.05, i18n::t("Effacement des signatures", "Erasing signatures"));
    let code = run_stream("wipefs", &["-a", dev], ctx);
    if code != 0 {
        return Err(i18n::t("wipefs a échoué.", "wipefs failed.").to_string());
    }

    ctx.progress(
        0.2,
        i18n::t("Création de la table de partitions", "Writing the partition table"),
    );
    let table = match scheme {
        "GPT" => "gpt",
        _ => "msdos",
    };
    if run_stream("parted", &["-s", dev, "mklabel", table], ctx) != 0 {
        return Err(i18n::tf(
            format!("Création de la table {} échouée.", scheme),
            format!("Cannot create the {} table.", scheme),
        ));
    }
    let _ = run_stream(
        "parted",
        &["-s", "-a", "optimal", dev, "mkpart", "primary", "1MiB", "100%"],
        ctx,
    );
    let _ = run("partprobe", &[dev]);
    std::thread::sleep(std::time::Duration::from_millis(1200));

    let part = if dev.ends_with(|c: char| c.is_ascii_digit()) {
        format!("{}p1", dev)
    } else {
        format!("{}1", dev)
    };
    if !Path::new(&part).exists() {
        return Err(i18n::tf(
            format!("Partition {} introuvable après création.", part),
            format!("Partition {} not found after creation.", part),
        ));
    }

    ctx.progress(
        0.45,
        &i18n::tf(
            format!("Formatage en {}", fs),
            format!("Formatting as {}", fs),
        ),
    );
    let mut cmd: Vec<String> = match fs {
        "FAT32" => vec!["mkfs.vfat".into(), "-F".into(), "32".into()],
        "exFAT" => vec!["mkfs.exfat".into()],
        "NTFS" => vec!["mkfs.ntfs".into(), "-f".into(), "-q".into()],
        "ext4" => vec!["mkfs.ext4".into(), "-F".into(), "-q".into()],
        other => {
            return Err(i18n::tf(
                format!("Système de fichiers non pris en charge : {}", other),
                format!("File system not supported: {}", other),
            ))
        }
    };
    if !label.is_empty() {
        match fs {
            "NTFS" => cmd.extend(["-L".into(), label.chars().take(32).collect()]),
            "ext4" => cmd.extend(["-L".into(), label.chars().take(16).collect()]),
            "FAT32" => cmd.extend(["-n".into(), label.chars().take(11).collect()]),
            _ => cmd.extend(["-n".into(), label.chars().take(15).collect()]),
        }
    }
    cmd.push(part.clone());
    let args: Vec<&str> = cmd.iter().map(|s| s.as_str()).collect();
    if run_stream(&args[0], &args[1..], ctx) != 0 {
        return Err(i18n::tf(
            format!("Formatage {} échoué.", fs),
            format!("Formatting as {} failed.", fs),
        ));
    }
    let _ = run("sync", &[]);
    ctx.log(i18n::tf(
        format!("{} formaté en {} sur {}.", dev, fs, part),
        format!("{} formatted as {} on {}.", dev, fs, part),
    ));
    Ok(())
}

