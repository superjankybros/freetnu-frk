# WiFi on Maxx

## The `wifi` tool

`wifi` manages wireless connections from the shell (`wlanctl` is the same
program, kept for scripts).

| Command | What it does |
|---|---|
| `wifi` / `wifi status` | interface, network, signal, security, IPv4 address |
| `wifi scan` | networks in range, strongest first, with signal bars, channel, security, `saved`/`connected` tags |
| `wifi connect <ssid> [passphrase]` | joins the network, asks for the passphrase (hidden) if it is protected, runs DHCP, saves it |
| `wifi connect <ssid> <pass> --no-save` | same, without saving |
| `wifi disconnect` | leaves the network and drops its address |
| `wifi saved` / `wifi forget <ssid>` | saved networks |
| `wifi auto` | joins the strongest saved network in range |
| `wifi auto on` / `wifi auto off` | enables/disables autoconnect at boot |
| `wifi menu` | interactive picker (numbered list, hidden networks, rescan) |
| `wifi radio on` / `off` | switches the radio |
| `wifi hw` | wireless hardware found, its BSD driver, firmware and status |
| `wifi hw <vendor:device>` | looks up any PCI/USB ID in the BSD driver database |
| `-i <dev>` | selects the interface (default: the first `wlan*`) |

Saved networks live in `/etc/wlan.conf` (mode 0600, root only):

```
network<TAB>My Home WiFi<TAB>my passphrase
autoconnect off        # optional
```

At boot, `/etc/bootd/scripts/network.sh` runs `wifi auto -q` and then
`dhclient`, so a saved network comes up by itself.

## The 802.11 stack

Scanning, association, WPA2 and WPA3, encryption, 802.11n/ac/ax rates and aggregation are OpenBSD's net80211(9), and so are the drivers below it: both are compiled into the kernel from OpenBSD's sources
(`kernel/compat/bsd`, unchanged but for blocks marked `__FreeTNU__`). What
OpenBSD's `ifconfig join` does is in `compat/bsd/freetnu/if_wlan.c`, for the
`wifi` command and the desktop's network manager. Frames enter and leave
Maxx's own network stack as Ethernet frames, so IPv4/IPv6, DHCP, SLAAC and
sockets work on `wlan0` as on a cable. Every wireless interface is `wlanN`.

Supported: open networks, WPA2-Personal and WPA3-Personal (CCMP), with
protected management frames, and networks of companies and universities that ask
for a user name (802.1X/EAP, with CCMP; not the 192-bit mode of WPA3).
Networks without a password that encrypt nevertheless (Enhanced Open, OWE) are
used like open ones, with every card that can do WPA3: `wifi status` says
`security OWE`. If an open network names a hidden twin that has it, the twin is
taken; if that does not work, the open one. Refused: WEP, and WPA1/TKIP.

### Networks that ask for a user name (802.1X)

What the station says to the server of the company (PEAP, TTLS, TLS, with
certificates) is the work of `wpa_supplicant`, the program that Linux has for
it, unchanged. The kernel shows it `nl80211`, the interface of Linux's wireless
cards (`kernel/src/net/nl80211.rs`), as a card that does everything else itself:

1. `wpa_supplicant` asks for scans and says which network (`CONNECT`, with an
   802.1X key management); OpenBSD's net80211 associates.
2. Frames of EAP pass between the program's packet socket and the access point
   (`ieee80211_input.c` hands up those that are not keys).
3. The key that comes out goes to the kernel (`SET_PMK`), which does the
   four-way handshake, and does it again when the access point wants new keys.

A station that is put out is not let in again by the kernel here: the program
decides, because servers lock accounts after a few wrong passwords.

`wifi connect NAME --identity WHO` writes the configuration (every value in
hexadecimal), starts `wpa_supplicant` and watches what it says. Without a
certificate of the company (`--ca`), the first attempt sends no password: it
only learns the certificate of the server, which is shown, kept in
`/etc/wlan.conf`, and from then on the only one that is accepted.

