#![cfg_attr(windows, windows_subsystem = "windows")]

//! BootMyUSB - create bootable USB drives.
//!
//! Derived from Rufus (https://github.com/pbatard/rufus, GPL-3.0).
//! Licence: GPL-3.0-or-later.
//!
//! The graphical window is native (egui). Writing and formatting need root:
//! the window starts a small worker (`--worker`) through pkexec under Linux,
//! or through UAC under Windows. The worker writes its progress to a temp
//! file, so no terminal or browser is needed.

use eframe::egui;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use i18n::{t, tf};

const VERSION: &str = "1.1.0";
const CHUNK: usize = 4 * 1024 * 1024;

mod i18n;

#[cfg(target_os = "linux")]
#[path = "sys/linux.rs"]
mod sys;
#[cfg(windows)]
#[path = "sys/windows.rs"]
mod sys;

// ------------------------------------------------------------------ types

#[derive(Clone)]
pub struct Part {
    pub path: String,
    pub fstype: String,
    pub size: u64,
    pub mounts: Vec<String>,
}

#[derive(Clone)]
pub struct Disk {
    pub id: String,
    pub name: String,
    pub model: String,
    pub size: u64,
    pub tran: String,
    pub serial: String,
    pub parts: Vec<Part>,
}

pub enum Event {
    Log(String),
    Progress(f64, String),
}

enum Sink {
    None,
    File(PathBuf),
    Chan(Sender<Event>),
}

pub struct Ctx {
    sink: Sink,
    cancel: Arc<AtomicBool>,
    cancel_path: Option<PathBuf>,
}

impl Ctx {
    pub fn silent() -> Ctx {
        Ctx {
            sink: Sink::None,
            cancel: Arc::new(AtomicBool::new(false)),
            cancel_path: None,
        }
    }

    pub fn to_file(path: PathBuf, cancel: PathBuf) -> Ctx {
        Ctx {
            sink: Sink::File(path),
            cancel: Arc::new(AtomicBool::new(false)),
            cancel_path: Some(cancel),
        }
    }

    pub fn to_chan(tx: Sender<Event>) -> Ctx {
        Ctx {
            sink: Sink::Chan(tx),
            cancel: Arc::new(AtomicBool::new(false)),
            cancel_path: None,
        }
    }

    pub fn log(&self, msg: impl Into<String>) {
        let line = msg.into();
        match &self.sink {
            Sink::None => {}
            Sink::Chan(tx) => {
                let _ = tx.send(Event::Log(line));
            }
            Sink::File(p) => {
                // The terminal fallback shows the same lines live.
                if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
                    eprintln!("{}", line);
                }
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = writeln!(f, "L\t{}", one_line(&line));
                }
            }
        }
    }

    pub fn progress(&self, frac: f64, msg: &str) {
        let frac = frac.clamp(0.0, 1.0);
        match &self.sink {
            Sink::None => {}
            Sink::Chan(tx) => {
                let _ = tx.send(Event::Progress(frac, msg.to_string()));
            }
            Sink::File(p) => {
                if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
                    eprintln!("{:3.0}% {}", frac * 100.0, msg);
                }
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = writeln!(f, "P\t{:.4}\t{}", frac, one_line(msg));
                }
            }
        }
    }

    pub fn cancelled(&self) -> bool {
        if self.cancel.load(Ordering::Relaxed) {
            return true;
        }
        self.cancel_path
            .as_ref()
            .map(|p| p.exists())
            .unwrap_or(false)
    }
}

fn one_line(s: &str) -> String {
    s.replace('\n', " ").replace('\t', " ")
}

// ------------------------------------------------------------- job spec

#[derive(Clone)]
pub struct JobSpec {
    pub mode: String,
    pub device: String,
    pub image: String,
    pub fs: String,
    pub label: String,
    pub scheme: String,
    pub verify: bool,
    pub badblocks: bool,
    pub events: PathBuf,
    pub cancel: PathBuf,
    /// "fr" or "en": the worker speaks the language of the window.
    pub lang: String,
}

impl JobSpec {
    fn encode(&self) -> String {
        format!(
            "mode\t{}\ndevice\t{}\nimage\t{}\nfs\t{}\nlabel\t{}\nscheme\t{}\nverify\t{}\nbadblocks\t{}\nevents\t{}\ncancel\t{}\nlang\t{}\n",
            self.mode,
            self.device,
            self.image,
            self.fs,
            self.label,
            self.scheme,
            self.verify as u8,
            self.badblocks as u8,
            self.events.display(),
            self.cancel.display(),
            self.lang
        )
    }

    fn decode(text: &str) -> Result<JobSpec, String> {
        let mut map = std::collections::HashMap::new();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('\t') {
                map.insert(k.to_string(), v.to_string());
            }
        }
        let get = |k: &str| map.get(k).cloned().unwrap_or_default();
        if get("device").is_empty() {
            return Err(t("Spécification incomplète : aucun périphérique.", "Incomplete task: no device.").to_string());
        }
        Ok(JobSpec {
            mode: get("mode"),
            device: get("device"),
            image: get("image"),
            fs: if get("fs").is_empty() { "FAT32".into() } else { get("fs") },
            label: get("label"),
            scheme: if get("scheme").is_empty() { "MBR".into() } else { get("scheme") },
            verify: get("verify") == "1",
            badblocks: get("badblocks") == "1",
            events: PathBuf::from(get("events")),
            cancel: PathBuf::from(get("cancel")),
            lang: get("lang"),
        })
    }
}

