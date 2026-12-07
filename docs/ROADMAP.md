# Roadmap

What we mean to build, in what order, what each step waits on, and the
decisions still owed. This is the only doc that says so. Where each step
stands is `STATUS.md`; why it is a risk is `RISKS.md`; how it gets proven
is `VALIDATION.md`.

Items keep their numbers for good, because other docs and commits say
"roadmap item 3". A dropped item stays, marked dropped with a date. An
item's state is a link to `STATUS.md`, never a bar of its own.

**The ordering rule (decided 2026-09-08, the owner).** Validate the killers
before building anything that writes. The build is a vertical, not a list:
one front-to-back, one-click flow, reversible half first, destructive half
second, trailblazed on the rig and then on a machine we own. A borrowed
machine is a half-hour read-only visit that fills one column of the matrix.
The killers in order: Tier 1, no product if they fail (V0, V1, V1b); Tier 2,
a core promise breaks (V4, V3, V2, V9, V10, V11); Tier 3, silent data loss
(V8); Tier 4, kills adoption (V5, V6, V7, V12, V13, V14). V5 and V6 start
whenever there is an afternoon, because one costs an afternoon and the other
a calendar.

Done before the numbering began (all `[####]` in `STATUS.md`): the handoff
on a real machine (V0), the schemas, kickstart generator, stick writer and
image read-back (R16, R17), the disk check, shrink, handoff, alongside
install and undo on the rig (R18, R21), the walk-away resume (R24), the
folder map (R5, R6) and the stick-fit gate (removed 2026-11-26).

## 0. One-click erase and install

Erase every internal drive, install the chosen Linux, keep nothing. The
commit line is the last click in the window (decided 2026-11-02, the owner:
the 2-minute countdown left the product). Proves: V9, R27, R35. Done on the
Aspire 2026-10-04 (run 11), and with no countdown since 2026-11-18. Still
owed: other brands. Stands: see [STATUS.md](STATUS.md).

## 1. A real keep-Windows install with Secure Boot on

Fedora beside a shrunk Windows, both systems reached with no key pressed.
Proves: V1b, R21, R22, R36. The Aspire did it by hand (2026-10-10) and then
by itself (2026-10-11: the return applied the slot from its own evidence,
the clock held). Owed there: a Windows update under the guard, the
rollback. Waits on, for the healthy-drive row: a second laptop (the
Aspire's drive is dying, R23). Stands: see [STATUS.md](STATUS.md).

## 2. settle-in

Hardware check on first boot, a "you used these programs, here is the Linux
version" list, undo from the Linux side (the rollback, held on the Aspire
2026-10-28), clean-up. The clock, Wi-Fi and remote access are done
(2026-10-04, the Aspire). Reclaim, decided 2026-11-02 (R41: delete all of
Windows on a typed sentence, move Linux into the space), ran on the Aspire
for each Linux on 2026-11-20 (V15), on a failing drive. **Decided
(2026-11-02, the owner): copying the person's files waits until the project
has traction.** **Amended (2026-11-07, the owner):** built 2026-11-07,
keep-Windows only, with the programs list and the bookmarks; held on the
Aspire since 2026-11-18 from a drive BitLocker keeps unlocked. Proves: V10, R28, V15, R41; the pull,
V3, R19, R13. Stands: see [STATUS.md](STATUS.md).

## 3. The rest of the collecting

