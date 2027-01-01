//! Wireless hardware recognition. `ids.rs` is generated from the match
//! tables of every 802.11 driver in OpenBSD, NetBSD and FreeBSD (including
//! FreeBSD's LinuxKPI iwlwifi/rtw88/rtw89/mt76/ath1xk ports), so any WiFi
//! chip one of the BSDs supports is identified at boot with the BSD driver
//! that runs it and the firmware it needs. Drivers that have been ported to
//! FreeTNU attach through `drivers::net`; cards that none of ours runs are
//! said to be known and without a driver (/proc/wlandevs, `wifi hw`).
pub mod ids;

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use spin::Mutex;

/// Drivers with a native FreeTNU implementation (attach in drivers::net).
/// All but iwx's second one, in Rust, are OpenBSD's (compat/bsd).
pub const PORTED: &[&str] = &["acx", "an", "ath", "athn", "atu", "atw", "bwfm", "bwi", "ipw", "iwi", "iwm", "iwn", "iwx", "malo", "mtw", "mwx", "otus", "pgt", "qwx", "qwz", "ral", "rse", "rsu", "rtw", "rtwn", "rum", "run",
    "uath", "upgt", "ural", "urtw", "urtwn", "wi", "wpi", "zyd"];

/// Drivers written for Linux, under licences that allow it, on our own copy of
/// what they expect of Linux (compat/bsd/linuxwlan). Each is an image that is
/// loaded where there is a card for it.
pub const FROM_LINUX: &[&str] = &["rtw88", "rtw89", "ath9k", "ath10k", "mt76", "iwlwifi", "brcmsmac", "wlsimlx"];

/// Does this driver of ours run this very card? The database also has the cards
/// that a driver of the same name knows elsewhere: OpenBSD's know those of
/// OpenBSD, an image those in its table (which can be read once there are files).
fn runs(e: &(usize, u8), table: &[u8], bus: &str, v: u16, d: u16) -> bool {
    let name = ids::DRIVERS[e.0].0;
    PORTED.contains(&name) && e.1 & 2 != 0 || FROM_LINUX.contains(&name) && (table.is_empty() || image_for(table, bus, v, d).as_deref() == Some(name))
}

pub struct Seen { pub bus: &'static str, pub vendor: u16, pub device: u16, pub location: String, pub driver: usize, pub oses: u8 }

pub static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

fn lookup(table: &[(u16, u16, u8, u8)], v: u16, d: u16) -> Vec<(usize, u8)> {
    // tables are sorted by (vendor, device); several drivers may claim one ID
    let start = table.partition_point(|e| (e.0, e.1) < (v, d));
    table[start..].iter().take_while(|e| e.0 == v && e.1 == d).map(|e| (e.2 as usize, e.3)).collect()
}

fn oses(bits: u8) -> String {
    let mut v = Vec::new();
    if bits & 1 != 0 { v.push("FreeBSD"); }
    if bits & 2 != 0 { v.push("OpenBSD"); }
    if bits & 4 != 0 { v.push("NetBSD"); }
    if bits & 8 != 0 { v.push("Linux"); }
    v.join("/")
}

fn report(bus: &'static str, v: u16, d: u16, loc: String) -> bool {
    let m = lookup(if bus == "usb" { ids::USB } else { ids::PCI }, v, d);
    if m.is_empty() { return false; }
    // prefer the native net80211 driver over a LinuxKPI one when both match
    // (but MediaTek's: dev/pci/if_mwx.c says why; and the Intel cards of 2024: only
    // a few of them have a radio for Wi-Fi 6E, which iwx takes)
    let is = |i: usize, n: &str| ids::DRIVERS[i].0 == n;
    let first = if crate::cmdline_arg("mt76") != Some("off") && m.iter().any(|(j, _)| is(*j, "mt76")) { "mt76" }
        else if bus == "pci" && v == 0x8086 && matches!(d, 0x4d40 | 0x7740 | 0xa840) { "iwlwifi" } else { "" };
    let pick = m.iter().find(|(i, _)| if first != "" { is(*i, first) } else { !matches!(ids::DRIVERS[*i].0, "iwlwifi" | "rtw88" | "rtw89" | "mt76" | "ath10k" | "ath11k" | "ath12k") }).unwrap_or(&m[0]);
    let (name, desc, fw, _) = ids::DRIVERS[pick.0];
    let others: Vec<&str> = m.iter().filter(|x| x.0 != pick.0).map(|x| ids::DRIVERS[x.0].0).collect();
    let ported = m.iter().any(|e| runs(e, &[], bus, v, d));
    crate::klog!("wlan: {} {:04x}:{:04x} at {}: {} — {}driver {}({}){}{}",
        bus, v, d, loc, desc, if pick.1 == 0 { "" } else { "BSD " }, name, oses(pick.1),
        if others.is_empty() { String::new() } else { alloc::format!(", also {}", others.join(", ")) },
        if ported { String::new() } else { String::from("; Maxx has no driver for it") });
    SEEN.lock().push(Seen { bus, vendor: v, device: d, location: loc, driver: pick.0, oses: pick.1 });
    true
}

/// Called by drivers::net for PCI network controllers without a driver.
pub fn pci_device(d: &crate::drivers::pci::PciDevice) -> bool {
    report("pci", d.vendor, d.device, alloc::format!("{:02x}:{:02x}.{}", d.bus, d.dev, d.func))
}

/// Called by the xHCI driver for every enumerated USB device.
pub fn usb_device(v: u16, d: u16, port: u8) -> bool { report("usb", v, d, alloc::format!("usb port {}", port)) }

/// `@wlan` has been written to kmod_load: the files are there.
static READY: AtomicBool = AtomicBool::new(false);

/// The tables of cards and their images: wireless ones (tools/mkwlan.py), and
/// those of servers with a cable, whose drivers are FreeBSD's (tools/mkfbsd.py).
fn tables() -> Vec<u8> {
    let mut t = crate::kmod::read_table("modules.wlan").unwrap_or_default();
    t.push(b'\n');
    t.extend(crate::kmod::read_table("modules.net").unwrap_or_default());
    t
}

/// The image for a card (`pci|usb vvvv:dddd NAME`, a line each).
fn image_for(table: &[u8], bus: &str, v: u16, d: u16) -> Option<String> {
    let id = alloc::format!("{:04x}:{:04x}", v, d);
    core::str::from_utf8(table).ok()?.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        if f.next()? == bus && f.next()? == id { f.next().map(String::from) } else { None }
    })
}

