# Maxx on 64-bit ARM

Since 0.5.20 Maxx also exists for 64-bit ARM processors (`aarch64`, from
ARMv8.0 on). It is the same kernel and the same base system, and it runs
unmodified Linux programs for ARM. There are two editions, `minimal` and
`server`; a desktop is not ready yet.

It is young: **so far it has run in virtual machines only**, on an Apple
processor and on emulated Cortex-A72, A76 and "max" ones. No board and no ARM
laptop has started it. If you try one, an issue with what you saw is welcome.

## In a virtual machine on a Mac

With QEMU from Homebrew (`brew install qemu`):

```bash
qemu-img create -f qcow2 freetnu.qcow2 32G
```

```bash
qemu-system-aarch64 -M virt -accel hvf -cpu host -smp 4 -m 4G \
  -bios edk2-aarch64-code.fd \
  -device virtio-gpu-pci -device qemu-xhci -device usb-kbd -device usb-tablet \
  -nic user,model=virtio-net-pci -device virtio-rng-pci \
  -drive if=virtio,format=qcow2,file=freetnu.qcow2 \
  -drive if=virtio,format=raw,readonly=on,file=Maxx-<version>-aarch64-server.iso
```

Log in as `liveuser` (no password) or `root` (password `freetnu`), and install
with `sudo sysinstall` to `/dev/vda`. Leave the last line out afterwards.

[UTM](https://mac.getutm.app) runs the same QEMU: a new machine, *Virtualize*,
*Other*, with the ISO as its boot image. On a Linux computer with an ARM
processor write `-accel kvm`; without one, `-accel tcg -cpu cortex-a76` works
everywhere, slowly.

## On a real computer

The computer needs UEFI firmware that describes itself with ACPI, as ARM
servers and workstations do (Arm calls it SBSA/SBBR, or SystemReady). Then write
the ISO to a USB stick as on a PC. Secure Boot has to be off.

What the kernel looks for:

| Part | What works |
|---|---|
| Processors | ARMv8.0 and later, started in EL1 or EL2, up to 64 through PSCI |
| Interrupts | GICv2 and GICv3, messages of PCI devices through GICv2m or the ITS |
| Clock | the generic timer |
| Console | the frame buffer of the firmware, or the serial port that the table SPCR names (PL011, 16550) |
| PCI | memory-mapped configuration space (ACPI MCFG), first segment |
| Devices on PCI | the same drivers as on a PC: NVMe, SATA, USB 3 with everything on it, network cards, Wi-Fi, HD Audio, VirtIO |

What is missing, and which computers that leaves out:

- **Devices that are not on PCI.** The USB controller, the SD card and the
  network port of a **Raspberry Pi** are parts of the chip, and its PCI devices
  do not see the caches of the processor. Maxx has no driver for them yet.
- **Laptops with Snapdragon processors** have their keyboard, touchpad and USB
  behind controllers of the chip, too. The screen and an NVMe disk are what
  could work on one now.
- **Device trees.** Boards that have no ACPI do not start.
- Old PCI cards that can only pull an interrupt line, and those behind ports
  (I/O space). Two old network cards work all the same, by looking at them from
  the clock: Intel's e1000 and Realtek's 8139.
- Graphics drivers: the picture is drawn by the processor.
- Programs for 32-bit ARM, and programs for x86.

## Packages and updates

`tpkg` uses the packages for ARM of
[universev2](https://github.com/tnuproject/universev2) (`stable-aarch64`, 500 and
more: servers, languages, tools). [Updates](ota.md) come as on a PC, from their own
channel, signed with the same key.

## Building

Besides what a [build for PCs](../README.md#building-from-source) needs: the
standard library as source, because the kernel is compiled without the vector
registers, and the target for the programs.

```bash
rustup component add rust-src
rustup target add aarch64-unknown-none
make iso-arm                    # build/Maxx-<version>-aarch64-minimal.iso
make iso-arm EDITION=server
```

`tools/karm.sh` builds only the kernel. Scripted tests in QEMU
([testing](testing.md)) start an ARM machine when the name of the ISO has
`-aarch64-` in it.

## In the source

`kernel/src/arch/mod.rs` picks `x86_64/` or `aarch64/`; both offer the same
functions, so the rest of the kernel has few places that ask for the processor.
Page table entries have a type (`mm/pte.rs`). Inside the kernel system calls have
the numbers of x86-64: `arch/aarch64/nr.rs` translates those of ARM programs.
The C drivers find the headers for ARM in `kernel/compat/bsd/arm/`.