fn run_job(spec: &JobSpec, ctx: &Ctx) -> Result<(), String> {
    let action = if spec.mode == "image" {
        t("Écriture", "Writing")
    } else {
        t("Formatage", "Formatting")
    };
    ctx.log(tf(
        format!("=== {} sur {} ===", action, spec.device),
        format!("=== {} on {} ===", action, spec.device),
    ));
    sys::prepare_target(&spec.device, spec.mode == "image", ctx)?;
    if spec.badblocks {
        sys::badblocks(&spec.device, ctx)?;
    }
    if spec.mode == "image" {
        write_image(&spec.device, &spec.image, ctx, false)?;
        if spec.verify {
            verify_image(&spec.device, &spec.image, ctx)?;
        }
    } else {
        sys::format(&spec.device, &spec.fs, &spec.label, &spec.scheme, ctx)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- helpers

/// Folder where the window and the helper exchange state. Not /tmp: the
/// helper runs as root and must see the same files.
fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("bootmyusb");
    if std::fs::create_dir_all(&dir).is_ok() {
        dir
    } else {
        std::env::temp_dir()
    }
}

/// Single quotes for a shell command line.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Looks for a program in PATH.
fn which(prog: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(prog).is_file()))
        .unwrap_or(false)
}

pub fn human_size(n: u64) -> String {
    let mut v = n as f64;
    for unit in [
        t("o", "B"),
        t("Kio", "KiB"),
        t("Mio", "MiB"),
        t("Gio", "GiB"),
        t("Tio", "TiB"),
    ] {
        if v < 1024.0 || unit == "TiB" || unit == "Tio" {
            return if unit == "o" || unit == "B" {
                format!("{} {}", n, unit)
            } else {
                format!("{:.1} {}", v, unit)
            };
        }
        v /= 1024.0;
    }
    format!("{} {}", n, t("o", "B"))
}

pub fn run(cmd: &str, args: &[&str]) -> (i32, String) {
    let (prog, full) = sys::command(cmd, args);
    match Command::new(&prog).args(&full).output() {
        Ok(o) => {
            let mut text = String::from_utf8_lossy(&o.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.code().unwrap_or(-1), text)
        }
        Err(e) => (-1, format!("{} : {}", cmd, e)),
    }
}

pub fn run_stream(cmd: &str, args: &[&str], ctx: &Ctx) -> i32 {
    let (prog, full) = sys::command(cmd, args);
    ctx.log(format!("$ {} {}", prog, full.join(" ")));
    let child = Command::new(&prog)
        .args(&full)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            ctx.log(tf(format!("Échec du lancement : {}", e), format!("Cannot start: {}", e)));
            return -1;
        }
    };
    let mut readers: Vec<Box<dyn Read + Send>> = Vec::new();
    if let Some(out) = child.stdout.take() {
        readers.push(Box::new(out));
    }
    if let Some(err) = child.stderr.take() {
        readers.push(Box::new(err));
    }
    let mut handles = Vec::new();
    for r in readers {
        let sink = match &ctx.sink {
            Sink::None => Sink::None,
            Sink::Chan(tx) => Sink::Chan(tx.clone()),
            Sink::File(p) => Sink::File(p.clone()),
        };
        let cancel = ctx.cancel.clone();
        let cancel_path = ctx.cancel_path.clone();
        handles.push(thread::spawn(move || {
            let inner = Ctx {
                sink,
                cancel,
                cancel_path,
            };
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                if !line.trim().is_empty() {
                    inner.log(line);
                }
            }
        }));
    }
    loop {
        if ctx.cancelled() {
            let _ = child.kill();
            ctx.log(t("Processus interrompu.", "Process stopped."));
            break;
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => thread::sleep(std::time::Duration::from_millis(120)),
            Err(_) => break,
        }
    }
    for h in handles {
        let _ = h.join();
    }
    child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1)
}

pub fn open_image(path: &str) -> Result<File, String> {
    File::open(path).map_err(|e| tf(format!("Ouverture de l'image impossible : {}", e), format!("Cannot open the image: {}", e)))
}

pub fn write_image(
    dev_id: &str,
    image_path: &str,
    ctx: &Ctx,
    want_hash: bool,
) -> Result<Option<[u8; 32]>, String> {
    let mut src = open_image(image_path)?;
    let total = src
        .metadata()
        .map_err(|e| tf(format!("Taille de l'image inconnue : {}", e), format!("Unknown image size: {}", e)))?
        .len();
    if total == 0 {
        return Err(t("L'image est vide.", "The image is empty.").to_string());
    }
    let mut dst = sys::open_device(dev_id)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut done: u64 = 0;
    ctx.progress(0.0, t("Écriture de l'image", "Writing the image"));
    loop {
        if ctx.cancelled() {
            return Err(t("Annulé.", "Cancelled.").to_string());
        }
        let n = src
            .read(&mut buf)
            .map_err(|e| tf(format!("Lecture de l'image impossible : {}", e), format!("Cannot read the image: {}", e)))?;
        if n == 0 {
            break;
        }
        if want_hash {
            hasher.update(&buf[..n]);
        }
        dst.write_all(&buf[..n])
            .map_err(|e| tf(format!("Écriture sur le disque impossible : {}", e), format!("Cannot write to the disk: {}", e)))?;
        done += n as u64;
        ctx.progress(
            done as f64 / total as f64,
            &tf(
                format!(
                    "Écriture {} / {}",
                    human_size(done.min(total)),
                    human_size(total)
                ),
                format!(
                    "Written {} / {}",
                    human_size(done.min(total)),
                    human_size(total)
                ),
            ),
        );
    }
    dst.flush().ok();
    dst.sync_all()
        .map_err(|e| tf(format!("Synchronisation impossible : {}", e), format!("Cannot flush the disk: {}", e)))?;
    drop(dst);
    ctx.log(tf(
        format!("Image écrite : {} octets sur {}.", done, dev_id),
        format!("Image written: {} bytes to {}.", done, dev_id),
    ));
    Ok(if want_hash { Some(hasher.finish()) } else { None })
}