/// Load an image in a thread of its own: a driver that fails as it starts takes
/// its thread with it, and not the one that attaches devices or the other
/// drivers. The flag is set when it is done.
fn load_image(name: &str) -> Option<Arc<AtomicBool>> {
    // (one that has failed stays away until the next start of the system)
    if crate::kmod::loaded(name) || crate::kmod::failed(name) || !crate::kmod::exists(name) { return None; }
    if crate::cmdline_arg(name) == Some("off") { crate::klog!("wlan: {} stays off (boot option {}=off)", name, name); return None; }
    let done = Arc::new(AtomicBool::new(false));
    let (n, d) = (String::from(name), done.clone());
    crate::kthread::spawn("wlanload", move || {
        if !crate::kmod::loaded(&n) { let _ = crate::kmod::load(&n); }
        d.store(true, Ordering::Release);
    });
    Some(done)
}

/// `@wlan` written to /proc/sys/kernel/kmod_load: the images for the network
/// cards that no other driver has taken. Those of cards that are plugged in
/// later follow by themselves.
pub fn load_drivers() -> Result<(), i64> {
    READY.store(true, Ordering::Relaxed);
    let table = tables();
    let taken: Vec<(u8, u8, u8)> = crate::net::with(|n| n.ifs.iter().filter_map(|i| i.driver.pci()).collect());
    let mut names: Vec<String> = Vec::new();
    if crate::cmdline_arg("wlansim") == Some("linux") { names.push(String::from("wlsimlx")); }
    for d in crate::drivers::pci::DEVICES.lock().iter().filter(|d| d.class == 2 && !taken.contains(&(d.bus, d.dev, d.func))) {
        if let Some(n) = image_for(&table, "pci", d.vendor, d.device) {
            CARDS.lock().push((n.clone(), *d));
            if !names.contains(&n) { names.push(n); }
        }
    }
    for (v, d) in FREE.lock().drain(..) {
        if let Some(n) = image_for(&table, "usb", v, d) { if !names.contains(&n) { names.push(n); } }
    }
    // the caller has a note on the disk for as long as this takes
    for n in names {
        let Some(done) = load_image(&n) else { continue };
        for _ in 0..1500 {
            if done.load(Ordering::Acquire) || crate::kmod::failed(&n) { break; }
            crate::kthread::ksleep(Arc::as_ptr(&done) as usize, 20, false);
        }
    }
    Ok(())
}

/// The PCI cards that images were loaded for.
static CARDS: Mutex<Vec<(String, crate::drivers::pci::PciDevice)>> = Mutex::new(Vec::new());

/// The driver of an image has been given up: its PCI cards write to memory no
/// more and interrupt no more. (Called wherever it fell: nothing here waits.)
pub fn give_up(name: &str) {
    use crate::drivers::pci;
    let Some(cards) = CARDS.try_lock() else { return };
    for (_, d) in cards.iter().filter(|c| c.0 == name) {
        super::irq::drop_device(d);
        let c = pci::read32(d.bus, d.dev, d.func, 4) & 0xffff;
        pci::write32(d.bus, d.dev, d.func, 4, c & !4 | 0x400);
    }
}

/// USB devices without a driver that were there before the files.
static FREE: Mutex<Vec<(u16, u16)>> = Mutex::new(Vec::new());

/// From the thread that attaches USB devices: nobody has taken this one.
#[no_mangle]
pub extern "C" fn freetnu_wlan_card(v: u32, d: u32) {
    let (v, d) = (v as u16, d as u16);
    if !READY.load(Ordering::Relaxed) { let mut f = FREE.lock(); if !f.contains(&(v, d)) && f.len() < 64 { f.push((v, d)); } return; }
    if let Some(n) = crate::kmod::read_table("modules.wlan").and_then(|t| image_for(&t, "usb", v, d)) { load_image(&n); }
}

/// /proc/wlandevs
pub fn proc_text() -> String {
    use core::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "# bus id location driver systems status firmware description");
    let table = tables();
    for e in SEEN.lock().iter() {
        // (the one that runs it, if there is one)
        let m = lookup(if e.bus == "usb" { ids::USB } else { ids::PCI }, e.vendor, e.device);
        let good = |i: usize| m.iter().any(|x| x.0 == i && runs(x, &table, e.bus, e.vendor, e.device));
        let i = if good(e.driver) { e.driver } else { m.iter().map(|x| x.0).find(|i| good(*i)).unwrap_or(e.driver) };
        let (name, desc, fw, _) = ids::DRIVERS[i];
        let _ = writeln!(s, "{}\t{:04x}:{:04x}\t{}\t{}\t{}\t{}\t{}\t{}", e.bus, e.vendor, e.device, e.location, name, oses(e.oses),
            if good(i) { "native" } else { "recognized" }, if fw.is_empty() { "-" } else { fw }, desc);
    }
    s
}

pub fn table_size() -> (usize, usize, usize) { (ids::PCI.len(), ids::USB.len(), ids::DRIVERS.len()) }
