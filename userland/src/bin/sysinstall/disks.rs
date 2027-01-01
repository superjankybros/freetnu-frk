//! The disks of this computer, what is on them, and which of them can be used.
use tnu::prelude::*;
use tnu::{diskfmt, fs, setup, sys, util};

pub struct Disk {
    pub dev: String,
    pub bytes: u64,
    pub ss: u64,
    pub kind: String,
    pub model: String,
    pub serial: String,
    /// why it cannot be used
    pub reason: Option<String>,
    /// what is mounted from it: device and directory
    pub mounts: Vec<(String, String)>,
    pub parts: Vec<String>,
}

pub const MIN: u64 = 2 << 30;
pub const MIN_DESKTOP: u64 = 8 << 30;
/// The volume name of the ISO (tools/mkiso.sh).
const LIVE_LABEL: &[u8] = b"FREETNU_LIVE";

/// What a tab separated line or a comma separated list can hold.
fn plain(s: &str) -> String { s.chars().map(|c| if c == ',' || c == '\t' || c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string() }

/// A name from /proc/mounts: blanks are written in octal there.
fn unescape(s: &str) -> String { s.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\") }

pub fn all(desktop: bool) -> Vec<Disk> {
    let text = sys::block_devices();
    let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5).collect();
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let root = sys::persist_status().lines().find_map(|l| l.strip_prefix("device=/dev/").map(String::from)).unwrap_or_default();
    let root: Vec<String> = fs::block_below(&root).into_iter().map(|d| format!("/dev/{}", d)).collect();
    // encrypted and logical volumes that are open, with what they are on
    let mapped: Vec<(String, Vec<String>)> = rows.iter().filter(|f| f[3] == "dm").map(|f| {
        let title = fs::read_to_string(&format!("/sys/block/{}/dm/name", f[0])).unwrap_or_default();
        (format!("/dev/mapper/{}", title.trim()), fs::block_below(f[0]).into_iter().map(|d| format!("/dev/{}", d)).collect())
    }).collect();
    // /dev/sda, /dev/sda1, /dev/nvme0n1p2
    let of = |disk: &str, dev: &str| dev.strip_prefix("/dev/").and_then(|d| d.strip_prefix(disk)).is_some_and(|r| r.is_empty() || r.trim_start_matches('p').bytes().all(|c| c.is_ascii_digit()));
    let live = fs::exists(setup::LIVE);
    let mut v = Vec::new();
    for f in rows.iter().filter(|f| !matches!(f[3], "part" | "dm" | "CD")) {
        let dev = format!("/dev/{}", f[0]);
        let bytes: u64 = f[1].parse().unwrap_or(0);
        let mut parts = Vec::new();
        let (mut medium, mut readonly) = (false, false);
        let open = |d: &str| { let r = sys::open(d, sys::O_RDONLY | sys::O_CLOEXEC, 0); if r < 0 { None } else { Some(r as i32) } };
        if let Some(fd) = open(&dev) {
            let mut ro = 0i32;
            readonly = sys::ioctl(fd, 0x125E, &mut ro as *mut i32 as u64) >= 0 && ro != 0; // BLKROGET
            medium = diskfmt::pread(fd, 32768, 4096).is_ok_and(|s| &s[1..6] == b"CD001" && s[40..72].starts_with(LIVE_LABEL));
            let whole = tnu::disks::signature(fd);
            if medium { parts.push(String::from("Mx live medium")); }
            else if !whole.is_empty() && !rows.iter().any(|p| p[3] == "part" && of(f[0], &format!("/dev/{}", p[0]))) { parts.push(format!("whole disk {}", whole)); }
            sys::close(fd);
        }
        for p in rows.iter().filter(|p| p[3] == "part" && !medium && of(f[0], &format!("/dev/{}", p[0]))) {
            let d = format!("/dev/{}", p[0]);
            let fsys = open(&d).map(|fd| { let s = tnu::disks::signature(fd); sys::close(fd); s }).unwrap_or("");
            let label = plain(p[4]);
            let mut t = String::from(p[0]);
            for x in [label.as_str(), fsys] { if !x.is_empty() { t.push(' '); t.push_str(x); } }
            parts.push(format!("{} {}", t, util::human_size(p[1].parse().unwrap_or(0))));
        }
        let mounts: Vec<(String, String)> = mounts.lines().filter_map(|l| { let mut w = l.split_whitespace(); Some((String::from(w.next()?), unescape(w.next()?))) }).filter(|(s, _)| of(f[0], s)).collect();
        let open_on = mapped.iter().find(|(_, on)| on.iter().any(|d| of(f[0], d)));
        let reason = if root.iter().any(|r| of(f[0], r)) { Some(String::from("Maxx is running from this disk")) }
            else if live && medium { Some(String::from("The live system is running from this disk")) }
            else if let Some((_, at)) = mounts.first() { Some(plain(&format!("This disk is in use: it is mounted on {}", at))) }
            else if let Some((n, _)) = open_on { Some(plain(&format!("This disk is in use: {} is open", n))) }
            else if readonly { Some(String::from("This disk is read-only")) }
            else if bytes < MIN { Some(String::from("Too small: Maxx needs at least 2 GiB")) }
            else if desktop && bytes < MIN_DESKTOP { Some(String::from("Too small: the desktop needs at least 8 GiB")) }
            else { None };
        let serial = f.get(7).map(|s| plain(s)).filter(|s| !s.is_empty()).unwrap_or_else(|| String::from("-"));
        v.push(Disk { dev, bytes, ss: f[2].parse().unwrap_or(512), kind: plain(f[3]), model: plain(f[4]), serial, reason, mounts, parts });
    }
    v
}

pub fn find(dev: &str, desktop: bool) -> Result<Disk, String> {
    let d = all(desktop).into_iter().find(|d| d.dev == dev).ok_or_else(|| format!("{}: no such disk (see: sysinstall --list)", dev))?;
    match &d.reason { Some(r) => Err(format!("{}: {}", dev, r)), None => Ok(d) }
}

/// With `places`: after each disk the places beside what is on it, for other
/// installers; the same columns, in the tenth one the value of `place`, and in
/// the last one what FreeTNU needs at least.
pub fn list(tsv: bool, desktop: bool, places: bool) {
    let need = crate::engine::needed();
    for d in all(desktop) {
        if tsv {
            let row = |bytes: u64, what: &str, reason: Option<&str>, on: &str, place: &str| println!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", d.dev, bytes, d.ss, d.kind, what, if reason.is_none() { "yes" } else { "no" }, reason.unwrap_or(""), on, d.serial, place, if place.is_empty() { 0 } else { need });
            row(d.bytes, &d.model, d.reason.as_deref(), &d.parts.join(","), "");
            if !places { continue; }
            let Ok(x) = tnu::disks::find(&d.dev) else { continue };
            let Ok(Some(t)) = &x.table else { continue };
            if t.kind != tnu::parts::Kind::Gpt || x.is_live() || x.read_only { continue; }
            if !x.parts.is_empty() { for f in t.free().into_iter().filter(|f| f.1 * d.ss >= need) { row(f.1 * d.ss, "free space", None, "", &format!("free:{}", f.0 * d.ss >> 20)); } }
            for p in x.parts.iter().filter(|p| p.bytes >= need && !p.what.starts_with("EFI")) {
                let name = plain(&format!("{} {} {}", p.dev.trim_start_matches("/dev/"), if p.name.is_empty() { p.what } else { &p.name }, p.fs));
                if let Some(b) = p.busy() { row(p.bytes, &name, Some(&plain(&b)), "", &p.dev); continue; }
                match tnu::disks::least(p) { Ok(m) if p.bytes.saturating_sub(m) >= need => row((p.bytes - m) >> 20 << 20, &name, None, "", &format!("shrink:{}", p.dev)), _ => {} }
                row(p.bytes, &name, None, "", &p.dev);
            }
            continue;
        }
        println!("{}\t{}\t{}\t{}{}", d.dev, util::human_size(d.bytes), d.kind, d.model, d.reason.as_ref().map(|r| format!("  ({})", r)).unwrap_or_default());
        for p in &d.parts { println!("\t{}", p); }
    }
}