pub fn verify_image(dev_id: &str, image_path: &str, ctx: &Ctx) -> Result<(), String> {
    let len = std::fs::metadata(image_path)
        .map_err(|e| tf(format!("Image introuvable : {}", e), format!("Image not found: {}", e)))?
        .len();
    let mut src = open_image(image_path)?;
    let mut dst = sys::open_device(dev_id)?;
    dst.seek(SeekFrom::Start(0)).ok();
    let mut hs = Sha256::new();
    let mut hd = Sha256::new();
    let mut a = vec![0u8; CHUNK];
    let mut b = vec![0u8; CHUNK];
    let mut done: u64 = 0;
    ctx.progress(0.0, t("Vérification", "Checking"));
    while done < len {
        if ctx.cancelled() {
            return Err(t("Annulé.", "Cancelled.").to_string());
        }
        let n = src.read(&mut a).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        dst.read_exact(&mut b[..n])
            .map_err(|e| tf(format!("Lecture du disque impossible : {}", e), format!("Cannot read the disk: {}", e)))?;
        hs.update(&a[..n]);
        hd.update(&b[..n]);
        done += n as u64;
        ctx.progress(
            done as f64 / len as f64,
            &tf(
                format!("Vérification {} / {}", human_size(done), human_size(len)),
                format!("Checked {} / {}", human_size(done), human_size(len)),
            ),
        );
    }
    let (x, y) = (hs.hex(), hd.hex());
    ctx.log(tf(format!("Empreinte image : {}", x), format!("Image checksum: {}", x)));
    ctx.log(tf(format!("Empreinte disque : {}", y), format!("Disk checksum: {}", y)));
    if x != y {
        return Err(t(
            "Vérification échouée : les empreintes diffèrent.",
            "Check failed: the checksums differ.",
        )
        .to_string());
    }
    ctx.log(t("Vérification réussie.", "Check passed."));
    Ok(())
}

pub fn hash_file(path: &str, ctx: &Ctx) -> Result<String, String> {
    let mut f = open_image(path)?;
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut done = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        if total > 0 {
            ctx.progress(
                done as f64 / total as f64,
                t("Calcul de l'empreinte", "Computing the checksum"),
            );
        }
    }
    Ok(h.hex())
}

// ------------------------------------------------------------ SHA-256

pub struct Sha256 {
    state: [u32; 8],
    buf: Vec<u8>,
    len: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
    0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
    0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
    0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
    0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

impl Sha256 {
    pub fn new() -> Sha256 {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                0x1f83d9ab, 0x5be0cd19,
            ],
            buf: Vec::with_capacity(64),
            len: 0,
        }
    }

    fn block(&mut self, block: &[u8]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut h = self.state;
        for i in 0..64 {
            let s1 = h[4].rotate_right(6) ^ h[4].rotate_right(11) ^ h[4].rotate_right(25);
            let ch = (h[4] & h[5]) ^ (!h[4] & h[6]);
            let t1 = h[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = h[0].rotate_right(2) ^ h[0].rotate_right(13) ^ h[0].rotate_right(22);
            let maj = (h[0] & h[1]) ^ (h[0] & h[2]) ^ (h[1] & h[2]);
            let t2 = s0.wrapping_add(maj);
            h[7] = h[6];
            h[6] = h[5];
            h[5] = h[4];
            h[4] = h[3].wrapping_add(t1);
            h[3] = h[2];
            h[2] = h[1];
            h[1] = h[0];
            h[0] = t1.wrapping_add(t2);
        }
        for i in 0..8 {
            self.state[i] = self.state[i].wrapping_add(h[i]);
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);
        if !self.buf.is_empty() {
            let need = 64 - self.buf.len();
            let take = need.min(data.len());
            self.buf.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buf.len() == 64 {
                let block: Vec<u8> = self.buf.clone();
                self.block(&block);
                self.buf.clear();
            }
        }
        while data.len() >= 64 {
            let (blk, rest) = data.split_at(64);
            let copy = blk.to_vec();
            self.block(&copy);
            data = rest;
        }
        self.buf.extend_from_slice(data);
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.len.wrapping_mul(8);
        let mut tail = std::mem::take(&mut self.buf);
        tail.push(0x80);
        while tail.len() % 64 != 56 {
            tail.push(0);
        }
        tail.extend_from_slice(&bits.to_be_bytes());
        for chunk in tail.chunks(64) {
            let mut b = [0u8; 64];
            b[..chunk.len()].copy_from_slice(chunk);
            self.block(&b);
        }
        let mut out = [0u8; 32];
        for (i, v) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }

    pub fn hex(self) -> String {
        self.finish().iter().map(|b| format!("{:02x}", b)).collect()
    }
}

// ------------------------------------------------------------------- GUI

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Image,
    Format,
}

struct Picker {
    path: PathBuf,
    dirs: Vec<(String, PathBuf)>,
    files: Vec<(String, PathBuf, u64)>,
}

impl Picker {
    fn new(path: PathBuf) -> Picker {
        let mut p = Picker {
            path: path.clone(),
            dirs: Vec::new(),
            files: Vec::new(),
        };
        p.reload();
        p
    }

    fn reload(&mut self) {
        self.dirs.clear();
        self.files.clear();
        if let Ok(rd) = std::fs::read_dir(&self.path) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let p = e.path();
                if p.is_dir() {
                    self.dirs.push((name, p));
                } else {
                    let low = name.to_lowercase();
                    if low.ends_with(".iso")
                        || low.ends_with(".img")
                        || low.ends_with(".raw")
                        || low.ends_with(".vhd")
                        || low.ends_with(".dd")
                    {
                        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                        self.files.push((name, p, size));
                    }
                }
            }
        }
        self.dirs.sort_by_key(|a| a.0.to_lowercase());
        self.files.sort_by_key(|a| a.0.to_lowercase());
    }

    fn go(&mut self, p: PathBuf) {
        self.path = p;
        self.reload();
    }
}