Browsers (R20), the BitLocker key, staging on the exFAT partition, a screen
that asks what the person wants. The BitLocker key and the bookmarks are
built (2026-11-07, for item 2's copy); the staging still waits. Wi-Fi, the clock and remote access are
done. Proves: R20, R13, R26 (the staging is what the discard offer waits
on). Stands: see [STATUS.md](STATUS.md).

## 4. A proper window instead of the black console

`UPGRADE.exe`, a Rust window that runs the programs on the stick (decided
2026-09-27, the owner, replacing the 2026-09-13 WPF plan). Built (window
0.3.0): Convert with its keep-Windows and clean-slate answers, the
data-loss path, the rollback's pointer to Linux (the "Cancel a
conversion in progress" button left 2026-11-02, the owner); Verify and
Probe behind `--developer`. Owed: a row past the arm, what Convert shows
after the restart (decision owed below), the owner's approval of its words.
Proves: V12, R31. Stands: see [STATUS.md](STATUS.md).

## 5. More brands

Dell, Lenovo and HP, half an hour each, look but do not touch: the handoff
and the fail-safe rows on each firmware. Proves: V0, R15, R29. Waits on:
access to the machines. Stands: see [STATUS.md](STATUS.md).

## 6. Code signing

Takes time, not code, so the clock starts as soon as there is an entity to
hold the certificate. Proves: V6, R12, R14. Stands: see
[STATUS.md](STATUS.md).

## 7. Rescue mode

For machines turned down because of their drive (R23's case): copy off
whatever can still be read, and check every copy. Proves: R17, R23. Waits
on: item 2's file pull (built 2026-11-07). Stands: see [STATUS.md](STATUS.md).

## 8. Offer to delete Windows when it cannot be kept

The fork "ask me then": a stop, then a sign-in offer with real numbers and a
typed sentence (designed 2026-09-26). Proves: R26. Waits on: item 3's
staging on the exFAT partition, the live-session check, and a first
physical keep-Windows install (item 1). Stands: see [STATUS.md](STATUS.md).

## 9. Old Surfaces (Path B)

Eleven models cannot get Windows 11. Same Windows path; the scanner names
what will not work on Linux, per model. Proves: V7, R2. Waits on: the
Windows path shipping (decided 2026-09-27: devices come after v1). The
research: `research/device-feasibility.md`, `research/future-paths.md`.

## 10. x86 handhelds (Path A)

ROG Ally, Legion Go, MSI Claw. Same Windows path; typing and cancelling
without a keyboard. Proves: V7, R31. Waits on: item 9's door.

## 11. Intel Macs from before 2018 (Path C)

The biggest stranded group after Windows. A new front half on macOS; Wi-Fi
without internet and reading macOS's own files. Proves: new risks the day
it is picked (R2 first). Waits on: the Windows path shipping.

## 12. The TV choice

Smart TVs are blocked, so the TV path is a converted laptop on HDMI: a "TV"
option in the launcher menu, and `settle-in` configures it. Proves: V10.
Waits on: item 2.

## 13. Snapdragon X laptops (Path D)

An ARM build of Fedora. Proves: V14, V1. Waits until people are stranded on
them.

## 14. Intel Macs with T2 (Path E)

One step done by hand in Recovery, and a decision on a non-standard kernel.
Proves: V1, R29. Waits on: item 11.

## 15. Apple Silicon Macs (Path F)

Wrap Asahi Linux's installer rather than rebuild it: upgrade_ scans,
collects and settles in around it. Proves: V10. Waits on: item 11. Together,
11, 14 and 15 cover every Mac made since 2008.

## 16. Keep the computer awake while it works

On Windows and on Linux (decided 2026-10-05, the owner, under R33). Built
2026-11-11: the Windows programs ask Windows to stay awake, and `settle-in`
takes the system's sleep lock. A closed lid on Windows and a flat battery
it cannot stop; the window says so. Held on the rig 2026-11-11. Owed: a
machine left alone. Proves: R33, R24. Stands: see
[STATUS.md](STATUS.md).

## 17. Finish the Rust port: the PowerShell leaves the product

One Rust product (decided 2026-09-27 and, for the leaving, 2026-10-11, the
owner). Done: the whole Windows side in Rust, the cut-over on the Aspire
(2026-10-10), and phase 1 of the leaving: the ten product scripts, their
recorders, the launchers, `build.sh` and `dist/` gone, the port check
Rust-only with frozen goldens; phase 3 (2026-10-14: the data tables to JSON).
Owed: phase 2's last rows (the stick writer's R16 write rows and the rig's
refusals, then the script goes), the `owed` ledger lines (STATUS.md, V13). Proves: V13, R32. The phases, as history:
`docs/archive/RUST-PORT.md`. Stands: see [STATUS.md](STATUS.md).

## 18. Further out

Fill the hardware list from linux-hardware.org instead of by hand, and let
people opt in to sharing how their switch went, so the list gets smarter
with every one. Proves: V7. Waits on: the scanner shipping.

## 19. Rust unification: everything that can be Rust is Rust

The first of three checkpoints, taken in order 19, 20, 21 (decided
2026-10-12, the owner). Item 17's phases 2 and 3 (done 2026-10-14), then
the Linux side the person's computer runs: the installer's `verify.sh` and
`outcome.sh` (`upgrade-installer`, built 2026-10-14), `settle-in`'s starter
script (built the same day), the kickstart's chroot `%post` and the way
back's first sign-in (built 2026-10-17). The build and check tools, the rig's boot
marker and the stick's `.cmd` starters stay as they are (decided
2026-10-17, the owner; `architecture.md`, "Stack"). The stick
writer writes disks, so R16's rows run again (rule #4); the installer
re-earns V1's, V9's and R21's rows. After this item the work turns to the
mission's open killers (item 2's file pull, back on 2026-11-07).
Proves: V13, R32. Stands: see [STATUS.md](STATUS.md).

## 20. Product unification: fewer choices, one way through

