# Installing

Two programs install Maxx, and both use the same engine: a graphical one on
the desktop edition and `sysinstall`, with text menus, on all of them.

Maxx can have a whole disk, or come beside Windows or another system: see
[below](#beside-another-system).

## On the desktop

Open **Install Maxx** on the desktop. The pages ask for language, time
zone, keyboard, disk, graphics driver, your name and password. The last page
shows what is going to happen. Until you press Install there, nothing is
written.

The page for graphics lists the drivers for the cards in this computer. The
recommended one is chosen; you can change it later with `invidio`, see
[Graphics](11-hardware.md#graphics).

## In a terminal

    sudo sysinstall

Arrows move, Tab goes to the buttons, Esc goes back. It asks for the edition,
language, keyboard, disk, network, names and passwords, SSH, what a server
should do, the firewall and updates. After the summary it asks once more, with
"Back" selected.

It works over SSH and serial lines too.

## Beside another system

If the disk is not empty, the installer asks what to do with it: use free
space, make room by shrinking a partition, replace a partition, or erase the
whole disk. Everything but the last leaves the other system as it is, and the
menu after switching on lets you choose between the two.

Before you shrink the partition of Windows, shut Windows down completely (hold
Shift while clicking "Shut down") and have a copy of your files. If the
partition is protected with BitLocker, make the room in Windows itself, with
"Shrink Volume" in Disk Management. The details are in
[install.md](../install.md#beside-windows-or-another-system).

## Many machines, or none at the keyboard

`sysinstall` reads its answers from a file:

    sudo sysinstall --config server.conf --check    # only check the file
    sudo sysinstall --config server.conf

    disk=/dev/nvme0n1
    profile=server
    roles=ssh,web
    hostname=box.example.org
    timezone=Europe/Rome
    user=anna
    ssh_key=ssh-ed25519 AAAA... anna@laptop
    ssh_password=no

The file must belong to root with mode 600, since it can hold passwords. All
keys are in `sysinstall(8)`.

## What the disk looks like afterwards

| Partition | Content |
|---|---|
| BIOS boot, 1 MB | the first part of the boot loader, for BIOS computers |
| EFI system partition | the boot loader (Limine), the kernel, the one before it, and the recovery system |
| `FreeTNU` | everything else: ext4 with a journal |

The installer makes no swap space; `sudo mkswap -F -s 4G /swapfile` makes a
file for it later (`man mkswap`). The boot menu of an installed system has entries for a
verbose start, for safe mode, for the previous kernel after an update, and
**recovery**, which starts the system image from the installation without
touching the disk.

## The first start

If the computer had no network during the installation, packages that were not
on the medium are fetched now. The login screen says so while it lasts, and
the details are in `/var/log/firstboot.log`.