struct App {
    disks: Vec<Disk>,
    sel: usize,
    mode: Mode,
    image: String,
    fs_idx: usize,
    label: String,
    scheme_idx: usize,
    verify: bool,
    badblocks: bool,
    confirm: bool,
    log: Vec<String>,
    progress: f32,
    message: String,
    running: bool,
    dir: PathBuf,
    events: PathBuf,
    cancel: PathBuf,
    helper: PathBuf,
    read_pos: u64,
    started: Instant,
    last_event: Instant,
    local: bool,
    helper_ready: bool,
    helper_spawned: bool,
    admin: bool,
    sandbox: bool,
    picker: Option<Picker>,
    asking: bool,
    scanning: bool,
    scan_rx: Option<Receiver<Vec<Disk>>>,
    shot: Option<PathBuf>,
    shot_requested: bool,
    frames: u32,
}

const FS_CHOICES: [&str; 4] = ["FAT32", "exFAT", "NTFS", "ext4"];
const SCHEMES: [&str; 2] = ["MBR", "GPT"];

impl App {
    fn new(shot: Option<PathBuf>) -> App {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dir = state_dir();
        let mut app = App {
            disks: Vec::new(),
            sel: 0,
            mode: Mode::Image,
            image: String::new(),
            fs_idx: 0,
            label: String::new(),
            scheme_idx: 0,
            verify: false,
            badblocks: false,
            confirm: false,
            log: vec![
                t("BootMyUSB prêt.", "BootMyUSB ready.").to_string(),
                tf(
                    format!("Fichiers d'état : {}", dir.display()),
                    format!("State files: {}", dir.display()),
                ),
            ],
            progress: 0.0,
            message: t("Prêt", "Ready").to_string(),
            running: false,
            events: dir.join(format!("q-{}-events.log", stamp)),
            cancel: dir.join(format!("q-{}-cancel", stamp)),
            helper: dir.join("helper.pid"),
            read_pos: 0,
            started: Instant::now(),
            last_event: Instant::now(),
            local: false,
            helper_ready: false,
            helper_spawned: false,
            admin: sys::is_admin(),
            dir,
            sandbox: sys::sandboxed(),
            picker: None,
            asking: false,
            scanning: true,
            scan_rx: None,
            shot,
            shot_requested: false,
            frames: 0,
        };
        app.scan();
        app
    }