Two routes across the line and one switch: keep Windows (its way back, the
Linux-side rollback) or clean slate (its way back, the walk-away). The
guided stick goes (R30, R33), and so do the Windows-side rollback (R21) and
the staged-files branch nothing reaches (decided 2026-10-17, the owner).
Verify and Probe go behind a developer flag (R31). Erase becomes Convert's
clean-slate answer, keeping its sentence and drive list (R27). Kept: KDE or
GNOME, the console start, items 8 and 12. A refusal is never trimmed.
Proves: V11, V12. Stands: see [STATUS.md](STATUS.md).

## 21. Test optimization: one click test

Faster, steadier proof, never less of it, on any machine. The G16 drives
the test machine over SSH through every stage, in the order of how likely
each is in the wild, every approval typed once at kickoff (decided
2026-10-17 and 2026-10-27, the owner; log 2026-10-27). Built
(`rig/oneclick/`) and held on the rig, 2026-10-27; every stage held on the
Aspire, 2026-10-28/29. Decided (2026-10-31, the owner): the test machine
signs itself in for the test, as Windows' own automatic sign-in does, said
in every row and switched off at the end. Built 2026-10-31: following the
machine, the sign-in, the stick swaps seen, a stop tried again in the same
run (log 2026-10-31). The cancel stage left with the countdown (2026-11-02).
Decided (2026-11-15, the owner): one stick, no swaps. Decided (2026-11-17,
the owner): the test fills the stick itself and needs no hand. Whole runs
with no hand on the Aspire, 2026-11-18 and 2026-11-19, for each Linux. Owed:
the window's screens (V12), the old verdicts wired in, a pull-request check (R9). Proves:
R9, V13, then V1b, V9, V10, V11 per machine. Stands: see [STATUS.md](STATUS.md).

## 22. Open firmware, for the curious (parked)