`iw` works as well: `iw list`, `iw dev`, `iw dev wlan0 link`, `scan`,
`station dump`. So do `wpa_supplicant` and `wpa_cli` by hand, also with
passphrases (WPA2; WPA3 where the card has it). Older ways
(`wext`, access points, monitor mode, raw frames) are not there.

Test: `tests/eap/` (an access point in the kernel, hostapd as the RADIUS server).

### WPA3

WPA3 proves to both sides that the other one knows the passphrase without
sending anything that could be used to guess it (SAE). It is used by itself
wherever the access point offers it, also in networks that have WPA2 as well.

- The arithmetic on the curve P-256 is in `kernel/src/net/wlan/sae.rs` and in
  OpenBSD's `net80211/ieee80211_sae.c`. The first takes the same time for every
  passphrase, and is checked against the examples of IEEE 802.11 before its
  first use.
- Both ways to the password element are there: hash to element, and hunting
  and pecking for access points older than about 2020, which OpenBSD leaves out.
- Management frames are protected, so nobody can throw a computer out of the
  network with a forged frame.
- If SAE comes to nothing twice (not because of the passphrase) in a network
  that also has WPA2, WPA2 is used.

It needs a driver that can protect management frames: Intel from Wi-Fi 5 on
(`iwm`, `iwx`), Qualcomm's Wi-Fi 6 and 7 (`qwx`), and those written for Linux
where the driver says that the card can. With the others,
`/proc/net/wlan` says `wpa3: not with this driver`; they join networks in
WPA2/WPA3 mode with WPA2.

## Hardware: the BSD driver database

`tools/gen_wlandevs.py` reads the match tables of **every** wireless driver in
FreeBSD, OpenBSD and NetBSD, including FreeBSD's LinuxKPI ports, those of the
drivers in this tree, and what Linux knows beyond them, and generates:

- `kernel/src/drivers/wlan/ids.rs`: the kernel matches PCI devices at boot
  and USB devices as the xHCI driver enumerates them;
- `/usr/share/misc/wlandevs`: the text database behind `wifi hw`. A `no` in the
  sixth column: Maxx knows what it is and has no driver for it.