    fn scan(&mut self) {
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _ = tx.send(sys::list_disks());
        });
        self.scan_rx = Some(rx);
        self.scanning = true;
    }

    fn poll_scan(&mut self) {
        if let Some(rx) = &self.scan_rx {
            if let Ok(disks) = rx.try_recv() {
                let keep = self.disks.get(self.sel).map(|d| d.id.clone());
                self.disks = disks;
                self.sel = keep
                    .and_then(|id| self.disks.iter().position(|d| d.id == id))
                    .unwrap_or(0);
                self.scan_rx = None;
                self.scanning = false;
                self.log
                    .push(tf(
                        format!("Détection : {} périphérique(s).", self.disks.len()),
                        format!("Found {} device(s).", self.disks.len()),
                    ));
            }
        }
    }

    fn current(&self) -> Option<&Disk> {
        self.disks.get(self.sel)
    }

    fn prepare_files(&mut self, spec: &JobSpec) -> Result<PathBuf, String> {
        let spec_path = self.events.with_extension("spec");
        let _ = std::fs::remove_file(&self.cancel);
        let _ = std::fs::remove_file(&self.events);
        let _ = std::fs::remove_file(self.events.with_extension("lock"));
        std::fs::write(&self.events, b"").map_err(|e| e.to_string())?;
        // Write the task in one go, so the helper never reads half a file.
        let tmp = spec_path.with_extension("tmp");
        std::fs::write(&tmp, spec.encode())
            .map_err(|e| tf(format!("Impossible d'écrire la tâche : {}", e), format!("Cannot write the task: {}", e)))?;
        std::fs::rename(&tmp, &spec_path)
            .map_err(|e| tf(format!("Impossible d'écrire la tâche : {}", e), format!("Cannot write the task: {}", e)))?;
        self.read_pos = 0;
        self.started = Instant::now();
        self.last_event = Instant::now();
        Ok(spec_path)
    }

    /// Runs the worker inside this process. Used when the program is root.
    fn spawn_local(&mut self, spec_path: &Path) -> Result<(), String> {
        let path = spec_path.to_string_lossy().to_string();
        thread::spawn(move || {
            worker_main(&path);
        });
        self.local = true;
        self.message = t("Démarrage…", "Starting…").to_string();
        Ok(())
    }

    /// Asks for the password once, then keeps a root helper alive.
    fn spawn_helper(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = self.dir.display().to_string();
        #[cfg(target_os = "linux")]
        {
            // setsid: the helper survives when the terminal is closed.
            let detach = if which("setsid") { "setsid " } else { "" };
            let cmdline = format!(
                "sudo {}{} --helper '{}'; echo '{}'; read -r",
                detach,
                quote(&exe.display().to_string()),
                quote(&dir),
                t(
                    "Assistant pret. Tu peux fermer cette fenetre. ",
                    "Helper ready. You can close this window. "
                )
            );
            let terminals: [(&str, &str); 4] = [
                ("ptyxis", "--"),
                ("gnome-terminal", "--"),
                ("x-terminal-emulator", "-e"),
                ("konsole", "-e"),
            ];
            for (prog, sep) in terminals {
                if !which(prog) {
                    continue;
                }
                if Command::new(prog)
                    .arg(sep)
                    .arg("bash")
                    .arg("-lc")
                    .arg(&cmdline)
                    .spawn()
                    .is_ok()
                {
                    self.helper_spawned = true;
                    self.last_event = Instant::now();
                    self.message = t(
                        "Mot de passe demandé dans le terminal",
                        "Password asked in the terminal",
                    )
                    .to_string();
                    self.log.push(
                        tf(
                            "Terminal ouvert : tape ton mot de passe une seule fois.",
                            "Terminal opened: type your password once.",
                        ),
                    );
                    return Ok(());
                }
            }
            Err(t(
                "Aucun terminal trouvé pour la demande de mot de passe.",
                "No terminal found for the password request.",
            )
            .to_string())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let quoted = |s: &str| s.replace('\'', "''");
            Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "Start-Process -FilePath '{}' -ArgumentList '--helper','{}' -Verb RunAs",
                        quoted(&exe.display().to_string()),
                        quoted(&dir)
                    ),
                ])
                .spawn()
                .map_err(|e| e.to_string())?;
            self.helper_spawned = true;
            Ok(())
        }
    }

    fn helper_alive(&self) -> bool {
        self.helper.exists()
    }

    /// Follows the helper state: ready, gone, or never started.
    fn refresh_helper(&mut self) {
        if self.admin {
            return;
        }
        let alive = self.helper_alive();
        if alive && !self.helper_ready {
            self.helper_ready = true;
            self.log
                .push(t("Assistant administrateur prêt.", "Admin helper ready.").to_string());
            if !self.running {
                self.message = t("Prêt", "Ready").to_string();
            }
        } else if !alive && self.helper_ready && !self.running {
            self.helper_ready = false;
            self.helper_spawned = false;
            self.log
                .push(t("Assistant administrateur arrêté.", "Admin helper stopped.").to_string());
        } else if !alive
            && !self.helper_ready
            && self.helper_spawned
            && self.last_event.elapsed().as_secs() > 20
        {
            // The terminal was closed without a password.
            self.helper_spawned = false;
            self.log.push(
                tf(
                    "Pas d'assistant : clique sur « Donner les droits » quand tu veux.",
                    "No helper: click on « Grant rights » when you want.",
                ),
            );
        }
    }

    fn poll_job(&mut self) {
        self.refresh_helper();
        if !self.running {
            return;
        }
        let mut got = false;
        if let Ok(mut f) = File::open(&self.events) {
            if f.seek(SeekFrom::Start(self.read_pos)).is_ok() {
                let mut text = String::new();
                if f.read_to_string(&mut text).is_ok() && !text.is_empty() {
                    got = true;
                    self.read_pos += text.len() as u64;
                    for line in text.lines() {
                        self.apply_event(line);
                    }
                }
            }
        }
        if got {
            self.last_event = Instant::now();
        }
        if !self.running {
            return;
        }
        if self.read_pos == 0 && !self.local {
            let secs = self.started.elapsed().as_secs();
            self.message = if secs < 40 {
                t("En attente de l'assistant…", "Waiting for the helper…").to_string()
            } else {
                t(
                    "L'assistant ne répond pas. Ferme et relance BootMyUSB.",
                    "The helper does not answer. Close BootMyUSB and open it again.",
                )
                .to_string()
            };
            return;
        }
        if self.last_event.elapsed().as_secs() > 20 && self.read_pos > 0 {
            self.message = t(
                "Écriture en cours (plus de nouvelles de l'assistant).",
                "Writing (no more news from the helper).",
            )
            .to_string();
        }
    }

    fn apply_event(&mut self, line: &str) {
        let mut it = line.splitn(3, '\t');
        match it.next() {
            Some("L") => {
                if let Some(msg) = it.next() {
                    self.log.push(msg.to_string());
                }
            }
            Some("P") => {
                if let Some(v) = it.next() {
                    self.progress = v.parse().unwrap_or(self.progress);
                    if let Some(m) = it.next() {
                        self.message = m.to_string();
                    }
                }
            }
            Some("D") => {
                let flag = it.next().unwrap_or("");
                let msg = it.next().unwrap_or("");
                if flag == "ok" {
                    self.progress = 1.0;
                    self.message = t("Terminé", "Done").to_string();
                } else {
                    self.message = tf(format!("Échec : {}", msg), format!("Failed: {}", msg));
                }
                self.running = false;
                self.scan();
            }
            _ => {}
        }
    }

    fn start(&mut self) {
        let Some(disk) = self.current() else {
            self.message = t("Aucune clé USB détectée.", "No USB drive found.").to_string();
            return;
        };
        if self.mode == Mode::Image && self.image.is_empty() {
            self.message = t("Choisis une image.", "Choose an image.").to_string();
            return;
        }
        let spec = JobSpec {
            mode: if self.mode == Mode::Image { "image".into() } else { "format".into() },
            device: disk.id.clone(),
            image: self.image.clone(),
            fs: FS_CHOICES[self.fs_idx].to_string(),
            label: self.label.trim().to_string(),
            scheme: SCHEMES[self.scheme_idx].to_string(),
            verify: self.verify,
            badblocks: self.badblocks,
            events: self.events.clone(),
            cancel: self.cancel.clone(),
            lang: i18n::code().to_string(),
        };
        self.log.clear();
        self.progress = 0.0;
        self.running = true;
        self.local = self.admin;
        let result = self.prepare_files(&spec).and_then(|path| {
            if self.admin {
                self.spawn_local(&path)
            } else if self.helper_alive() {
                self.message = t("Tâche envoyée à l'assistant", "Task sent to the helper").to_string();
                self.log
                    .push(t("Tâche envoyée à l'assistant administrateur.", "Task sent to the admin helper.").to_string());
                Ok(())
            } else {
                Err(t(
                    "Droits administrateur absents. Clique sur « Donner les droits ».",
                    "No admin rights. Click on « Grant rights ».",
                )
                .to_string())
            }
        });
        match result {
            Ok(()) => {}
            Err(e) => {
                self.running = false;
                self.message = e.clone();
                self.log.push(e);
            }
        }
    }

    fn cancel_job(&mut self) {
        if self.cancel.exists() {
            self.running = false;
            self.message = t("Annulé.", "Cancelled.").to_string();
            return;
        }
        let _ = std::fs::write(&self.cancel, b"1");
        self.message = t("Annulation demandée…", "Cancel requested…").to_string();
        self.log
                        .push(
            t(
                "Annulation demandée. L'assistant s'arrête au prochain bloc.",
                "Cancel requested. The helper stops after the current block.",
            )
            .to_string(),
        );
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // The helper must not keep writing after the window is gone.
        if self.helper_spawned || self.helper_alive() {
            let _ = std::fs::write(self.dir.join("helper-stop"), b"1");
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frames += 1;
        self.poll_scan();
        self.poll_job();
        // Ask for the password once, at launch.
        if !self.admin
            && !self.sandbox
            && self.shot.is_none()
            && !self.helper_spawned
            && !self.helper_alive()
        {
            let _ = self.spawn_helper();
        }
        if self.running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }

        // Screenshot mode, used for checked screenshots.
        if let Some(path) = self.shot.clone() {
            if self.frames > 3 && !self.shot_requested {
                self.shot_requested = true;
                let ctx = ui.ctx().clone();
                ui.ctx().request_screenshot(move |img| {
                    let (w, h) = (img.resolution()[0], img.resolution()[1]);
                    let mut out = format!("P6\n{} {}\n255\n", w, h).into_bytes();
                    for px in img.pixels() {
                        out.push(px.r());
                        out.push(px.g());
                        out.push(px.b());
                    }
                    let _ = std::fs::write(&path, out);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                });
            }
        }

        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.heading(egui::RichText::new("BootMyUSB").strong());
            ui.add_space(2.0);
            if self.sandbox {
                ui.label(
                    egui::RichText::new(t(
                        "Version Flatpak : la détection, les empreintes et le choix d'image marchent. \
                         Pour écrire sur une clé, utilise la version .deb, .rpm ou AppImage.",
                        "Flatpak build: detection, checksums and image choice work. \
                         To write a drive, use the .deb, .rpm or AppImage version.",
                    ))
                    .color(egui::Color32::from_rgb(220, 170, 80)),
                );
            }
            let badge = if self.admin {
                egui::RichText::new(t("administrateur", "administrator")).color(egui::Color32::from_rgb(85, 200, 130))
            } else if self.helper_ready {
                egui::RichText::new(t("administrateur (assistant prêt)", "administrator (helper ready)"))
                    .color(egui::Color32::from_rgb(85, 200, 130))
            } else {
                egui::RichText::new(t(
                    "droits administrateur demandés au lancement",
                    "admin rights requested at launch",
                ))
                    .color(egui::Color32::from_rgb(220, 170, 80))
            };
            ui.label(badge);
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                self.ui_device(ui);
                ui.add_space(8.0);
                self.ui_mode(ui);
                ui.add_space(8.0);
                self.ui_options(ui);
                ui.add_space(8.0);
                self.ui_run(ui);
                ui.add_space(8.0);
                self.ui_log(ui);
            });
        });

        self.ui_picker(ui.ctx());
        self.ui_confirm(ui.ctx());
    }
}