An opt-in step, never the default: replace the machine's firmware with
Libreboot (26.10, 2026-10-15: EDK2 UEFI by default, 233 Chromebooks).
Decided (2026-10-15, the owner): long-term and for experienced users only;
not explored until the base product is highly aligned. A failed flash leaves
a machine nothing on the stick can start (rule #4). Proves: new risks the
day it is picked (R15, R21, R29 first). Waits on: the Windows path shipping.

## 23. A second installer family: beyond Fedora

Decided (2026-11-02, the owner): distro-agnostic, one installer family at
a time (`architecture.md`, "Linux releases beyond Fedora"). Bazzite's ISO
was measured 2026-11-07; its design was decided 2026-11-08 (`BAZZITE-DESIGN.md`).
Steps: record the release with `measure-release.py`; cut the seam, Fedora's
goldens unchanged; the unattended start and the key step on the rig; a real
machine (any order). Decided (2026-11-12, the owner): Ubuntu second (R40);
built, and held on the Aspire since 2026-11-15 (V18). Bazzite is what is left.
Proves: R40, R42, R45, V14, V16, V18. Stands: see [STATUS.md](STATUS.md).

## 24. The release picker: choose a Linux, then fetch it onto the stick

Decided (2026-11-07, the owner): early in the window the person picks a
Linux (Fedora, Bazzite, Ubuntu); the window downloads that one release,
checks every byte against its measured entry in `data/releases.json` and
writes it to the stick. One release per stick, offered only if the scan
finds it startable, before the last click. Decided (2026-11-08, the
owner): Fedora alone first, Bazzite once V16 holds; the program is already
on the stick. Built 2026-11-08; Ubuntu offered since 2026-11-13.
Proves: R44, V17, R31, R34, V12, V14. Stands: see [STATUS.md](STATUS.md).

## 25. NVIDIA's own driver, installed for the person

Decided (2026-11-25, the owner): Ubuntu installs it from the stick during
the install, for a card the stick has a driver for; built 2026-11-25.
Decided (2026-11-24, the owner): on Fedora, settle-in offers it at first
start, never by itself (it asks first: 2026-11-25, in R47). It fetches and
builds it (RPM Fusion; the internet is needed), makes the key, and shows the
one firmware screen where a person approves it; the next start checks the
driver loaded. The key step is Bazzite's, built once. Ubuntu's half held
on the Aspire 2026-12-02. Waits on: Fedora's step, built. Proves: R47, R10, R42, V16. Stands: see [STATUS.md](STATUS.md).

## 26. Missing drivers: find them, and offer to get them

Decided (2026-11-25, the owner): the kit needs a way to scan for drivers a
computer is missing and to let the person pull them. Every chip the scan
finds gets an action per Linux: nothing needed, from the stick, fetched at
first start when the person says yes, or refuse. NVIDIA (item 25) is the
first slice; each action needs a cited source and a real machine. Waits
on: item 25. Proves: R47. Stands: see [STATUS.md](STATUS.md).

## 27. Windows' unmovable files: be ready for them

Files Windows will not move have cut the shrink on both real machines: the
Aspire (four different files over runs 4 to 8) and the G16 (1.6 of 132 GB
free, 2026-12-04). The owner (2026-12-04): the project must be ready for
them. To do: measure the G16 after the ladder; record every file a machine
names, so the commonest ones get steps first; a step for `$Mft::$BITMAP`
or a plain refusal that names it. The scanner's words: done 2026-12-04.
Proves: R18, V4. Waits on: reports from more machines. Stands: see
[STATUS.md](STATUS.md).

## 28. The programs screen as a table, with links for this Linux

The owner, 2026-12-06: the "your programs" screen is hard to read. A table,
one row per program: a download link where this Linux has a version, "no
Ubuntu support, alternative required" (this Linux's name) where it has not.
Links per Linux: Ubuntu has no Flatpak, so Flathub links fail there ([log](log/2026-12.md#2026-12-06-later-the-g16-converted-ubuntu-beside-windows-and-the-owners-word-on-settle-in-r13-r18-r20-r28-r43-r47-v2-v8-v10-roadmap-items-27-and-28)).
Proves: R28. Stands: see [STATUS.md](STATUS.md).

## 29. A live driver report: what this computer runs, and how it is doing

Next, one of the big ones (the owner, 2026-12-06): on the G16 nothing shows
how NVIDIA's driver, the keyboard or the speakers are doing. A live scan in
settle-in, any time from the menu: each device, the driver and firmware it
runs, and whether that is the one the scan expected for this machine. Its
captures feed the corpus (rule #5). Proves: R28, V2. Stands: see
[STATUS.md](STATUS.md).

## Decisions owed

The owner's open calls, one line each, naming what waits on them. When one
is decided, the dated line goes in its home and the item here is removed.

- R30 after the guided stick left (item 20, 2026-10-17): close it on the
  walk-away's evidence (R33), or keep it open for the licence and key
  clauses it still names.
- Whether R34's release check (held on the Aspire 2026-10-04) meets R11's
  closing clause, or R11's wording still promises more than it verifies.
- R8's closing clause named a download step, and R4's a clean-slate stick
  gate; both left the code on 2026-11-26. Close them, or what replaces each.
- R12's "What" still describes imaging a disk, a design that is gone; the wording.
- The words shown to people are drafts awaiting approval: the erase
  launcher's "If you change your mind later", `UPGRADE.exe`'s screens (R31),
  the go-back screen, its Wi-Fi sentence, the SSH line, "Your programs" (R30, R33),
  the picker's and the download's (R31, R44).
- The pull: a folder changed in Windows since `evaluate` is refused for good (R8); the stick's key kept (R13).
- Whether a wimlib-made `install.swm` split installs cleanly with Secure
  Boot on (R30).
- What the way back does on a machine with no firmware product key, where
  Windows Setup stops at its key page and walk-away breaks (R33).
- The shape of a table of machine models and generations, the thing
  hundreds of supported models will need: waits on enough real captures to
  see what the rules look like (R32; `data/README.md`).
- Whether the return step may treat a Windows start the firmware chose (its
  own boot menu, F12, or a BootNext) as InsydeH2O's symptom and put shim in
  Windows' slot, or must ask, or wait for a second sign (R21; log 2026-10-27).
- How the stick writer tells two serial-less sticks apart, which share one
  `UniqueId` in the same port: the size and the planned partitions and
  labels, or a refusal (R16; log 2026-10-27).
- Whose one-click test results count (item 21): whether a pass from an
  unknown contributor can mark a model as working, or only one from an
  approved developer or a second run that agrees (rule #1; R9).
- Ubuntu (item 23, V18): `/boot` apart, as built (`architecture.md`, "Linux releases beyond Fedora").
  Where Bazzite's ISO copy is kept (R42, V16).
- How the kit reaches a person's stick (item 24, R44).
- Reclaim (R41, V15; log 2026-11-18): V15 calls an unaccounted slot a refusal, the code keeps the slot;
  the clock back to UTC once Windows is gone (R36 says "may"); the words of its typed sentence and its screen.
- Who owns `shutdown /g` (Automatic Restart Sign-On), named in
  `architecture.md` as a courtesy to add later (R24).
- What the person sees after Convert's restart. Decided 2026-09-27 (R31):
  the window "must reopen after the restart"; since item 20 only the
  developer's Verify flow does, and Convert leaves it to the prologue.
  Reopen Convert too, or amend the decision (R31, V12).
- WSL files (the owner, 2026-12-06): they sit in a disk image outside the
  six folders. Offer them in the pull, or say plainly they stay behind.