The database has **1797 device IDs; for 1480 of them there is a driver here**. The
other 317 are named as well, at boot, in `/proc/wlandevs` and by `wifi hw ID`, so
that nobody has to guess. [What is missing](#cards-without-a-driver) is below.

Every recognized adapter is reported at boot, for example:

```
wlan: pci 8086:2723 at 02:00.0: Intel Wi-Fi 6/6E AX200/AX201/AX210/AX211 and 9560 (802.11ax)
      — BSD driver iwx(FreeBSD/OpenBSD), also iwlwifi
iwx: Intel Wi-Fi 6 AX200 (8086:2723, hw rev 0x340, rf 0x10a100), firmware iwx-cc-a0-77
```

and listed by `wifi hw` and `/proc/wlandevs`.

## Native drivers

All of OpenBSD's wireless drivers, PCI and USB (`drivers::wlan::PORTED`):

| Maker | Drivers | Chips |
|---|---|---|
| Intel | ipw iwi wpi iwn iwm iwx | from PRO/Wireless 2100 to Wi-Fi 7 cards in Wi-Fi 6E mode: 3945, 4965, 5000, 6000, 7260, 8265, 9560, AX200, AX201, AX210, AX211 |
| Realtek | rtw rtwn urtw urtwn rsu, and our own rse | RTL8180, 8185, 8187; 8188CE, 8192CE, 8188EE, 8723AE; 8191SE, 8192SE; USB 8188CU/EU, 8192CU/EU, 8188SU, 8192SU |
| Qualcomm/Atheros | ath athn otus uath qwx qwz | AR5xxx, AR9xxx, AR9271; Wi-Fi 6 QCA6390, WCN6855; Wi-Fi 7 WCN7850 |
| MediaTek/Ralink | ral ural rum run mtw mwx | RT2500 to RT5390, MT7601U; `mwx` has MT7921, MT7922 and MT7925 only with `mt76=off` |
| Broadcom | bwi bwfm | BCM43xx AirForce, FullMAC PCIe and USB |
| Others | malo acx pgt upgt atw atu wi an zyd | Marvell 88W8335, TI, Prism, ADMtek, Atmel, WaveLAN, Aironet, ZyDAS |

`rse` (RTL8191SE, RTL8192SE: laptops of 2009 to 2011) was written for Maxx, because no
other system has a driver that may be used here. It joins as an 802.11g card, up to 54
Mbit/s, with the encryption done by the processor, and has only met a simulated card
so far.

## Drivers written for Linux

OpenBSD has no driver for many cards of the last ten years. For those the
drivers are Linux's own, as far as their licence allows it (ISC, BSD):

| Image | Chips |
|---|---|
| `rtw88` | Realtek Wi-Fi 5: RTL8812AE, 8821AE, 8821CE, 8822BE, 8822CE, 8814AE; Wi-Fi 4 RTL8723BE, 8723DE, 8192EE; USB 8723BU, 8723DU, 8188GU/8710BU, 8192FU, 8811AU/8821AU, 8812AU, 8814AU, 8811CU/8821CU, 8822BU, 8822CU |
| `rtw89` | Realtek Wi-Fi 6 and 7: RTL8851BE, 8852AE, 8852BE, 8852BTE, 8852CE, 8922AE; USB 8851BU, 8852AU, 8852BU, 8852CU |
| `ath9k` | Qualcomm Atheros Wi-Fi 4 that `athn` does not know: AR9462, AR9565, QCA9565 and relatives |
| `ath10k` | Qualcomm Atheros Wi-Fi 5: QCA6174, QCA9377, QCA988x, QCA9984 |
| `iwlwifi` | Intel Wi-Fi 7: BE200, BE201, BE202, BE211, BE213 and the like, on a card or in the processors since 2024 (Lunar Lake, Arrow Lake, Panther Lake) |
| `mt76` | MediaTek MT7603, 7610, 7615, 7630, 7650, 7663, MT76x2; Wi-Fi 6 MT7902, 7920, 7921, 7922; Wi-Fi 7 MT7925, 7927, 7928; USB MT7610U, 7612U, 7632U, 7663U, 7902U, 7921U, 7925U |
| `brcmsmac` | Broadcom Wi-Fi 4 of the laptops of 2009 to 2014: BCM4313, 43224, 43225 |

They run on a layer of our own (`kernel/compat/bsd/linuxwlan`), which is to them
what Linux's mac80211 is, on top of OpenBSD's net80211. That one still scans, joins
and does the encryption handshake, so passphrases, WPA3 and roaming are the same
for every card.

Each family is a file in `/lib/modules/freetnu`, loaded at the start only when
there is a card for it that no other driver has taken. If one fails, the computer
goes on without it, and `/proc/driver/failed` says why. `rtw89=off` (or the name
of another, OpenBSD's too) on the kernel's command line leaves one off for good.

`iwlwifi` joins as a Wi-Fi 6 card: up to 160 MHz and 2.4 Gbit/s, in the bands of 2.4 and
5 GHz. What is new in Wi-Fi 7 (320 MHz, 4096-QAM, several links at once) and the band of
6 GHz are not used yet. The processors of 2024 can also have a radio for Wi-Fi 6E
(AX211): on Bz chips `iwx` takes it, on Sc chips (Panther Lake) nobody does yet.

USB adapters that show a CD with their Windows driver first ("driver-free"
adapters) are told to become network adapters.

As on Linux, `brcmsmac` uses channels of 20 MHz only and has no power saving.

### Cards without a driver

| Cards | Why |
|---|---|
| Broadcom BCM4312 (14e4:4315), 4321, 4322, 43142, 43227, 43228, 4331, 4352, 4360: many Dell Wireless DW1395 to DW1704, laptops of 2008 to 2015, Macs | only the maker's own closed driver knows them (the BCM43142 that Linux calls 4365 too) |
| Realtek RTL8187SE, 8190, 8192E, 8192DE, 8723AU | Linux's drivers are under the GPL alone, others there are none |
| Marvell 88W8766, 8897, 8997 (Surface), 88W8361 to 8687 | the same |
| MediaTek MT7915, 7916, 7986, 799x | cards for access points |
| Qualcomm QCN9274, wil6210 (60 GHz) | the same |
| SDIO cards of tablets, the first PrismGT on USB, RSI | no bus or no driver |

For those a USB adapter from the tables above, or a phone that shares its
connection over USB, is the way out.

Still without a driver: Broadcom BCM43142, 43227, 43228, 4352 and 4360, and
Marvell's Wi-Fi 5. Their drivers
exist only under licences that we cannot use here, or need parts that do. A small
USB adapter is the way out. `wifi hw` names the card and says so.

### Firmware

Most chips need firmware, in `/lib/firmware`. Three packages have it, and all
three are in every edition:

| Package | For |
|---|---|
| `iwx-firmware` | Intel Wi-Fi 6 and 6E |
| `wifi-firmware` | the other Intel cards, MediaTek, Broadcom, Qualcomm (from linux-firmware, fixed by SHA-256) |
| `bsd-firmware` | Ralink, Realtek, and Ethernet cards that need some (built from OpenBSD's sources) |

ipw, iwi, malo, acx, pgt, upgt, atu, bwi and Apple's
Broadcom cards need files whose licence does not allow us to ship them, or
that we do not have: `dmesg | grep firmware` names the file, which goes in
`/lib/firmware`.

### What has been tested

The whole path (scan, WPA2, WPA3, a wrong passphrase, DHCP, traffic with aggregated
frames) runs in every test build on a simulated radio below OpenBSD's
net80211, and on one below the layer for Linux's drivers
(`wlansim=linux`, `linuxwlan/sim`). `tests/qemu/deadwifi.txt` starts every driver
on cards that answer nonsense: they have to give up without harm. `ath10k` also runs
whole, on a simulated QCA6174 (`tests/qemu/ath10k.txt`): firmware, scan, WPA2, traffic, lost
interrupts, a firmware that fails; `mt76` the same way on a simulated MT7921 and MT7902
(`tests/qemu/mtk.txt`), `brcmsmac` on a simulated BCM4313 and BCM43224
(`tests/qemu/brcmsmac.txt`, `brcmsmac-load.txt`), `iwlwifi` on a simulated BE200
(`tests/qemu/iwlwifi.txt`, `tests/qemu/iwlfail.txt`) and `rtw88` on six simulated Realtek
cards: RTL8812AE, 8821AE, 8723BE, 8192EE, 8821CE and 8822CE (`tests/qemu/rtl.txt`, `rtlcrash.txt`). **What is still missing is reports from real cards.** If
yours does not work, please open an issue with `dmesg` and `lspci -nn`; the
kernel options for finding out more:

- `wlandebug`: every state change of net80211 in `dmesg`;
- `iwx=rust`: the older driver of our own for Intel Wi-Fi 6 (54 Mbit/s at most);
- `iwx=off`: no driver for Intel Wi-Fi 6 (the boot menu has an entry for it).

## Ethernet cards

All of OpenBSD's drivers for PCI: Intel (em, igc, ix, ixl, ice, ixgb, fxp), Realtek (re, rge,
rl), Broadcom (bge, bnx, bnxt), Marvell and SysKonnect (msk, sk), Atheros and Killer (alc, ale,
age, lii), Aquantia (aq), Mellanox (mcx), Emulex, Intel's and others' servers' cards, and the old
ones down to the NE2000. Added to them: Motorcomm's YT6801, which is in many new laptops
and small computers, by OpenBSD's driver for the same MAC (dwqe); and about sixty cards that
have a chip with a driver under a number that the driver does not know (`pci_alias` in
`kernel/compat/bsd/freetnu/pci_machdep.c`, `usb_alias` in `usb.c`).

And thirteen of FreeBSD's, for the cards of servers that OpenBSD has none for. They are images of
their own (`tools/mkfbsd.py`), loaded when the card is there and no other driver has taken it:

| Image | Cards |
|---|---|
| `bxe` | Broadcom and QLogic NetXtreme II, 10 gigabit: BCM57710, 57711, 57712, 57800, 57810, 57811, 57840 (Dell's and HP's too) |
| `qlnxe` | QLogic FastLinQ QL41xxx and QL45xxx, 10 to 100 gigabit |
| `qlxgb`, `qlxgbe` | QLogic 8200 and 8300 |
| `sfxge` | Solarflare SFC9000, 9100, 9200, 9250 |
| `cxgb`, `cxgbe` | Chelsio T3 (S3xx, N3xx); T4, T5 and T6 (T420, T520, T580, T6225, T62100 and the others), 1 to 100 gigabit |
| `enic` | Cisco's VIC of UCS servers |
| `axgbe` | the 10-gigabit controller in AMD's EPYC 3000 and Ryzen Embedded V1000 |
| `liquidio` | Cavium LiquidIO CN2350 and CN2360, with its firmware in `/lib/firmware` |
| `ena`, `gve`, `mana` | the virtual cards of Amazon's, Google's and Microsoft's clouds |

`gve` has been tried whole, on a simulated card (`tests/qemu/fbsd.txt`): two queues each way,
60 MB in both directions, four transfers at once, down and up. That is also the test of what
all of them stand on. `enic` and `axgbe` need FreeBSD's `iflib` besides, of which Maxx has
a smaller one of its own; that has passed the same test with two other drivers of FreeBSD's
that use it (for VMware's and an Intel card, which QEMU has; they are not in Maxx, as
OpenBSD's serve those cards). The others have been tried only as far as a card that does not answer
(`tests/qemu/deadnic.txt`): the driver finds it, gives up, and the system goes on. **None has
met a real card yet.** `NAME=off` on the kernel's command line keeps one away.

Without a driver: Mellanox's ConnectX-3 and older, Chelsio's T7, and some that are rare
(Netronome, Pensando, Huawei's hinic, Fungible, Wangxun's 10-gigabit, NetXen, QLogic's 3000).

## USB network adapters and phones

The same way, all of OpenBSD's: ASIX AX88172/178/179 (axe, axen), Realtek
RTL8150, 8152, 8153, 8156 (url, ure), Aquantia (uaq), SMSC and Microchip
(smsc, mue), Moschip (mos), Davicom DM9601 and DM9620, CoreChip SR9700 (udav),
ADMtek (aue), CATC (cue), Kawasaki (kue), one of our own for the WCH CH9200 of the
cheapest adapters (uche), and by class CDC Ethernet, NCM and RNDIS (cdce, uncm, urndis): most
phones sharing their connection by USB. An adapter may be plugged in at any
time: it gets an address by itself (`dhclient -w`, the network service).

An iPhone shares its connection in a way of its own (`ipheth`). With the package
`usbmuxd` (part of the desktop editions) it asks whether to trust this computer
when it is plugged in; it has to be unlocked, and *Personal Hotspot* switched on.
Tried with a simulated phone only.

## Testing without hardware: the `wlansim` radio

Boot the menu entry **"Maxx Live (WiFi test radio)"**, or add `wlansim` to
the kernel command line. It attaches `wlan0`, a simulated radio (like Linux's
mac80211_hwsim) with a small driver of its own below OpenBSD's net80211, and
four access points:

| SSID | Channel | Security | Network |
|---|---|---|---|
| Maxx-WPA2 | 6 | WPA2-PSK/CCMP, passphrase `freetnu-wifi` | 192.168.77.0/24 |
| Maxx-Open | 11 | open | 192.168.78.0/24 |
| Maxx-WPA3 | 1 | WPA3 only, same passphrase: hash to element, asks for a token first, sends forged deauthentications | 192.168.79.0/24 |
| Maxx-Mixed | 3 | WPA2 and WPA3 (hunting and pecking), same passphrase | 192.168.80.0/24 |

Each AP has the other half of SAE and of the 4-way handshake, which shares no
code with OpenBSD's, serves DHCP and answers ARP, ping and UDP echo (port 7):

```
wifi scan
wifi connect Maxx-WPA2          # passphrase: freetnu-wifi
ping 192.168.77.1
```

This exercises the whole stack end to end, including the wrong-passphrase path
(the AP logs a bad MIC and `wifi` reports the failure).
`tests/qemu/wifi.txt` does all of it. `wlansim=rust` puts our own older station
(`kernel/src/net/wlan`) in the place of OpenBSD's.