impl App {
    fn ui_device(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(t("PÉRIPHÉRIQUE", "DEVICE")).small().strong());
            ui.horizontal(|ui| {
                let text = self
                    .current()
                    .map(|d| format!("{} — {}", d.name, human_size(d.size)))
                    .unwrap_or_else(|| {
                        if self.scanning {
                            t("Recherche…", "Scanning…").to_string()
                        } else {
                            t("Aucun périphérique amovible", "No removable device").to_string()
                        }
                    });
                egui::ComboBox::from_id_salt("device")
                    .width(ui.available_width() - 110.0)
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        for (i, d) in self.disks.clone().iter().enumerate() {
                            ui.selectable_value(
                                &mut self.sel,
                                i,
                                format!("{} — {} ({})", d.id, d.model, human_size(d.size)),
                            );
                        }
                    });
                if ui.button(t("Actualiser", "Refresh")).clicked() {
                    self.scan();
                }
            });
            if let Some(d) = self.current() {
                let mut text = format!("{} · {} · {}", d.model, human_size(d.size), d.id);
                if !d.serial.is_empty() {
                    text.push_str(&tf(format!(" · n° {}", d.serial), format!(" · serial {}", d.serial)));
                }
                if !d.parts.is_empty() {
                    let parts: Vec<String> = d
                        .parts
                        .iter()
                        .map(|p| {
                            let mut s = p.path.clone();
                            if !p.fstype.is_empty() {
                                s.push_str(&format!(" ({})", p.fstype));
                            }
                            if !p.mounts.is_empty() {
                                s.push_str(&format!(" sur {}", p.mounts.join(", ")));
                            }
                            s
                        })
                        .collect();
                    text.push_str("\n");
                    text.push_str(&parts.join(" | "));
                }
                ui.label(egui::RichText::new(text).small().weak());
            }
        });
    }

    fn ui_mode(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new("MODE").small().strong());
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut self.mode,
                    Mode::Image,
                    t("Écrire une image ISO / IMG", "Write an ISO / IMG image"),
                );
                ui.radio_value(
                    &mut self.mode,
                    Mode::Format,
                    t("Formater seulement", "Format only"),
                );
            });
            let image_mode = self.mode == Mode::Image;
            ui.add_enabled_ui(image_mode, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(t("Choisir un fichier…", "Choose a file…")).clicked() {
                        let start = std::env::var("HOME")
                            .map(PathBuf::from)
                            .unwrap_or_else(|_| PathBuf::from("/"));
                        self.picker = Some(Picker::new(start));
                    }
                    let shown = if self.image.is_empty() {
                        t("Aucune image", "No image").to_string()
                    } else {
                        Path::new(&self.image)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| self.image.clone())
                    };
                    ui.label(egui::RichText::new(shown).weak());
                });
            });
            ui.add_enabled_ui(!image_mode, |ui| {
                egui::Grid::new("fmt").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label(t("Système de fichiers", "File system"));
                    egui::ComboBox::from_id_salt("fs")
                        .selected_text(FS_CHOICES[self.fs_idx])
                        .show_ui(ui, |ui| {
                            for (i, f) in FS_CHOICES.iter().enumerate() {
                                ui.selectable_value(&mut self.fs_idx, i, *f);
                            }
                        });
                    ui.end_row();
                    ui.label(t("Nom du volume", "Volume name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.label)
                            .hint_text(t("facultatif", "optional"))
                            .desired_width(200.0),
                    );
                    ui.end_row();
                    ui.label(t("Table de partitions", "Partition table"));
                    egui::ComboBox::from_id_salt("scheme")
                        .selected_text(SCHEMES[self.scheme_idx])
                        .show_ui(ui, |ui| {
                            for (i, s) in SCHEMES.iter().enumerate() {
                                ui.selectable_value(&mut self.scheme_idx, i, *s);
                            }
                        });
                    ui.end_row();
                });
            });
        });
    }

    fn ui_options(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(t("OPTIONS", "OPTIONS")).small().strong());
            ui.checkbox(
                &mut self.verify,
                t(
                    "Vérifier après écriture (SHA-256)",
                    "Verify after writing (SHA-256)",
                ),
            );
            #[cfg(target_os = "linux")]
            ui.checkbox(
                &mut self.badblocks,
                t("Tester les blocs (destructif)", "Test blocks (destructive)"),
            );
        });
    }

    fn ui_run(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.checkbox(
                &mut self.confirm,
                t(
                    "Je comprends que toutes les données de la clé seront effacées",
                    "I understand that all data on the drive will be erased",
                ),
            );
            ui.horizontal(|ui| {
                let can_start = !self.running
                    && !self.sandbox
                    && self.confirm
                    && self.current().is_some();
                if ui
                    .add_enabled(can_start, egui::Button::new(t("Démarrer", "Start")))
                    .clicked()
                {
                    self.asking = true;
                }
                if ui.add_enabled(self.running, egui::Button::new(t("Annuler", "Cancel"))).clicked() {
                    self.cancel_job();
                }
                if !self.admin && !self.helper_ready && ui.button(t("Donner les droits", "Grant rights")).clicked() {
                    self.helper_spawned = false;
                    if let Err(e) = self.spawn_helper() {
                        self.message = e.clone();
                        self.log.push(e);
                    }
                }
                ui.add(
                    egui::ProgressBar::new(self.progress)
                        .desired_width(ui.available_width())
                        .text(&self.message),
                );
            });
        });
    }

    fn ui_log(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(t("JOURNAL", "LOG")).small().strong());
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(200.0)
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        });
    }

    fn ui_picker(&mut self, ctx: &egui::Context) {
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        let mut close = false;
        let mut chosen: Option<String> = None;
        let mut goto: Option<PathBuf> = None;
        egui::Window::new(t("Choisir une image", "Choose an image"))
            .collapsible(false)
            .resizable(true)
            .default_size([640.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(t("⬆ Dossier parent", "⬆ Parent folder")).clicked() {
                        goto = picker.path.parent().map(|p| p.to_path_buf());
                    }
                    ui.label(
                        egui::RichText::new(picker.path.display().to_string())
                            .small()
                            .weak(),
                    );
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    for (name, path) in &picker.dirs {
                        if ui.button(format!("📁 {}", name)).clicked() {
                            goto = Some(path.clone());
                        }
                    }
                    for (name, path, size) in &picker.files {
                        if ui
                            .button(format!("💿 {}  ({})", name, human_size(*size)))
                            .clicked()
                        {
                            chosen = Some(path.display().to_string());
                        }
                    }
                });
                ui.separator();
                if ui.button(t("Fermer", "Close")).clicked() {
                    close = true;
                }
            });
        if let Some(p) = goto {
            if let Some(pk) = self.picker.as_mut() {
                pk.go(p);
            }
        }
        if let Some(p) = chosen {
            self.image = p;
            self.picker = None;
        } else if close {
            self.picker = None;
        }
    }

    fn ui_confirm(&mut self, ctx: &egui::Context) {
        if !self.asking {
            return;
        }
        let detail = match self.current() {
            Some(d) => format!(
                "{} ({}, {})\nAll data on this drive will be lost.",
                d.id,
                d.model,
                human_size(d.size)
            ),
            None => String::new(),
        };
        let mut go = false;
        let mut stop = false;
        egui::Window::new(t("Confirmer", "Confirm"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(t("Effacer cette clé ?", "Erase this drive?")).strong());
                ui.label(detail);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(t(
                        "L'écriture se fait avec l'assistant administrateur.",
                        "The write runs with the admin helper.",
                    ))
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(t("Annuler", "Cancel")).clicked() {
                        stop = true;
                    }
                    if ui
                        .add(egui::Button::new(egui::RichText::new(t("Effacer", "Erase")).strong()))
                        .clicked()
                    {
                        go = true;
                    }
                });
            });
        if go {
            self.asking = false;
            self.start();
        } else if stop {
            self.asking = false;
        }
    }
}

// ------------------------------------------------------------------ main

fn worker_main(spec_path: &str) -> i32 {
    let text = match std::fs::read_to_string(spec_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}", tf(format!("Tâche illisible : {}", e), format!("Cannot read the task: {}", e)));
            return 2;
        }
    };
    let spec = match JobSpec::decode(&text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{}", e);
            return 2;
        }
    };
    i18n::set(if spec.lang == "fr" {
        i18n::Lang::Fr
    } else {
        i18n::Lang::En
    });
    let ctx = Ctx::to_file(spec.events.clone(), spec.cancel.clone());
    // One writer at a time: a second helper stops at once.
    let lock = spec.events.with_extension("lock");
    if std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)
        .is_err()
    {
        ctx.log(t(
            "Une autre écriture est déjà en cours. Arrêt.",
            "Another write is already running. Stopping.",
        ));
        return 3;
    }
    let result = run_job(&spec, &ctx);
    let _ = std::fs::remove_file(&lock);
    let (flag, msg) = match &result {
        Ok(()) => ("ok", String::new()),
        Err(e) => ("err", e.clone()),
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&spec.events)
    {
        let _ = writeln!(f, "D\t{}\t{}", flag, one_line(&msg));
    }
    if result.is_ok() {
        0
    } else {
        1
    }
}

/// Root helper: waits for tasks written by the window, runs them, exits on
/// request or after 15 minutes without work.
fn helper_main(dir: &str) -> i32 {
    let dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&dir);
    let pid = dir.join("helper.pid");
    let _ = std::fs::remove_file(dir.join("helper-stop"));
    if std::fs::write(&pid, std::process::id().to_string()).is_err() {
        eprintln!("{}", tf(format!("Impossible d'écrire {}", pid.display()), format!("Cannot write {}", pid.display())));
        return 2;
    }
    let mut last_work = Instant::now();
    loop {
        if dir.join("helper-stop").exists() {
            break;
        }
        let mut jobs: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                let name = match path.file_name() {
                    Some(n) => n.to_string_lossy().to_string(),
                    None => continue,
                };
                if name.starts_with('q') && name.ends_with(".spec") {
                    jobs.push(path);
                }
            }
        }
        jobs.sort();
        if jobs.is_empty() {
            if last_work.elapsed().as_secs() > 900 {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(300));
            continue;
        }
        for job in jobs {
            worker_main(&job.to_string_lossy());
            let _ = std::fs::remove_file(&job);
            last_work = Instant::now();
        }
    }
    let _ = std::fs::remove_file(&pid);
    0
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if let Some(i) = args.iter().position(|a| a == "--helper") {
        let dir = args.get(i + 1).cloned().unwrap_or_default();
        std::process::exit(helper_main(&dir));
    }

    if let Some(i) = args.iter().position(|a| a == "--worker") {
        let path = args.get(i + 1).cloned().unwrap_or_default();
        std::process::exit(worker_main(&path));
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("BootMyUSB {}", VERSION);
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "{}",
            tf(
                format!("BootMyUSB {} - crée des clés USB amorçables.", VERSION),
                format!("BootMyUSB {} - create bootable USB drives.", VERSION),
            )
        );
        println!(
            "{}",
            t(
                "Usage : bootmyusb [--screenshot fichier.ppm]",
                "Usage: bootmyusb [--screenshot file.ppm]",
            )
        );
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--hash") {
        if let Some(path) = args.get(i + 1) {
            let ctx = Ctx::silent();
            match hash_file(path, &ctx) {
                Ok(h) => println!("{}", h),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
    }

    let shot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 660.0])
            .with_min_inner_size([720.0, 560.0])
            .with_title("BootMyUSB"),
        ..Default::default()
    };

    let shot_done = shot.clone();
    eframe::run_native(
        "BootMyUSB",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            cc.egui_ctx
                .all_styles_mut(|style| style.spacing.item_spacing = egui::vec2(8.0, 6.0));
            let _ = &shot_done;
            Ok(Box::new(App::new(shot.clone())))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            h.hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let h = Sha256::new();
        assert_eq!(
            h.hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut h = Sha256::new();
        h.update(&vec![b'a'; 1000]);
        assert_eq!(h.hex().len(), 64);
    }

    #[test]
    fn sizes() {
        assert_eq!(human_size(0), format!("0 {}", t("o", "B")));
        assert_eq!(human_size(1023), format!("1023 {}", t("o", "B")));
        assert_eq!(human_size(1024), format!("1.0 {}", t("Kio", "KiB")));
        assert_eq!(human_size(16 * 1024 * 1024 * 1024), format!("16.0 {}", t("Gio", "GiB")));
    }

    #[test]
    fn spec_round_trip() {
        let spec = JobSpec {
            mode: "image".into(),
            device: "/dev/sdz".into(),
            image: "/tmp/a.iso".into(),
            fs: "exFAT".into(),
            label: "TEST".into(),
            scheme: "GPT".into(),
            verify: true,
            badblocks: false,
            events: PathBuf::from("/tmp/e.log"),
            cancel: PathBuf::from("/tmp/c"),
            lang: "fr".into(),
        };
        let back = JobSpec::decode(&spec.encode()).unwrap();
        assert_eq!(back.device, spec.device);
        assert_eq!(back.fs, spec.fs);
        assert_eq!(back.lang, spec.lang);
        assert!(back.verify);
        assert!(!back.badblocks);
        assert_eq!(back.events, spec.events);
    }

    #[test]
    fn write_and_verify_round_trip() {
        use std::fs::OpenOptions;
        let image = std::env::temp_dir().join("bootmyusb-t.img");
        let device = std::env::temp_dir().join("bootmyusb-t.disk");
        std::fs::write(&image, vec![7u8; 1024 * 1024]).unwrap();
        let f = File::create(&device).unwrap();
        f.set_len(3 * 1024 * 1024).unwrap();
        drop(f);
        let c = Ctx::silent();
        let (ip, dp) = (
            image.to_string_lossy().to_string(),
            device.to_string_lossy().to_string(),
        );
        let h = write_image(&dp, &ip, &c, true).unwrap().unwrap();
        let mut check = Sha256::new();
        check.update(&vec![7u8; 1024 * 1024]);
        assert_eq!(h, check.finish());
        verify_image(&dp, &ip, &c).unwrap();

        let mut f = OpenOptions::new().write(true).open(&device).unwrap();
        f.seek(SeekFrom::Start(4096)).unwrap();
        f.write_all(&[9u8; 16]).unwrap();
        f.flush().unwrap();
        drop(f);
        assert!(verify_image(&dp, &ip, &c).is_err());
        let _ = std::fs::remove_file(&image);
        let _ = std::fs::remove_file(&device);
    }
}
