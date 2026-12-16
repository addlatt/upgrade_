# Known risks

This project has one asset: people can trust what it tells them. A scanner
that says "probably fine" and is wrong is worse than no scanner at all,
because the person believed it and lost their data.

So this file keeps the things we have not yet proven in plain sight, even
when that is uncomfortable. Each risk says what it is, what would really
happen if it is real, what has been decided about it, what would close it,
and where it stands today. Nothing here is closed by a good argument. Only
evidence closes a risk: a primary source (the original document, such as a
vendor datasheet or the kernel's own code) or a real machine (CLAUDE.md,
rule #2). The story of how each one got where it is lives in `docs/log/`,
one dated entry per event; a risk links to its entries and keeps none of
the narrative itself. Where everything stands at a glance is
`docs/STATUS.md`.

Severity, the second-last word of every heading:

- **critical**: can give a confidently wrong answer on the very thing the
  tool exists to do, or can destroy someone's data
- **high**: wrong advice, or a part that fails silently
- **medium**: worse output, or a defect people would notice and report
- **low**: fragile inside, likely to become a bug later

State, the last word of every heading (the same five words as STATUS.md):

| State | Bar | Means |
|---|---|---|
| `planned` | `[#...]` | designed, nothing built |
| `built` | `[##..]` | code exists, never run against anything |
| `held-on-rig` | `[###.]` | passed on the rig (VMs, spoofed hardware); plumbing only |
| `held-on-machine` | `[####]` | passed on a real machine, at least one row |
| `closed` | `[####]` | the closing clause is met; the row that met it is named |

`[FAIL]` is a flag, not a state: a real failure that is still in the record.
`held-on-machine` on one machine is one data point, and the risk says so
when the matrix is still owed. Between two states, a risk carries the lower
one (CLAUDE.md, rule #1).

A few words used all through this file: **the rig** is our test bench of
virtual machines (Hyper-V and QEMU); a pass there proves the moving parts
connect, and is not a real machine. **`pass-plumbing`** is the result word
for that, and never closes a real-hardware question (CLAUDE.md rule #5).
**A row** is one line in a results file under `docs/validation-results/`;
"line N" counts as an editor shows it, with line 1 the header. **The
Aspire** is the Acer Aspire A515-51G, the laptop most physical rows come
from; **the G16** is the ASUS ROG Zephyrus G16, the development machine.

# Open

## R1: VMD detection has never fired · critical · held-on-rig

**What.** Some Intel machines run their disk through Intel RST (Rapid
Storage Technology) or VMD (Volume Management Device), storage modes that
can hide the disk from a Linux installer. The scanner's flagship check (the
README's "single most common false 'Linux won't install'") is meant to
catch this. `Test-UpgStorageMode` uses three signals: the PCI ID list in
`data/devices/storage.json`, matched to the kernel's `vmd.c` table; the `iaStorVD`
service (the VMD generation of the RST driver); and an Intel controller
declaring PCI RAID class `CC_0104`. RST software on an AHCI controller warns (R7).

**If real.** A false GREEN on the highest-stakes check. The person backs up,
wipes, boots the installer, and it shows no disks at all: the exact failure
the tool promised to prevent, with Windows already gone. The first ID list
had three wrong IDs and missed the whole 2015-2020 pre-VMD RST family.

**Decided (2026-09-15, the owner):** two full runs of the both-modes flow
on the Aspire is enough of an owner's time; the RAID row there is skipped
unless a one-minute F2 look finds the SATA Mode option.

**Closes when.** The ID list is checked against a primary source (Intel
datasheets, the kernel's `drivers/pci/controller/vmd.c` ID table, or
linux-hardware.org probes from RST-enabled machines), **and** the check
fires correctly on at least one machine with RST enabled.

**Where it stands.** `[###.]` held-on-rig. The desk half is done (IDs
checked against `vmd.c` and pci.ids, 2026-08-22). The RED path has fired
only on a spoofed `8086:9a0b` on the QEMU rig
(`corpus/vm-qemu-q35-vmd-spoof-9a0b.json`): plumbing, never evidence
(rule #5). On real Intel RST silicon only the AHCI direction exists: the
Aspire, `v5-controller-mode.csv` line 2, `warn-rst-on-ahci`, plus lines 7
to 10 from the one-click both-modes flow (`RUN-STORAGE-MODE.cmd`), whose
two runs never reached the firmware setup (Acer's InsydeH2O ignores
boot-to-setup). Owed: one RST or VMD machine scanned to `[FAIL]`, RED. Log:
[desk check](log/2026-08.md#2026-08-22-vmd-ids-checked-against-primary-sources-r1),
[spoof](log/2026-08.md#2026-08-26-the-level-3-vmd-spoof-fired-on-the-qemu-rig-r1-v5),
[AHCI row](log/2026-08.md#2026-08-27-the-negative-direction-on-real-intel-rst-silicon-r1-r7-v5),
[one click](log/2026-09.md#2026-09-13-the-one-click-both-modes-harness-built-and-fired-on-the-rig-r1-v5-r24),
[Aspire runs](log/2026-09.md#2026-09-15-two-physical-runs-of-the-both-modes-flow-on-the-aspire-r1-v5).

## R2: Two-machine test corpus · high · built

**What.** Everything tested end to end was tested on two laptops: the ASUS
ROG Zephyrus G16 (Ryzen AI 9 HX 370, RTX 4060, MediaTek MT7925), where the
scanner was built, and the Acer Aspire A515-51G, which has run the
conversion. Every `fail` path is synthetic: run only by `-SelfTest` with
made-up check objects. Not yet tested on real hardware: Broadcom Wi-Fi
refusal, ARM refusal, free-space refusal, MBR partition-limit warning, the
BitLocker-enabled path, cloud-only placeholder detection (R8), and every
vendor quirk.

**If real.** Unknown. That is the problem: for most of the code we have no
evidence either way.

**Closes when.** Reports exist from a spread of machines: at least one Intel
laptop, one with Broadcom Wi-Fi, one pre-2015 machine, one with BitLocker on,
one Surface. This is the best single argument for shipping the scanner early
and asking for reports.

**Where it stands.** `[##..]` built. The scanner has `-DumpMachine` (a
hardware-only capture), and `-SelfTest` replays every curated capture in
`evaluate/windows/corpus/` through the pure detection checks, so a machine
met once stays tested forever (rule #5). The corpus holds the G16, the
Aspire (the one Intel laptop) and one synthetic VMD spoof. The spread above
does not exist, so the mechanism counts as built, not held.
[log](log/2026-08.md#2026-08-22-the-capture-mechanism-and-corpus-replay-r2)

## R4: Scanner and converter contradict each other · medium · built

**What.** The scanner's free-space check once said "Not enough free space
to install Linux **alongside** Windows", with 25/60 GB dual-boot thresholds
(`Test-UpgDisk`), while the converter listed dual-boot as a non-goal and
replaced Windows entirely (first through an external-drive design since
removed, now through the USB-only paths). The module split puts the scanner
inside `evaluate`, which owns all refusals; that fixed who owns the gate,
not what it says.

**If real.** The scanner answers a question the product no longer asks. A
person passes the free-space check, starts the converter, and is refused for
a reason the scanner never mentioned.

**Decided (2026-08-19, the owner):** the scanner keeps two personalities in
one codebase. Standalone, it is a general advisory tool that recommends
across distributions. Embedded, it is the converter's `evaluate` mode, with
the converter's own gates. The free-space check survives with a new meaning
under the USB-only design: shrinkable space gates the safety-copy path, and
stick capacity gates the clean-slate path.

**Closes when.** Both sides reflect the decision in words and in numbers.
The scanner informs; `evaluate` gates. The clean-slate gate needs the
harvester's folder sizing to answer "does your data fit an N GB stick",
which the scanner alone cannot work out.

**Where it stands.** `[##..]` built. The words were fixed 2026-08-22:
`Test-UpgDisk` reports `Disk in use` (info) and `Room to keep Windows`
(from `Get-PartitionSupportedSize`), nobody is told to buy an external
drive, and low free space is no longer RED. That removed the dangerous
contradiction, which is why the severity came down to medium. The numbers
side was the folder map's stick-fit gate (2026-09-26; R5, R6), measured on
the G16 and the Aspire (`harvest-folder-map.csv` lines 2 to 4). Its refusal
never fired on a physical job, and it left the code on 2026-11-26 (the
owner): no path puts files on the stick, so the closing clause's
clean-slate gate has nothing to gate.
[log](log/2026-08.md#2026-08-22-the-scanners-disk-wording-reworked-r4)

## R5: Single-user assumption · high · built

**What.** The harvester (`upgrade-harvest`) collects only the current
user's folders and account details.

**If real.** A family computer with three accounts moves one and silently
leaves the other two behind. The conversion reports success. The other two
people lose everything, on a machine that no longer has Windows on it. This
is a data-loss bug aimed straight at the "anybody can do this" audience,
who are the most likely to share a machine.

**Closes when.** The harvester lists all local profiles, sizes them, and
either moves all of them or refuses multi-user machines outright. Refusing
is an acceptable v1 answer. Silently moving one is not.

**Where it stands.** `[##..]` built (harvester 0.3.0, job writer 0.10.0,
2026-09-26). The folder map lists every other profile on the machine
(local, domain and Microsoft Entra; `Win32_UserProfile`, not special). A
keep-Windows job says plainly that their files are not in it, and
`settle-in`'s reclaim refuses while they are on the disk (R41). The job
writer's refusal of a clean-slate job on such a machine left with the
forced clean slate (2026-10-17, roadmap item 20): an erase the person chose
is not refused for other accounts and does not name them. The job writer
also refuses an elevated run under another account, comparing the
elevated SID with the desktop owner's. Measured on the G16 (0 other
profiles) and the Aspire (1), `harvest-folder-map.csv` lines 2 to 4; the
refusal itself has not fired on a real machine. Owed: whether a Windows
leftover such as `defaultuser100000` (found on the Aspire, 2026-09-26)
should count; see R26's measurement.
[log](log/2026-09.md#2026-09-26-other-profiles-in-the-folder-map-and-the-wrong-account-refusal-r5)

## R6: Truncated sizing undersizes the backup · medium · built

**What.** `Get-HarvestFolderStats` stops at 250,000 files and sets
`Truncated=$true`. The backup estimate is then too low. A sibling found
while fixing it: `Get-ChildItem -Recurse -ErrorAction SilentlyContinue`
silently skips a sub-folder Windows will not list, and the prologue's
staging copies with the same call, so those files would also be left off
the stick.

**If real.** The path gate and the gap report are worked out from a number
that is too small. A machine is steered onto the clean-slate path with files
that do not really fit the stick. That is found out at staging, or worse,
trusted.

**Closes when.** The Phase A UI treats `Truncated` as a hard blocker rather
than a note, or sizing is made exact for the folders that feed the estimate.

**Where it stands.** `[##..]` built (job writer 0.10.0, 2026-09-26). The
job writer refuses any folder that hit the cap, and any folder the
harvester counts as `Unreadable` (with the first paths). Checked on real
Windows PowerShell 5.1 (the G16): a recursive listing does not follow
junctions or directory symlinks, and does walk OneDrive's cloud
directories. Self-tests use a real junction and a real folder with a deny
rule. On the G16 and the Aspire the unreadable count was 0 in all six
folders (`harvest-folder-map.csv` lines 2 to 4), so neither refusal has
fired for real.
[log](log/2026-09.md#2026-09-26-the-truncation-refusal-and-the-unreadable-folder-sibling-r6)

## R7: Broadcom vendor fallback over-refuses · medium · planned

**What.** The vendor fallback returns `fail` for *every* Broadcom device it
does not recognise (`Get-UpgWifiVendorFallback`, `14e4`).

**If real.** Some Broadcom parts work well enough with `b43` or `brcmfmac`.
We tell those people their machine needs a new card. Over-refusal is the
safer way to be wrong, but "refuse by default" is meant to mean *refuse when
we don't know*, not *claim a failure we haven't shown*.

**Closes when.** The fallback tells "known bad" apart from "unknown
Broadcom, bring a USB Ethernet adapter just in case", and common working
Broadcom IDs are added to the exact-match table.

**Where it stands.** `[#...]` planned. Nothing built, and no Broadcom
machine has been scanned (R2). The same shape of guard, warn instead of
fail when the evidence is incomplete, is what R1 uses for an RST driver on
an AHCI controller, and it has one real row (`v5-controller-mode.csv` line
2, `warn-rst-on-ahci`). No log entry yet.

## R8: Cloud-only detection positive path untested · medium · built

**What.** OneDrive can keep a file "online-only": on disk there is just a
placeholder (a stub with the name and size, but no contents). Detection
checks `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` and `FILE_ATTRIBUTE_OFFLINE`.
On the G16 and the Aspire it finds 0, and separate checks confirm there are
none, so the code has run and never found anything for real.

**If real.** OneDrive placeholder files copy as empty. The person's photos
seem to move across and are 0 bytes on the other side, found out long after
Windows is gone. `settle-in` pulls files by reading the mounted NTFS *from
Linux*, which has no OneDrive client, so a stub cannot be filled at pull
time, only copied empty.

**Decided (2026-09-26, the owner):** online-only files are not downloaded;
`settle-in` reconnects OneDrive. Their bytes already live in OneDrive, so
leaving them there loses nothing. The job records `cloud_files.result =
left-in-cloud` and the count per folder. The loss this risk names was only
ever copying the 0-byte stub as if it were the file.

**Decided (2026-11-26, the owner):** the download code leaves, unused since
the decision above (`git show 14c0e5a:evaluate/harvest/src/folders.rs`).

**Closes when.** The clause written here named a harness and a download
step that are both gone. What replaces it is the owner's call
(`ROADMAP.md`, "Decisions owed"). Until then the residue stands: a real,
signed-in OneDrive folder read by `settle-in`'s pull.

**Where it stands.** `[##..]` built. The download step was `pass-plumbing`
against a real Cloud Files API test provider on the rig and the G16
(`v8-materialize.csv` lines 4 and 5, 2026-09-08) before it was removed.
What protects a person now is `settle-in`'s pull, which copies no
placeholder (held on the rig, `v3-pull.csv` line 5, R43). Never tried: a
placeholder made by a real OneDrive client read from Linux, and whether a
work-or-school OneDrive (the Aspire's is a university's) lets a Linux
client sign in. Log:
[design](log/2026-08.md#2026-08-22-materialize-or-refuse-and-the-detection-arm-tested-r8),
[plumbing](log/2026-09.md#2026-09-08-materialization-built-and-its-plumbing-fired-r8-v8),
[in the job](log/2026-09.md#2026-09-26-online-only-files-recorded-in-the-job-and-left-in-the-cloud-r8).

## R9: No CI; dist can drift from source · medium · held-on-rig

**What.** The checks must run by themselves, not on one person's word.
`./port-check.sh` (every crate's tests, the frozen goldens, the schemas,
the data tables, the one click test's own cases, the layout and clippy)
and `./docs-check.sh` were run by hand before a pull request, and the kit
was built on the developer's machine. (CI, continuous integration, means
tests that run by themselves on every change.) `dist/upgrade-scan.ps1`,
which this risk first named, was deleted 2026-10-11.

**If real.** A contributor edits `data/devices/wifi.json` with a status
the checks do not know, or a pattern that does not read, and a kit built
from it carries it. A crate the check forgets is never tested: the
settle-in window's test was in neither `port-check.sh` nor `make-kit.sh`
(found 2026-11-01, in `port-check.sh` since 2026-12-16).

**Closes when.** A GitHub Action runs `./port-check.sh` on every PR, and
every crate in the tree is in it.

**Where it stands.** `[###.]` held-on-rig. `checks.yml` runs both checks
on every pull request, all 14 crates in it; its first run passed. GitHub
does not yet refuse a merge on a failed check, and closing is the owner's
call ([log](log/2026-12.md#2026-12-16-the-code-is-held-to-a-standard-and-the-checks-run-on-github-r9-r32)).

## R10: NVIDIA detection matches rendered display text · low · planned

**What.** `Get-UpgRecommendation` decides whether NVIDIA is present with
`$_.Detail -match 'NVIDIA'` across all checks. It matches formatted output
rather than structured data.

**If real.** Not wrong today. But `NVIDIA High Definition Audio` exists as a
device on the test machine. The moment any check prints device names into
`Detail`, distro recommendations change silently.

**Decided (2026-11-24, the owner): on a computer with an NVIDIA graphics
chip, Ubuntu is the picker's first choice.** Ubuntu signs NVIDIA's driver and
carries it on its disc, so its installer sets it up offline with Secure Boot
on, since 2026-11-25 only for a card the stick has a driver for (R47). Fedora's needs
a key approved by hand at the next start (as R42), which is not built, so
Fedora runs the chip on the open driver. Nothing is chosen for the person,
and a release the computer cannot start is never first. This raises the
stakes of a wrong match from a line in a report to the order of the picker,
so the window reads the `Graphics` check alone, never every check.

**Closes when.** Checks carry a structured vendor field and the
recommendation reads that instead of display text.

**Where it stands.** `[#...]` planned for the scanner. The window's own read
and the first choice are built, untried:
[log](log/2026-11.md#2026-11-24-with-an-nvidia-chip-ubuntu-is-the-first-choice-the-owners-decision-r10-r31-r42-v18-roadmap-items-23-and-24).

## R11: Secure Boot check verifies nothing · low · planned

**What.** The check reports `ok` when Secure Boot is on and lists distros
known to work. It never confirms that this firmware will accept the *chosen*
distribution's shim (the small signed loader that lets Linux boot with
Secure Boot on).

**If real.** A GREEN Secure Boot line on a machine whose firmware refuses
the kit's boot files; the person finds out at the first Linux boot.

**Closes when.** The converter checks the target's signed shim against the
machine before committing, or the check's wording drops the implied
promise.

**Where it stands.** `[#...]` planned, on this risk's own words. Related
and built elsewhere: R34's release check (scanner 0.5.0, job writer 0.17.0)
judges whether the machine's Secure Boot still accepts a release's boot
files and refuses one that cannot start, held on the Aspire 2026-10-04.
Whether that meets this clause, or the check's wording still promises more
than it verifies, is for the owner to say. No log entry yet.

## R12: Code signing and antivirus · critical · planned

**What.** The finished converter runs as administrator, reads BitLocker
recovery keys, exports Wi-Fi passwords in plain text, images a disk, and
rewrites boot settings. In behaviour, that is an exact match for an
infostealer (malware that steals passwords) followed by ransomware. The
prologue also registers a SYSTEM startup task and an HKLM `RunOnce` entry
to resume with nobody signed in: textbook signs of malware that wants to
survive a restart. That exposure is R24's, with its evidence there.

**If real.** Unsigned, SmartScreen shows "Windows protected your PC" and
Defender may quarantine it outright. The target person (non-technical,
careful, warned their whole life about exactly this) stops there for good.
No amount of interface work makes up for it.

**Closes when.** An OV or EV code-signing certificate is obtained (it needs
a legal entity and a few hundred dollars a year), releases are signed and
reproducible, and the binary is sent to Microsoft's malware-analysis portal
for allowlisting. Start early: reputation builds with elapsed time and
number of installs, so the certificate is worth having before there is
anything to sign.

**Where it stands.** `[#...]` planned. No certificate, no signed release,
nothing sent to Microsoft. Reproducible builds, the half that does not need
a legal entity, are R14's. V6 is the calendar.
[log](log/2026-09.md#2026-09-13-the-prologues-startup-task-adds-to-the-antivirus-exposure-r12-r24)

## R13: The USB becomes a credential store · medium · built

**What.** `evaluate` writes secrets to the stick so the Linux side can use
them: Wi-Fi passwords in plain text (to recreate connections) and, under
the keep-Windows default, the **BitLocker recovery key** (so `settle-in` can
unlock and read the Windows partition). On the keep-Windows path the key is
needed later, by `settle-in`, for the file pull, so the stick's credential
area can only be wiped after that pull finishes, not at the end of cutover
(`architecture.md`, Contracts).

**If real.** Anyone who picks up the stick has the person's home and work
Wi-Fi, and worse, the key to their still-intact encrypted Windows disk.

**Decided (2026-09-26, the owner):** Wi-Fi passwords are harvested and
applied by `settle-in` on first startup (`architecture.md`, "The clock,
Wi-Fi and the old boot entry"). To shorten the time they sit on the stick,
the installer's last step moves them from the stick into a root-only folder
on the installed system and deletes them from the stick; `settle-in` applies
them and deletes that copy. Credentials on the stick then live from the
harvest to the end of the install (minutes, with the stick in the machine)
rather than until someone remembers to wipe it.

**Closes when.** Restricted file permissions on write, the credential wipe
at the correct (later) moment, and plain words to the person when they
choose what to do are built and verified, not just designed.

**Where it stands.** `[##..]` built, for the Wi-Fi half only. The
installer's move-and-delete step exists (`upgrade-installer outcome`
records `moved` and `removed_from_stick` in `outcome.json`), and the
Aspire's run 11 (2026-10-04) connected to Wi-Fi by itself, but no row in
this risk's record names the removal, so it is not held. The pull is built
and removes the BitLocker key when it ends. **Decided (2026-11-23, the
owner): after a copy of only some files the key stays on this Linux until
everything has come**, so it can sit there for as long as the person leaves
files behind. No row names the key's removal or its permissions yet.
[log](log/2026-08.md#2026-08-22-the-credential-wipe-moves-to-the-end-of-settle-ins-pull-r13)

## R14: Supply chain · medium · held-on-machine

**What.** A tool that runs as SYSTEM and repartitions disks is a valuable
target for attackers. A release is a build, a signature and the credential
that makes the signature; each is a place to tamper.

**If real.** Whoever tampers with a release binary owns every machine that
runs it.

**Decided (2026-10-08, the cut-over):** the Rust programs on the stick are
built reproducibly. One pinned toolchain (`rust-toolchain.toml`: rustc
1.93.1; zig 0.13.0 and cargo-zigbuild 0.23.4 for the Windows link),
`--locked`, symbols stripped, one codegen unit, source paths remapped. The
kit's manifest carries each program's sha256 and the toolchain line, and
`rebuild-check.sh` rebuilds from a fresh clone and compares, one row per
program in `docs/validation-results/r14-rebuild.csv`.

**Closes when.** Releases are reproducible, signed and checksummed, and the
release process does not depend on a single unprotected credential.

**Where it stands.** `[####]` held-on-machine for the reproducible half:
at commit `4b21dc3` all five programs came out the same bytes from a fresh
clone (`r14-rebuild.csv` lines 22 to 26, `same` = `y`, 2026-10-09), after
four runs that each found one more thing leaking into the bytes (the PE
link timestamp, a stale relink, path dependencies hashed by absolute path).
Signing and the release credential are not started; the certificate is
R12's. A workflow builds the kit on GitHub's machines and drafts a
release (`.github/workflows/kit.yml`); `v0.1` (2026-12-13) is the first,
unsigned, with the owner's GitHub account the one credential behind it.
[log](log/2026-10.md#2026-10-09-the-rebuild-checks-five-runs-r14)

## R15: The one-time UEFI boot handoff may not fire on other vendors' firmware · critical · held-on-machine

**What.** Walking away rests entirely on one command,
`bcdedit /set {fwbootmgr} bootsequence`, booting the stick exactly once. It
asks the firmware (the machine's built-in startup software, UEFI) to start
from the stick on the next boot only. Vendor firmware is creative about
removable-media entries: some ignore `bootsequence` for USB devices, some
re-scan and lose the entry.

**If real.** Harmless but total. The machine boots Windows and the person
concludes the tool did nothing. The product's core mechanism silently
doesn't exist on some share of hardware, and we don't know how big that
share is.

**Closes when.** The spine spike (build order step 0) passes in a VM and on
physical machines from at least three vendors.

**Where it stands.** `[####]` held-on-machine, one vendor. The Acer Aspire
A515-51G (InsydeH2O V1.21, Secure Boot on, BitLocker off) ran the one-click
flow (`RUN-TEST.cmd`, harness 0.3.0): the firmware booted a real USB stick
once through signed shim and GRUB, no key pressed, and came back to
Windows. `v0-handoff.csv` line 11, `fired-once` (2026-09-08), and again
line 12 (2026-09-12). The rig holds the fail-safe halves: `NoFile` ->
`ignored` on QEMU (line 4) and `SecureBootUnsigned` -> `ignored` under real
Secure Boot on Hyper-V (line 5). The Hyper-V BitLocker rows fired with no
recovery prompt even without suspension (lines 6 and 7), so the prologue
suspends as the cautious default, not because the handoff needs it. Owed:
Dell, Lenovo and HP; the fail-safe rows on real firmware; a physical
BitLocker row (whether any vendor firmware measures the attempted one-shot
into a sealed PCR). Log:
[QEMU leg](log/2026-08.md#2026-08-23-the-handoffs-vm-leg-fired-on-the-qemu-rig-r15-v0),
[Hyper-V leg](log/2026-08.md#2026-08-30-the-handoffs-hyper-v-leg-fired-rows-3-5-6-r15-v0),
[harness 0.2.0](log/2026-09.md#2026-09-07-handoff-harness-020-before-the-first-physical-row-r15-v0),
[one click](log/2026-09.md#2026-09-07-handoff-harness-030-the-one-click-flow-vm-leg-fired-r15-v0),
[the Aspire](log/2026-09.md#2026-09-08-the-first-physical-machine-fired-the-handoff-r15-v0-r21).

## R16: Stick authoring can write the wrong device · critical · held-on-machine

**What.** `evaluate` writes the live image with raw `\\.\PhysicalDrive`
writes, straight onto the device, and the person may have other USB
devices plugged in. `Write-UpgradeStick.ps1` chooses the target by a pure
function over every attached disk. A disk is chosen only if it is on the
USB bus and not HDD/SSD media (an enclosure is somebody's backup), is not
the system or boot disk, is the one disk carrying the `-Target` unique id,
is the size the person was shown, is online and writable, and the person
types its label (never a bare "yes"). Disk numbers are not accepted. Right
before `Clear-Disk` the target is found again by unique id from a fresh
list, and every file written is read back against `SHA256SUMS`.

**If real.** The tool destroys someone's data *before* the commit line.
That is the one failure the whole architecture exists to prevent, done by
the part that promised to be safe.

**Decided (2026-10-27, the owner):** the kit works on the cheap sticks
people own, not only branded ones. A stick that drops off USB, has no serial
or reports a placeholder maker ID is the case to design for; a stick that
cannot be verified is still refused (rule #1).

**Closes when.** The physical write row: several sticks **and a USB hard
drive attached at once**, `-Write` pointed at one stick. That one is
erased, written and verified, and every other device is untouched. A VM
cannot run it (no USB emulation; every VHDX is refused for its bus first).
That row is exactly the rule-#5 residue.

**Where it stands.** `[####]` held-on-machine, one device at a time. The
refusal matrix (lines 2 to 7, 13, 14); `upgrade-stick` 0.2.0's first write
(2026-10-27, line 18), after three defects found on the Aspire's stick and
fixed; and the Aspire's own writes under the one click manager since
2026-11-18 (lines 22 to 46, the last `verified` = y, one a refusal of a
wrong label). Owed: the several-devices write; a second device class; a
drop mid-write as a pause and a resume; an identity for serial-less sticks,
which share a `UniqueId` in one port. Log:
[built](log/2026-09.md#2026-09-08-the-stick-writer-built-and-the-refusal-matrix-fired-r16),
[first write](log/2026-09.md#2026-09-13-first-physical-stick-write-r16),
[the Rust writer's](log/2026-10.md#2026-10-27-the-one-click-test-built-and-held-on-the-rig-all-nine-stages-the-aspires-stick-died-roadmap-item-21-r9-r16-r17-r21-r27-v1b-v9-v13).

## R17: Counterfeit or failing flash as the sole data carrier · high · held-on-machine

**What.** On the clean-slate path the stick is, for a while, the only copy
of the person's files. Counterfeit sticks lie about their size and silently
throw away writes. Cheap flash fails without warning. Only the clean-slate
path (opt-in, or the full-disk fallback) puts user data on the stick; on
the default keep-Windows path the files never leave the internal disk, so
fewer people are exposed than when this was written.

**If real.** Files checked as "staged" do not exist, found out after the
wipe. The impact stays high.

**Closes when.** The cutover's read-back checksum check (which runs before
the commit line, while Windows still exists) is built as a hard gate (done)
and shown to catch a known-counterfeit stick.

**Where it stands.** `[####]` held-on-machine for the gate; the counterfeit
half untried. `upgrade-installer verify` (the kickstart's `%pre`) reads the
chosen desktop image back against the stick's own `SHA256SUMS` before
anything is decided; in install mode a mismatch refuses (exit 23). It also
records the stick's read speed, the honest basis for the time estimate. On
the Aspire the 2.6 GB KDE image read back byte-identical at 22.6 MB/s
(`v1-live-boot.csv` line 5, `pass-plumbing`, 2026-09-12). The same stick
dropped off the G16's bus twice that morning under a steady 5 GB write
(Windows event 51): a loose connection, and exactly how a failing stick
looks. Owed: a known-counterfeit stick, and the same read-back over staged
files. Log:
[gate](log/2026-09.md#2026-09-09-the-read-back-gate-exists-r17-v1),
[read-back](log/2026-09.md#2026-09-12-first-physical-read-back-on-the-aspire-r17-v1).

## R18: Windows shrink headroom is unmeasured · high · held-on-machine

**What.** To keep Windows we shrink its partition. Files NTFS cannot move
(the MFT, System Restore's storage, the pagefile, hiberfil, the change
journal) cap the shrink far short of the free space: glued books on a shelf.
The scanner measures that floor by two read-only paths, elevated only; the
prologue re-measures after each rung of its ladder (hibernation and the
pagefile off with one restart, restore points and the journal with consent).

**If real.** Keep-Windows is offered to machines that cannot deliver it; the
prologue stops late, after the person confirmed, which kills walking away.

- **Decided (2026-09-08, the owner):** `evaluate` never repairs; the prologue
  clears a dirty flag as reversible prep, behind four guardrails, then forks.
- **Decided (2026-09-13, the owner):** a bad-block event on C:'s disk is RED,
  no override; volume health reads `Get-Volume` and the Chkdsk events.
- **Decided (2026-09-17, the owner):** Windows' own "repair queued" statement
  (`Get-Volume`, NTFS event 98) is a fact beside the dirty bit, same consent.
- **Decided (2026-09-20, the owner):** an event 98 is history once a check
  completed after it; a floor pinned by hiberfil or pagefile keeps the fork.
- **Decided (2026-09-20, the owner):** the Aspire keeps its dying SSD as the
  bad-conditions machine; its rows never stand in for a healthy drive.
- **Decided (2026-09-20, the owner):** restore points in the way are deleted,
  with consent (`fork.restore_points_consented`).
- **Decided (2026-09-22, the owner):** the change journal in the way is
  deleted, with consent (`fork.usn_journal_consented`), and created again.

**Closes when.** The gate uses the shrinkable number, measured on fragmented
real disks with the mitigations applied, and V4's Pass line (the share of
elevated machines that can) is answered by more machines than one.

**Where it stands.** `[####]` on one machine, and the answer was no: the
Aspire's old Windows, runs 4 to 8 (`r18-prologue.csv` lines 8 to 12, all
stopped), best 9.5 of 25 GB, three runs naming three different last unmovable
files; keep-Windows was refused there, correctly. The fresh Windows 11 the way
back installed shrank with room to spare (line 16, 2026-10-10; line 18,
2026-10-11, 238.2 to 213.2 GB, both `pass-plumbing`). Owed: V4's rate from
more machines; the pagefile read back; a way to move `$Mft::$BITMAP` ([log](log/2026-09.md#2026-09-26-the-aspires-eighth-run-the-first-physical-job-with-the-folder-map-row-12-r18-r25));
the G16's number with the pagefile off ([its first run stopped at 33.2 GB, the pagefile never turned off](log/2026-12.md#2026-12-06-the-g16s-first-conversion-stopped-at-the-shrink-three-faults-found-in-the-prologue-r18-r24-r31-v4-roadmap-item-27-prologue-047)).

## R19: cryptsetup BITLK read is a new trust dependency · medium · held-on-rig

**What.** On the keep-Windows path `settle-in` reads the kept BitLocker
volume from Linux through `cryptsetup` BITLK, unlocked with the harvested
recovery key, and copies the person's files into Linux. Reframed 2026-08-22:
the read happens with the person present, after the new Linux works, with
Windows intact as the backup. Downgraded high to medium then.

**If real.** Edge cases (key protector types, XTS variants, used-space-only
encryption) stop the copy, which is recoverable: Windows is still there. The
real danger is reading wrong data, which then checksums as what was read.

**Decided (2026-09-01, the owner):** `settle-in` reads the kept volume
through ntfs-3g (FUSE, an ordinary program), never the in-kernel `ntfs3`,
which crashed five runs out of five on Fedora 42's install kernel. Reopen
only with a kernel gate that is itself evidence.

**Closes when.** Read-and-copy is checked against real BitLocker volumes
across Windows 10 and 11 defaults, both XTS-AES key sizes and used-space-only
encryption, with checksums made on the Windows side at harvest time so the
Linux side catches read corruption, not only copy corruption.

**Where it stands.** `[###.]` `v3-bitlk-read.csv` lines 2 to 16
(2026-09-01/02, the rig): three BitLocker variants read 2,850 of 2,850 corpus
files byte-identical through ntfs-3g; `ntfs3` rows read `guest-crashed` and
`mismatch` (lines 6, 8 to 10). Design inputs found: zero-byte system files
show as FIFOs (`lstat` first), app-execution aliases are reparse points, the
shrunk-size warning is normal, and the harvest must hash last. Residue: real
disks, Windows 11's BitLocker, 4Kn sectors, half-encrypted states. Owed: a
drive BitLocker really locks, read on a real disk. The pull is built and has
run on the Aspire (`v3-pull.csv` lines 8 to 15), but that drive is one
BitLocker keeps unlocked, so no key was used
([log](log/2026-09.md#2026-09-01-the-bitlk-reads-vm-leg-ntfs-3g-passes-ntfs3-crashes-r19-v3)).

## R20: Browser profile porting is assumed, not verified · medium · planned

**What.** The migration table promises that Chrome and Edge bookmarks,
history and extensions carry over by copying the profile folder. But cookies
and several other parts of the profile are encrypted with DPAPI (Windows'
per-user encryption), like the passwords. A version gap between the Windows
and Linux builds can make the browser reset or refuse the profile, and
extension state does not reliably survive a copy.

**If real.** "Your stuff silently didn't arrive": the project's worst kind of
failure, in the feature most people check first.

**Decided (2026-11-07, the owner):** only bookmarks move. Cookies,
passwords, history, extensions and whole profiles do not. Chrome and Edge
keep bookmarks in a plain JSON file and Firefox in its own database and
backups, none of it DPAPI-encrypted, so the claim narrows to: every
bookmark the Windows browser showed is in the Linux browser.

**Closes when.** Real Windows to Linux profile moves are checked for each
browser and version pair, and `evaluate`'s claims are narrowed to what the
evidence supports.

**Where it stands.** `[#...]` planted bookmarks only. The pull writes the
bookmarks as files to import; on the Aspire the counts held for planted
ones (`v3-pull.csv` line 8: Chrome 5, Firefox 3). Owed: real browsers, and a
bookmarks move per browser (Chrome, Edge, Firefox) into the Linux browser,
counted on both sides ([log](log/2026-11.md#2026-11-07-the-file-pull-is-back-keep-windows-only-an-app-list-bookmarks-only-r8-r13-r19-r20-v3-v8-v10-roadmap-items-2-3)).

## R21: Installing alongside a shrunk Windows may not leave Windows bootable · critical · held-on-machine

**What.** The default path installs Linux into the freed space and must leave
the shrunk Windows bootable: Windows is the rollback and the source of the
files. With Secure Boot on that means the Windows ESP reused without a
format, shim and GRUB fitting an ESP of often 100 MB, `bootmgfw.efi` kept,
GRUB listing Windows, and the firmware starting Linux with nobody there.

**If real.** A conversion whose kept Windows will not boot: no rollback, no
file source, and the person was told they had both. Trust-ending.

**Decided (2026-08-30, the owner):** shim stays in `EFI/Boot/bootx64.efi`
while Windows is kept; the prologue snapshots the ESP and the `Boot####` set;
`%post` re-creates the Windows entry, puts Linux first, checks `bootmgfw.efi`
and `grub.cfg`; `evaluate` wants 32 MiB free on the ESP. Re-taking: R22.

**Decided (2026-10-10, the owner):** shim in Windows' slot on firmware that
ignores operating-system entries (Acer's): `bootmgfw.efi` moves aside as
`bootmgfw-kept.efi`, shim takes its name, GRUB chainloads the kept name;
applied only on evidence, reversible from the snapshot, re-applied by a guard
task after servicing. **Amended (2026-10-11):** GRUB's "Windows (kept)" entry
records the choice (kickstart 0.9.0) and a set flag stands the detector down.
**Decided (2026-10-12, the owner):** the rollback runs from the Linux side
(`settle-in rollback`): the order through efivarfs, the files from the stick's
snapshot, a marker the guard honours; the Windows-side tool stays as plumbing.

**Closes when.** Alongside installs are proven on real machines from several
vendors, Secure Boot on: Windows boots from the menu, GRUB lists it, the ESP
had room, and `bootmgfw.efi` is intact (its bytes, on slot firmware). Firmware
that cannot is steered to clean slate before committing.

**Where it stands.** `[####]` one machine, the product's own way
(`v2-install.csv` line 15, the Aspire, 2026-10-11, `pass`); the rig held the
return, servicing and the rollback (lines 12, 13; `r21-rollback.csv` line 5).
The Aspire's rollback (`r21-rollback.csv` line 6, `windows-not-direct`): a
`bcdedit` order change does not survive a restart there (`efibootmgr`'s does).
Kickstart 0.10.0's flag on the ESP and the Linux-side rollback both held on
the rig (`v2-install.csv` line 17). The slot needs GRUB beside shim (found with Ubuntu, 2026-11-15, prologue 0.4.5; `oneclick-runs.csv` lines 43 and 45, [log](log/2026-11.md#2026-11-14-to-2026-11-16-ubuntus-one-click-test-on-the-aspire-three-bugs-found-one-stick-on-the-way-back-r21-r22-r23-r33-r16-r36-v11-v12-v18-roadmap-items-21-and-23)).
Owed: Fedora through that slot, an update under the guard, other vendors ([log](log/2026-10.md#2026-10-12-late-the-rig-answers-again-the-linux-side-rollback-holds-on-the-rig-r21-r22-r36-v1b)).

## R22: Windows servicing re-takes the firmware boot order · medium · held-on-rig

**What.** On the keep-Windows path Windows stays installed, and Windows
Update's boot-file servicing registers the Windows Boot Manager entry again,
first in `BootOrder`. Seen on the QEMU rig (2026-08-27): one Windows session
that applied an update at shutdown was enough, and the next power-on ran
Windows with no GRUB menu. It can happen at any update for as long as Windows
is kept.

**If real** (it is; the question is how often on vendor firmware). The person
restarted into Windows once, an update ran, and the machine "went back to
Windows". Linux and the pulled files look gone. Nothing is lost, but the
person this project exists for cannot know that. Medium.

**Decided (2026-08-30, the owner):** `settle-in` installs a boot-time unit
that puts the Linux entry first again after a Windows session moved it; the
welcome screen names the firmware's boot-menu key; reclaim removes both.

**Decided (2026-10-10, the owner):** on firmware that ignores the Linux
entry (the Acer finding, R21), the answer is instead a `guard` startup task
in the kept Windows that re-applies shim in Windows' slot when servicing has
put Windows' own file back. An update then costs one Windows boot, not Linux.

**Closes when.** The unit is built, and a Windows update on a real machine is
followed by a Linux boot with no action from the person; and the physical
matrix says which firmware ignores the re-assertion.

**Where it stands.** `[###.]` the guard re-applied the arrangement on the rig
after the bench put Windows' file back over the slot (`v2-install.csv` line
13, 2026-10-10, history 0 to 1). On the Aspire it ran at every Windows start
of 2026-10-10 and 2026-10-11 with nothing to re-apply (line 15).
`settle-in`'s order unit is not built. Owed: a real Windows update under the
guard on the Aspire (the trigger, not only the response), the unit, the
matrix ([log](log/2026-10.md#2026-10-11-the-detector-fires-on-the-aspire-r36-the-product-way-r21-r22-r25-r36-v1b)).

## R23: The acknowledged-data-loss path exists · high · held-on-machine

**What.** Rule #1 has no override for a RED verdict. On 2026-09-13, after
the Aspire's SSD was diagnosed as failing (R18), the owner asked for a way to
go ahead anyway, and one was built, narrowly: a separate launcher
(`RUN-CONVERT-ACCEPTING-DATA-LOSS.cmd`) on which the person types, word for
word, *"I confirm that I understand the risks and could lose data"*. The job
writer then accepts a RED verdict only if every failing check is `Disk
health` or `Volume health`, and records `risk_acknowledgement` in `job.json`.
The prologue wants the same sentence and lifts exactly those two refusals.
Every screen and record says DATA LOSS ACCEPTED. The schemas refuse a
paraphrase, an empty override list, `identity` as an override, RED without
the block, and a repair on a non-Healthy disk without it. It never lifts an
identity mismatch, a moved or non-USB stick, legacy BIOS, an unknown
BitLocker state, RST/VMD, a failed image read-back, a failed ESP snapshot or
a schema-invalid job: their failure is "cannot work" or "wrong machine".

**If real.** The exception is how the first destroyed-photos incident
happens: the sentence pasted from a forum, or typed by the person whose
files are on the line because a tool called them overcautious. The
safeguards are the sentence itself (no short form, no flag), the loud
record, and this entry. The path is for machines whose files are already
copied off; the RED screen says so before the sentence.

**Decided (2026-11-14, the owner): one window, no second launcher.** The
RED screen offers the sentence only when every failing check is one it may
lift (window 0.5.0; no row yet). It costs a safeguard: the person meets the
offer without looking for it. What it lifts is unchanged
([log](log/2026-11.md#2026-11-14-one-window-the-data-loss-sentence-moves-to-the-red-screen-r23-v12-roadmap-item-4)).

**Decided (2026-09-13, the owner):** build it, that narrow; it does not widen.

**Closes when.** Never. It is a standing cost. What can change is its width,
and the rule is that it does not widen.

**Where it stands.** `[####]` in use on the Aspire since 2026-09-20, lifting
`disk-health` only since run 4: `r18-prologue.csv` lines 7 to 12, 15 and 16;
`v9-erase.csv` lines 11, 22, 30 to 32. Nothing has been lifted beyond the two
refusals. Its runs are logged under R18 and R27.

## R24: The walk-away resume: a SYSTEM startup task and a RunOnce entry · high · held-on-machine

**What.** The prologue restarts Windows at least once before the handoff
(the disk check, the pagefile re-measure) and must carry on with nobody at
the keyboard; the fork is chosen in advance in `job.json`. Until 2026-09-13
the resume was an elevated logon task, and every row that had fired had
someone signed in, so the walk-away half had never been tested.

**If real.** Two stakes that are not R18's. Defender or SmartScreen scores a
SYSTEM `AtStartup` task from an unsigned script plus an HKLM `RunOnce` value
as "survive a restart": if it removes them the conversion stalls at the
sign-in screen with Windows intact (a stall, not a loss; `-Resume` by hand).
And a SYSTEM task from a script under `ProgramData` hands the machine to any
user who can replace the script: `Protect-StateDir` locks the folder to
SYSTEM and Administrators and refuses to register the task if any Users
write permission survives, and the resume records the permissions read back.

**Decided (2026-09-13, the owner):** the resume runs as `NT AUTHORITY\SYSTEM`
at startup (`AtStartup`, `ServiceAccount`, `StartWhenAvailable`), polls for
the stick by volume id, records who ran it and whether a session existed,
and queues anything a person should read as a one-shot `RunOnce` notice.
Holding the person's Windows password for an automatic sign-in was refused.

**Closes when.** Probe rows from three more vendors, one BitLocker-on row,
one Fast Startup row, and no Defender detection across them. Or a signed
release (R12), after which the antivirus half no longer matters.

**Where it stands.** `[####]` `walkaway-probe.csv` line 3 (the Aspire,
2026-09-13, `resumed-unattended`: SYSTEM in session 0, 38 s after boot) and
line 5 (2026-10-10, the Rust prologue); on the product path the Aspire's runs
3 to 8 (`r18-prologue.csv` lines 7 to 12) each resumed as SYSTEM with nobody
signed in, run 6 through two Windows Update restarts (R25). Rig: line 6, 472 s
to the first Linux boot. Residue: BitLocker with a PIN (the promise does not
apply; `evaluate` should say so), TPM-only machines at the restart, Fast
Startup, managed devices (scanner 0.3.0 reads the policy). Owed: the vendor
rows, and something on screen during an unattended resume
([log](log/2026-09.md#2026-09-13-the-walk-away-resume-as-system-rig-row-6-and-the-aspires-probe-r18-r24)).

## R25: Windows Update restarts the machine during the prologue · high · held-on-machine

**What.** The prologue restarts Windows before the commit line and relies on
Windows restarting only when asked. On the Aspire's run 6 (2026-09-23) its
restart let a waiting update (KB5129195) finish, and Windows then restarted
twice more by itself, once 3 s into the resumed re-measure. A machine being
converted is an ordinary Windows until the commit line.

**If real** (it is; the question is when it bites). Before the shrink it costs
a re-measure. After it, an update restart can change what was measured. With
the one-time boot armed, an update restart could use it up: the firmware
boots the stick while Windows expected to come back and finish updating, and
what Windows does then is not known. Treated as the worst case, a broken
safety net before the line: high.

**Decided (2026-09-26, the owner, "get the update out of the way"):** refuse
by default. The prologue reads three pending-restart markers before anything
changes and again right before arming; a waiting update gets a restart of
the prologue's own (up to three, 10 minutes each) and the run stops if it
does not clear; a waiting update right before the arm stops the run and
grows C: back. Both launchers say the computer may restart first.

**Closes when.** A physical row in which a waiting update exists at CONVERT
and the prologue neither arms nor shrinks until it has cleared, and a rig
row that injects the pending state.

**Where it stands.** `[####]` the Aspire's run 11 (2026-10-04, `v9-erase.csv`
line 30): a real update waiting (`WU RebootRequired` true), one restart as
SYSTEM, nothing waiting, then armed. And its keep-Windows conversion of
2026-10-11 (`r18-prologue.csv` line 18, `pass-plumbing`): a fresh Windows
with an update restart waiting; the prologue restarted first, resumed as
SYSTEM, then shrank and armed. The rig read a real pending state on
2026-09-26 and 2026-10-08 (line 13). Not yet shown: the CBS markers on
Windows 11, and the injected rig row ([log](log/2026-10.md#2026-10-11-the-detector-fires-on-the-aspire-r36-the-product-way-r21-r22-r25-r36-v1b)).

## R26: The offer to discard Windows after a failed shrink · critical · planned

**What.** When keep-Windows cannot fit and the person chose *ask me then* at
CONVERT, the prologue stops as it does today. Then, at the next sign-in, it
offers to delete Windows and keep only the listed folders, staged to the
stick (`architecture.md`, "When Windows cannot be kept"). Prompted by the
Aspire (R18): a disk that cannot free 25 GB after every mitigation.

**If real.** Each is a trust-ending way to lose files: a file outside the
folder map (a `C:\Projects`, a second profile, mail stores) is gone; the
stick is the only copy for a while and cheap flash lies (R17); consent given
in frustration, after something failed; stale numbers days after the stop;
programs and licences that live only in Windows; OneDrive online-only files
copied as stubs (R8).

**Decided (2026-09-26, the owner):** stop is the default at every step; the
offer only on the failure branch, to a person who chose *ask me then*; no
offer when the files do not fit the stick; the consent is its own typed
sentence, separate from R23's, lifting no refusal; a yes re-runs the normal
chain with a new job carrying the sentence and the numbers shown; the wipe
stays in the live session behind the checksum read-back and the human check.
Online-only files are not downloaded: they stay in OneDrive.

**Closes when.** On the rig: a failed shrink, the offer, the typed yes,
staging read back, the wipe install, every staged file restored with matching
checksums, and the "does not fit" and "stick drops" paths refusing before the
wipe. Then one physical row on a machine whose owner chose to lose Windows,
plus evidence of the folder map's coverage on real machines.

**Where it stands.** `[#...]` designed, not built. The harvest half (the
stick-fit sum, `harvest.stick_fit`) was built on 2026-09-26 and removed on
2026-11-26 (the owner), unread by any program; the offer needs it written
again. What it measured stays in `harvest-folder-map.csv`: the
Aspire's six folders hold 16.6 GB in 35,351 files, one of 5.9 GB, so on the
8 GB FAT32 stick the offer would not be made; 70 GB sits outside the map (a
Docker disk, a WSL Ubuntu disk with the person's Linux files). Waits on:
staging moved to the exFAT partition, the live-session check, `settle-in`'s
pull, and a first physical install row (rule #4)
([log](log/2026-09.md#2026-09-26-the-harvest-half-built-and-the-aspires-folders-measured-r26)).

## R27: The one-click erase and install · critical · held-on-machine

**What.** A launcher that, after one typed sentence and a password, erases
every internal drive and installs Fedora with nothing kept
(`architecture.md`, "Erase and install"). The first path whose commit line
(the last click in the window) destroys everything on the machine. The owner
chose it as the first destructive path to prove end to end.

**If real.** The wrong drive is erased (every drive is named by serial,
unique id and size, checked in Windows and again in the installer); the
sentence is typed unread, with no second chance after the click; a
failing drive fails the install after the line; a wrong password hash makes
an account nobody can open.

**Decided (2026-09-26, the owner):** the system on the drive holding C:,
`/home` on the second internal drive; a 2-minute countdown where any key
cancels and silence goes ahead; the sentence "I confirm that everything on
this computer will be deleted and nothing will be kept" on its own launcher,
with R23's also typed on a RED machine; carrying files across is stage 2.

**Decided (2026-09-27, the owner):** the launcher asks what the computer
starts at (KDE, GNOME or the text console) and names the sign-in on screen.

**Decided (2026-11-02, the owner): no countdown.** The last click in the
window is the commit line; the countdown and the one click test's cancel
marker (decided 2026-10-17, its text in the log) left with
`upgrade-installer` 0.2.0. Every refusal in the installer still comes first.

**Closes when.** The rig arms (refuse, erase) and one physical row: one
click, the sentences, nobody at the keyboard, Fedora signing in with the
chosen password at the graphical sign-in screen. Met 2026-10-04 (run 11).

**Where it stands.** `[####]` `v9-erase.csv` lines 30 to 32 (the Aspire,
2026-10-04 and 2026-10-06: installed, not installed again, cancelled
untouched; the cancel is history since 2026-11-02); two physical fails stay
(lines 11 and 22). Kept open for: other firmware, a healthy drive, a
plain-words screen after a failed install, the arm C5 hang, the computer
kept awake (R33)
([log](log/2026-10.md#2026-10-04-the-aspires-run-11-the-first-clean-conversion-r27-r35-v9)).

## R28: settle-in runs on any Linux · high · held-on-machine

**What.** `settle-in` must work on whatever Linux the person picks, not only
Fedora (`architecture.md`, "It runs on any Linux"): one self-contained
program that draws its own window and works through kernel interfaces, fed
by a small installer adapter per distribution through one handoff folder.

**If real.** The window does not appear, so no welcome and no file pull; the
floor (systemd, NetworkManager, the kernel interfaces) is wrong for some
distribution, which must be refused in plain words; writing the hardware
clock and firmware variables directly is a writer (rule #4); a binary on the
stick must match its source; the window needs glibc 2.39 (Debian 12 has
2.36); a sign-in hook can freeze the desktop; a wrong Windows clock gives a
wrong offset, which the network then corrects.

**Decided (2026-09-27, the owner):** `settle-in` removes the conversion's own
firmware entry at first start, matched only by the BCD id the prologue
recorded; the old Windows entry is a button, with the owner's words in a
polkit policy for that one command; the window opens 5 s after sign-in and
asks for focus; GNOME's refusal of focus is left as it is.

**Closes when.** The same `settle-in` file, unchanged, runs its first startup
on Fedora KDE, Fedora GNOME and at least one non-Fedora distribution, on the
rig and then on a real machine, each leaving a capture (V10).

**Where it stands.** `[####]` `settle-in-first-start.csv` line 20 (the
Aspire, run 11, 2026-10-04, Fedora 44 KDE, `pass`): the clock corrected, the
saved Wi-Fi connected by itself 7 s after NetworkManager started, SSH carried
keys only, the own entry removed, the window in front. Lines 18 and 19 (run
10, GNOME) fail on Wi-Fi only (R35). Rig passes from line 4 on. Findings not
fixed: the old-entry button was never offered on real firmware (nothing named
Windows was left), a stale "upgrade_ go back to Windows" entry nothing
removes, the window opening again at the second sign-in (not decided). Ubuntu 26.04.1 GNOME
on the G16 passed (`settle-in-first-start.csv` line 22, 2026-12-06,
[log](log/2026-12.md#2026-12-06-later-the-g16-converted-ubuntu-beside-windows-and-the-owners-word-on-settle-in-r13-r18-r20-r28-r43-r47-v2-v8-v10-roadmap-items-27-and-28)). Owed: an older glibc baseline
([log](log/2026-10.md#2026-10-04-settle-ins-first-physical-pass-run-11-r28-v10)).

## R29: The Microsoft third-party UEFI CA is off on Secured-core PCs · high · planned

**What.** The handoff boots Fedora's shim, signed by Microsoft's third-party
UEFI certificate (the "Microsoft UEFI CA"), not the one Windows uses.
Lenovo's guide for Secured-core PCs (Copilot+ PCs among them) says that
certificate is turned off by default on those machines. If so, the firmware
refuses shim and the one-time boot into the stick never happens
(`docs/research/device-feasibility.md`, source C33).

**If real.** On those machines the handoff fails. Falling back to Windows is
fail-safe but a dead end with no explanation; stopping at a firmware error
screen breaks walk-away. The stranded Windows 10 machines this project
targets mostly predate Secured-core, so the stakes are "a class of machines
silently can't convert", not data loss.

**Closes when.** A primary source (Microsoft) confirms or denies the default,
and the scanner either reads the firmware's trust setting and refuses with
plain words ("turn on 'Allow Microsoft 3rd Party UEFI CA' in your firmware
settings"), or a real Secured-core machine shows the handoff works. Every
contact leaves a capture (rule #5).

**Where it stands.** `[#...]` raised 2026-09-27 by research; only Lenovo's
document was read. Nothing built. Owed: Microsoft's own documentation, other
vendors, whether the setting can be read from Windows before the handoff,
and one Secured-core machine.

## R30: The way back to Windows · high · held-on-rig

**What.** After an erase, or after a reclaim, there is no Windows to roll
back to. A new and empty Windows is offered by its own program on the Linux
side (`architecture.md`, "The way back to Windows"): a guided stick first,
the walk-away reinstall later (R33). `evaluate` harvests which Windows it was
and how it was activated (`harvest.windows_license`), never a key.

**If real.** Activation does not come back (edition, account-linked licence,
changed hardware) and the person believes we broke it; Windows 11 refuses the
hardware, so the way back is Windows 10, whose free updates ended in October
2025; Microsoft stops offering Windows 10; `install.wim` is over FAT32's 4 GB;
the stick writer is a disk write (R16's bar); a key must never reach our
files (R13); the walk-away reinstall is an erase (critical, R33).

**Decided (2026-09-27, the owner):** a way back on every path, and it says
its cost first; its own program in the app menu, not the first-start window;
guided stick first; the harvest records facts, never keys, and a failed read
is recorded, not a refusal; the erase launchers say it before the sentence
is typed (words a draft, awaiting the owner's approval). **Decided
(2026-10-12, the owner):** the walk-away (R33) is the only way back; the
guided stick leaves the product (`ROADMAP.md` item 20).

**Closes when.** The walk-away has put back an activated Windows on real
machines of two licence kinds (a firmware key; a digital licence without
one), each run leaving its harvest from before and after, and a machine that
cannot run Windows 11 has been shown the Windows 10 path with its warning.
The walk-away reinstall closes separately (R33). V11.

**Where it stands.** `[###.]` `v11-way-back.csv` line 3 (2026-09-27,
`pass-plumbing`): a stick from Microsoft's Windows 10 22H2 ISO, `install.wim`
split by wimlib, Windows Setup installed in a Gen 2 VM with Secure Boot on.
The licence harvest (job writer 0.16.0) was read once by hand on the G16, not
a row. The Aspire's firmware carries a maker's key (`MSDM`); its Windows 11
Home came back activated with a digital licence on 2026-10-03, through R33's
path, not the guided stick, which left the product on 2026-10-17 (item 20).
Owed: a digital licence without a firmware key, the words approved
([log](log/2026-10.md#2026-10-03-the-first-after-reinstall-licence-data-point-r30)).

## R31: The window in front of the scripts · critical · built

**What.** `UPGRADE.exe` (`upgrade_/windows/window/`) replaces the black
console with a window. It runs the kit's flows with the launchers' arguments
and shows their progress; in the Verify flow it registers a one-shot sign-in
task that opens it again to show the result, and Convert registers none
(`architecture.md`, "Stack"). Since the port (R32) the launchers are flows
inside it, and since item 20 it fronts convert and the erase.

**If real.** The window says something the scripts did not: a softer word, a
forward button after a refusal, "you can still cancel" at the wrong moment
(rules #1 and #3 in a new place); it cannot draw (egui needs OpenGL, and a
basic display driver may give no context); it does not come back after the
restart; closing it mid-run; antivirus, since an unsigned `.exe` that
elevates and registers a sign-in task is R12's pattern. It fronts convert
and the erase (since 2026-10-17), so its words sit on the commit line: this
risk is critical (raised 2026-11-01 by its own clause; it was medium).

**Decided (2026-09-27, the owner):** a Rust window calling the scripts from
the stick, the verify flow first; it must reopen after the restart. The `.cmd`
launchers stay on the stick as the fallback until the window has its rows.
**Decided (2026-10-12, the owner):** fewer flows for the person: Verify and
Probe move behind a developer flag; Erase becomes Convert's clean-slate
answer, its sentence and drive list unchanged (R27; `ROADMAP.md` item 20).
**Decided (2026-12-05, the owner):** a scan that goes on shows what it found
before any question, as a chart: green, yellow or red by row. **Decided
(2026-12-12, the owner):** 16 screens' words approved (log 2026-12-12).

**Closes when.** V12's rows: the rig, then the Aspire, then a machine on the
basic display driver.

**Where it stands.** `[##..]` built; no row has passed. `v12-window.csv` lines
2 to 4 (the rig, 2026-09-28 to 2026-10-18) read `stopped-before-arm` (no
OpenGL in the guest; log 2026-12-12). On the Aspire the window launched the
Rust prologue on 2026-10-10 (`r18-prologue.csv` lines 15 and 16, "from
UPGRADE.exe --accepting-data-loss"), but no V12 row records that run or its
reopening after the restart. Owed: a rig row that reaches the arm, the
Aspire's row, the basic-display machine, and signing
([log](log/2026-11.md#2026-11-01-an-audit-o f-the-code-against-the-docs-roadmap-items-2-4-16-17-19-20-21-r9-r31-r32-r33-r3 9-v10-v12-v13)).

## R32: The port from PowerShell to Rust · critical · held-on-machine

**What.** The Windows side (about 10,600 lines of PowerShell: scanner,
harvester, job writer, stick writer, kickstart generator, prologue, handoff
and rollback) is rewritten in Rust, so one language runs the conversion from
the window to the disk (`architecture.md`, "Stack"). The rows the scripts
earned do not prove new code (rule #2).

**If real.** A port decides differently and nobody sees it: a verdict one
step softer, a refusal that no longer fires (in the prologue, data loss, so
critical); Windows' tools still speak text, so every parser carries the same
traps; old proof cannot all be replayed; the `.exe` must be rebuilt byte for
byte from source (R14).

**Decided (2026-09-27, the owner):** five steps, safest first, each script in
use until the parity ledger (V13) has a Rust pass beside every line it earned;
builds reproducible; raw tool output kept. **Decided (2026-10-04, the
owner):** the whole port built on the branch `rust-port`, the cut-over after
one success of the PowerShell process on `main`, the rig re-run before any
machine. **Decided (2026-10-11, the owner):** the PowerShell leaves the
product now, one Rust product: the scripts go, the ledger lines they still
hold stay `owed` to the Rust, and the goldens recorded from them are frozen
(`FROZEN-GOLDENS.sha256`, `port-check.sh`); the Rust is the reference.
**Decided (2026-10-12, the owner):** all that can be Rust now is Rust
(`ROADMAP.md` item 19). **Decided (2026-11-26, the owner):** the port's own
roadmap is archived as it stands (`docs/archive/RUST-PORT.md`); this risk and V13 keep the owed lines.

**Closes when.** Every line of `port-parity.csv` reads `pass` (self-tests
and corpus as `cargo test`, rig rows re-run by the same harness, physical
rows re-run on the machine), no PowerShell on the stick or in `data/`, no
shell script in the installer's `%pre`/`%post` beyond a starter, and a
release rebuilt byte for byte by someone else.

**Where it stands.** `[####]` the cut-over on the Aspire (`v2-install.csv`
line 15, `pass`; `r18-prologue.csv` lines 18 and 19); phases 1 to 3 done
(2026-10-11, 2026-10-14); the installer's two steps Rust since 2026-10-14 (42
sandbox cases match the scripts); ledger 985 `pass`, 87 `owed`. Owed: the
Aspire rows for each piece, the stick writer's write rows, the rebuild by
someone else ([log](log/2026-10.md#2026-10-14-the-installers-verify-and-outcome-steps-to-rust-r32-v13-v1-v9-r21-roadmap-item-19-step-5)).

## R33: The walk-away way back to Windows · critical · held-on-machine

**What.** "Go back to Windows", 100% managed (`architecture.md`, "The way
back to Windows", stage 2). From the installed Linux: download Windows from
Microsoft's catalog, build a stick, restart into it once; a gate of ours on
the stick matches the drives (no countdown since 2026-11-02); then Windows Setup
erases both internal drives and installs Windows with nobody at the
keyboard. R27 in reverse, so it carries R27's bar and rule #4.

**If real.** The wrong drive (WinPE's disk numbers differ, so the gate
matches by serial or world-wide name and exact size); a download that is not
Microsoft's (plain HTTP; size and SHA-1 against the catalog, whose signature
is not checked yet); a click made in haste; Setup waits at a screen
with Linux already erased; the firmware ignores `BootNext` (safe) or keeps
it (Setup twice); Windows 11 refuses the processor; a passwordless account.

**Decided (2026-09-29, the owner):** Microsoft's catalog; both drives erased,
the second left empty; the commit line in the gate on the stick, before Setup.
**Amended (2026-11-02, the owner):** the commit line is "Restart now", the
last click; the gate's countdown left with `upgrade-gate` 0.5.0.
**Decided (2026-10-02, the owner):** the way back carries Wi-Fi, as every OS
switch does. **Decided (2026-10-04, the owner):** it carries the time and
remote access (SSH, keys only) too. **Decided (2026-10-05, the owner):** the
product keeps the computer awake while it works, on both sides.
**Decided (2026-11-15, the owner):** one stick: after an erase the kit stick
itself may become the installer (settle-in 0.12.0); with Windows kept, only
once reclaim has deleted it (**decided (2026-11-19, the owner)**, 0.13.1).
**Decided (2026-11-19, the owner):** the 19 hour stop of 2026-11-16 is no
longer chased: not seen since, not explained; the fail row stays ([log](log/2026-11.md#2026-11-19-evening-four-decisions-by-the-owner-after-the-clean-runs-r33-v11)).

**Closes when.** Rig arms refuse and erase pass with Secure Boot on, nobody
at the keyboard, ending at the Windows sign-in; then one real machine (the
Aspire, under R23). V11, step 4.

**Where it stands.** `[####]` `oneclick-runs.csv` line 221 (2026-11-20,
`windows-reached`), the eleventh time on one stick on the Aspire ([log](log/2026-11.md#2026-11-20-evening-reclaims-move-from-an-ubuntu-stick-on-the-aspire-r16-r33-r41-v3-v11-v15-v18-roadmap-item-23));
`[FAIL]` line 48 (2026-11-16: 19 hours before any system started, [log](log/2026-11.md#2026-11-14-to-2026-11-16-ubuntus-one-click-test-on-the-aspire-three-bugs-found-one-stick-on-the-way-back-r21-r22-r23-r33-r16-r36-v11-v12-v18-roadmap-items-21-and-23)).
Owed: never-twice on real firmware; the sleep lock as a row of its own on a
machine; a no-serial stick refused (the owner's call). All of it: `STATUS.md`.

## R34: Secure Boot revokes the kit's boot files · critical · held-on-machine

**What.** Secure Boot keeps a revocation level for Linux boot programs (SBAT,
a UEFI variable shim reads, one `component,generation` line each). A boot
file whose own `.sbat` names a lower generation is refused. Windows raises
the level through Windows Update, and so does a newer shim; it only goes up.
Found on the Aspire's run 10 (2026-10-03): the new Windows 11 had applied
`2025051000` (`grub,5`), the kit's Fedora 42 GRUB was `grub,3`, shim refused
it, and the firmware fell back to Windows.

**If real.** The stick will not start: safe, but it reads as a handoff that
did not fire. Far worse, the installed system will not start, because the
erase installs the same old GRUB: a machine with nothing on it that boots.
Everything that can refuse must refuse before the line (rule #3).

**Decided (2026-10-03, the owner):** the release is not fixed in the kit.
`evaluate` reads what the machine accepts and the kit is built for a release
that meets it, from `data/releases.json`, whose facts are measured from each
release's own files by `data/tools/measure-release.py`, never typed (V14).

**Closes when.** The kit carries boot files that meet the level on the
machines in the record, the installed system's files are checked too, and
the Aspire boots the stick and the installed system with Secure Boot on. Met
2026-10-04 (run 10, kit ee74318; held again in run 11). Kept open because the
level moves.

**Where it stands.** `[####]` scanner 0.4.0's *Secure Boot revocations*
check fired over SSH on the Aspire (Fedora 42 files FAIL, Fedora 44 OK); the
kit moved to Fedora 44 (`make-kit.sh --release`; rig arm C 2026-10-03, the
Secure Boot half on the `UPGRIGSB` VM); runs 10 and 11 started the stick and
the installed Fedora 44 with Secure Boot on. Still open: shim's list already
holds `2025112400` (`grub,6`), which Fedora 44's GRUB is not, and the check
catches that without fixing it; Fedora 44's release shim is signed under the
2011 authority only; the Aspire cannot take Microsoft's 2023 keys. Owed: the
next release when the level moves, and other machines
([log](log/2026-10.md#2026-10-04-the-secure-boot-clause-met-on-the-aspire-runs-10-and-11-r34-v14)).

## R35: The stick installs again after the install · critical · held-on-machine

**What.** The stick starts the installer whenever it carries the marker file
`upgrade_/boot-install`. The Windows side removed it at every stop; nothing
on the Linux side ever did. That was safe only while the firmware started the
new system after the install, and not the stick. On the Aspire's run 10
(2026-10-04) the firmware started the stick again, with Fedora first in its
order; the stick erased and installed a second time and began a third
countdown, which the owner's key stopped at 15.9 s.

**If real.** With nobody at the keyboard it never stops: erase, install,
restart, for ever. A second commit line nobody agreed to (rule #3). Run 10
cost no data (an erase), but the Wi-Fi password was gone with the first
install, the first install's records were overwritten, and a cancel's screen
said "Restarting into Windows" when no Windows was left.

**Closes when.** Arm D passes on the rig, and the Aspire finishes an install
with the stick left in and comes up in Fedora once. Met 2026-10-04 (run 11).
Kept open for the list below.

**Where it stands.** `[####]` fixed 2026-10-04: `verify.sh` 0.6.0 writes
`upgrade_/converted` and removes `boot-install` at the line (or refuses and
erases nothing); `grub.cfg` hands a converted stick over to the installed
system; prologue 0.12.0 clears `converted` only when arming a new job behind
its typed sentences; rig arm D (`not-installed-again`). `v9-erase.csv` lines
30 and 31 (the Aspire, run 11): the firmware started the stick again after
the install and it handed over to Fedora, once more after a restart with the
stick in, partition tables unchanged; rig D rows at lines 24, 27, 29 and 34.
Still open: other firmware; a failed install after the line has no
plain-words screen; a cancelled stick on USB-first firmware may loop into
"returning to Windows"; why this firmware started the stick with Fedora
first is unknown
([log](log/2026-10.md#2026-10-04-the-aspires-run-11-the-first-clean-conversion-r27-r35-v9)).

## R36: The kept Windows' clock runs hours wrong after every Linux boot · medium · held-on-machine

**What.** Windows keeps the hardware clock in local time. Linux keeps it in
UTC, and `settle-in` stores it as UTC on first startup (`architecture.md`,
"The clock"), which is right when Windows is gone. On the keep-Windows path
it is not gone: Windows reads the UTC as local time, so after every Linux
boot the kept Windows runs fast by the zone's whole offset. Seen on the
Aspire 2026-10-10: 7 h fast in Pacific time, `RealTimeIsUniversal` absent,
the Windows time service stopped, and nothing on the Linux side moving it
back.

**If real** (it is). Every person on the default path who restarts into the
kept Windows finds its clock hours wrong: websites, sign-in codes, mail
order and the stamps on files edited there. Nothing is lost, but a safety
net that looks broken is not trusted. Medium.

**Decided (2026-10-10, the owner):** Linux adapts. The kept Windows is not
touched (rule #4), and reclaim returns the machine to UTC later anyway. The
other way, `RealTimeIsUniversal` written into Windows by the prologue, was
not taken. Built the same day: the kickstart (0.7.0; the Rust generator
follows it) writes `timezone <zone>` without `--utc` when the harvest says
the Windows clock is local, so `/etc/adjtime` is LOCAL from the first boot;
`settle-in`'s clock step on keep-Windows (`left-local`) never writes the
hardware clock; the rig's bench records the host's clock beside the guest's
and `v2-verdict` says `windows-clock-wrong` past five minutes.

**Closes when.** The Aspire does a Linux boot followed by a Windows boot
with Windows' clock within a minute of the host's, read the way it was read
here, on an install made with kickstart 0.7.0 or a `settle-in` first start
that wrote LOCAL; and the rig repeats the two boots on the keep-Windows arm.

**Where it stands.** `[####]` held on the Aspire both ways. By hand on
2026-10-10 (`timedatectl set-local-rtc 1`; Windows +3 s and +3 s against the
host after two Linux boots; `v2-install.csv` line 14, `pass`). On the product
path on 2026-10-11 (kickstart 0.8.0, `settle-in` `left-local`; +1 s, +2 s and
+1 s after each Linux boot, nobody touching the clock; line 15, `pass`).
Windows also corrected its own clock within four hours on 2026-10-10. The
rig reads `windows-clock-wrong` (`v2-install.csv` line 17): Hyper-V hands UTC
to the guest's clock chip, which no PC does; owed: the bench's Time Synchronization off ([log](log/2026-10.md#2026-10-10-the-kept-windows-clock-by-hand-on-the-aspire-r36-v1b)).

## R37: The installer's own startup hangs before our checks run · medium · planned

**What.** Fedora 44's installer sometimes stops early in its own startup
(at the SELinux relabel), before the kickstart's `%pre` and so before the
verify step, the refusals or any countdown. Seen five times on the rig:
2026-10-04 (arm C5), 2026-10-11, 2026-10-15 (a diagnostic arm B), the
night of 2026-10-15 (arm C: no `verify.log`, Windows back once the VM was
freed, the prologue's record `stopped` at `install`) and 2026-10-17 (arm
B). On the rig a shutdown request to the hung VM can jam it until an admin
ends its worker process. The cause is not known.

**If real.** On a real machine the person sees a screen of text that never
moves. Holding the power button brings Windows back, since the handoff is
one-time, and nothing on the disks has been touched. Nothing detects it or
says so in plain words: medium.

**Closes when.** The cause is found and fixed, or a hang is caught and the
machine comes back to Windows by itself with a plain sentence, shown on the
rig and on one real machine.

**Where it stands.** `[#...]` planned: the hangs are recorded with their
screens (`rig/hyperv/artifacts/v9/Bdiag-installer-boot-hung-2026-10-15/`,
`B-installer-boot-hung-2026-10-17/`; [log](log/2026-10.md#2026-10-17-later-r38-built-held-on-the-rig-arms-b-c-and-d-pass-r38-v9-r37-v13)). Nothing is built.

## R39: A keep-Windows conversion lands beside a Linux already on the disk · high · held-on-rig

**What.** Nothing in the scanner, the job writer or the prologue looks for
a Linux already on the disk. A machine converted once, rolled back and
converted again (or one that had Linux before) keeps the old Linux's
partitions, its firmware entries and its ESP folder, and the new install
is placed beside all of it.

**If real.** At best the shrink finds no room and the prologue stops. At
worst a second Linux is installed: two `Fedora` entries, two GRUB folders,
and a rollback that refuses or restores the wrong one; the person's old
Linux files are not touched, but which system starts is no longer known.
Nothing is erased that was not named, so high, not critical.

**Closes when.** The scanner reports a Linux already on the disk and the
job writer refuses a keep-Windows job beside it (or the owner decides what
the product does instead), with a rig row and one real machine.

**Where it stands.** `[###.]` held-on-rig: `r39-other-linux.csv` lines 2
to 7 (2026-11-11, six arms: a planted Linux partition, a planted boot
folder, both, the erase, none, [log](log/2026-11.md#2026-11-11-the-sleep-lock-and-r39-on-the-rig-r33-awakecsv-r39-other-linuxcsv-roadmap-item-16-r33-r39)).
The scanner reports either sign and the job writer refuses a keep-Windows
job beside it, or when it could not read the disk. Owed: one real machine.
Not read: a Linux on a second drive, bare firmware entries. Found on the
Aspire, 2026-10-28 ([log](log/2026-10.md#2026-10-28-the-one-click-test-on-the-aspire-every-stage-on-the-real-machine-roadmap-item-21-r21-r23-r27-r33-r38-v1b-v9-v11-found-r39)).

## R40: A second installer cannot run offline and unattended with Secure Boot on · critical · held-on-machine

**What.** Fedora's installer (Anaconda) installs from the image on the
stick with no network and no question asked, and Fedora's shim starts
under Microsoft's third-party authority. A second installer family
(roadmap item 23; `architecture.md`, "Linux releases beyond Fedora") may do
neither. Bazzite's own installer has fetched its system image from the
internet during the install; Ubuntu's installer fails on store packages
that are not seeded on the medium; Bazzite's kernel needs its key enrolled
by a person when Secure Boot is on (research, not evidence:
`docs/research/future-paths.md`, "Other Linux distributions").

**If real.** On the erase path the install runs after the last click, with
Windows already gone. An installer that waits for a network it does not
have, or a question nobody is there to answer, leaves a machine with no
system. On the keep-Windows path it leaves a half-made Linux beside
Windows. Critical: the failure lands after the commit line.

**Closes when.** Per family, never for all at once: the release measured
by `data/tools/measure-release.py` (boot chain, signer, and that every
byte the install needs is on the stick); a rig row of the erase with the
network off and nothing typed; one real machine with Secure Boot on. A
release that needs a key enrolled closes only if the window says so
before the last click and the row records it. Fedora's rows count for
Fedora only.

**Decided (2026-11-12, the owner):** Ubuntu is the second family, built
now. Bazzite's design stays decided and comes after.
**Decided (2026-11-13, the owner):** Fedora and Ubuntu are two parallel
lines through the whole project; Ubuntu is in `data/releases.json`.

**Where it stands.** `[####]` held-on-machine, for Ubuntu only, one
machine: beside Windows and the erase on the Aspire with Secure Boot on,
nothing typed (`oneclick-runs.csv` lines 216 and 209, 2026-11-20;
[log](log/2026-11.md#2026-11-20-evening-reclaims-move-from-an-ubuntu-stick-on-the-aspire-r16-r33-r41-v3-v11-v15-v18-roadmap-item-23)). The network off is a rig row (`ubuntu-install.csv` line 11;
[log](log/2026-11.md#2026-11-13-ubuntu-the-rest-of-the-branch-its-record-its-download-the-products-stick-on-the-rig-r40-r45-r44-r22-r41-v17-v18-roadmap-item-23)). Owed for Ubuntu: a second machine. Bazzite: its ISO measured
2026-11-07, its unattended start unmeasured, nothing built
([BAZZITE-DESIGN.md](BAZZITE-DESIGN.md)).

## R41: Reclaim deletes the kept Windows and moves Linux into the space · critical · held-on-machine

**What.** On the keep-Windows path, reclaim deletes Windows' partitions and
moves Linux's `/boot` and `/` to the front of the freed space, then grows `/`
to the end. Linux sits after Windows on the disk (`upgrade-installer`
`verify`, plain ext4), and ext4 only grows at its end, so the space is
reached by moving every block of Linux, from outside the running system.

**If real.** Everything that can go wrong destroys data. The wrong partition
deleted (another disk, a second Windows, a data partition); the person's own
files, which live only on Windows since 2026-11-02; another profile's files
(R5); a BitLocker volume deleted without the person seeing what it held; a
power cut, a bad sector or a cheap stick dropping in the middle of the move,
which can wreck the new Linux as well; shim deleted with `EFI/Microsoft`
while it sits in Windows' slot (R21), so nothing starts; the R22 guard, the
'Windows (kept)' GRUB entry and the firmware entry left behind; a Linux not
starting after the move. Critical.

**Decided (2026-11-02, the owner):** reclaim deletes everything on Windows,
the person's files with it, after a typed sentence that names what is lost, in
the erase's style; the commit line is the window's last click (rule #3). It
refuses while other profiles are on the disk (R5), on any drive-health
warning, and while anything is unreadable. **Decided (2026-11-19, the
owner):** R23's sentence covers reclaim; its screens say DATA LOSS ACCEPTED.
**Decided (2026-12-12, the owner):** BitLocker opens with the carried key,
never a typed one; other partitions are a choice, Windows' and the maker's
recommended to go (log 2026-12-12). **Decided (2026-11-02, the owner):** Linux
is moved to the front so `/` grows into all the space; not a second partition,
not left empty. The move runs from the kit stick, records its progress off the
disk being moved, and resumes after a power cut; it never copies a chunk whose
source a write could already have reached.

**Closes when.** On the rig, every planted fault refuses; then a healthy-drive
machine reclaims (no power cut on a machine: 2026-11-20) and starts Linux with
no key (`r41-reclaim.csv`).

**Where it stands.** `[####]` held-on-machine: a healthy drive, the G16 with Ubuntu (`r41-reclaim.csv` line 10, [log](log/2026-12.md#2026-12-12-late-night-reclaim-on-the-g16-a-healthy-drive-windows-deleted-linux-moved-and-grown-r41-v15-settle-in-0200)),
and each Linux on the Aspire's failing drive (lines 7 and 8). Owed: the rig's other planted faults; Fedora on a healthy drive.

## R42: Bazzite's installed system starts only after a person enrolls its key · critical · planned

**What.** Measured 2026-11-07 from Bazzite's ISO: the stick's live kernel
is Fedora's, signed by Fedora's CA, so the stick starts with Secure Boot
on. The installed kernel is signed by "ublue kernel", Universal Blue's own
key, so with Secure Boot on the installed system starts only once that key
is in shim's list (MokList). Only a person at the blue MokManager screen
can add it. Unmeasured: where that screen's restart lands (the one-time
start is used up by then); whether the screen appears from the stick
(today's stick has no `mmx64.efi`); whether a five-letter password typed on
a non-US keyboard is taken; whether `%pre` reads the key list right; and
how shim treats the installed kernel, which has no `.sbat` section.

**If real.** An install that runs before the key is enrolled leaves a
system that will not start ("bad shim signature"). On the erase path that
is a machine with nothing that boots. Critical: unless `%pre` checks the
key before anything is erased, the failure lands after the commit line.

**Closes when.** On the rig (`UPGRIGMOK`, the Hyper-V guest that trusts
shim): the request written from the stick, the blue screen shown, the key
enrolled, `%pre` finding it and the install starting, the installed system
starting with Secure Boot on; and the missed-key arm refusing with the disk
unchanged. Then one real machine with Secure Boot on, the erase first. The
rows are V16's.

**Decided (2026-11-08, the owner):** the key step is folded into Convert,
and `%pre` checks the key before anything is erased (`architecture.md`,
"Linux releases beyond Fedora").

**Where it stands.** `[#...]` planned, nothing built
([BAZZITE-DESIGN.md](BAZZITE-DESIGN.md);
[log](log/2026-11.md#2026-11-07-bazzites-live-iso-measured-and-a-design-for-the-key-step-r40-r42-v14-v16-roadmap-items-23-24)).

## R43: ntfs-3g cannot read inside a OneDrive folder · high · held-on-rig

**What.** Through ntfs-3g (2022.10.3, Fedora 42) a Cloud Files sync root,
the folder OneDrive keeps its files in, is not shown as a folder, and
nothing inside it can be opened ("No such file or directory"), whether a
file there is only in the cloud or fully downloaded. OneDrive's folder
backup, which many Windows 11 machines turn on at setup, moves Desktop,
Documents and Pictures inside that folder.

**If real.** (It is, on the rig: `v3-pull.csv` line 3.) The pull sees
fewer files than the harvest counted and refuses (R8's rule), so it loses
nothing, but on a OneDrive-backed machine none of the person's files come
over, the feature most people check first. High: no data is lost, the
feature fails for a large part of the audience.

**Decided (2026-11-07, the owner): only files wholly on the disk come
over, and a read-only NTFS reader of our own reads inside OneDrive
folders.** A file only in the cloud, partly downloaded, or compressed
by Windows inside a OneDrive folder is listed, never copied and never
downloaded. ntfs-3g still reads everything else. The plugin was turned
down (its author calls it experimental, its download is gone) and so was
a copy in Windows (it would invite downloading). How it works:
`architecture.md`, Module 3, step 2.

**Closes when.** A real OneDrive-backed profile is pulled, every
downloaded file arriving identical and every cloud-only one listed,
recorded in `v3-pull.csv`.

**Where it stands.** `[###.]` held on the rig with V8's provider,
`v3-pull.csv` line 5 ([log](log/2026-11.md#2026-11-07-our-own-reader-inside-onedrive-folders-the-pull-passes-on-the-rig-r43-r8-v3-v8)).
Owed: a signed-in OneDrive, on a real disk.

## R44: The release fetch puts bytes on the stick the table never measured, or writes outside its stick · high · held-on-rig

**What.** Since roadmap item 24, the Linux on the stick comes from the
internet, fetched by `upgrade-fetch.exe` from the stick itself, not built by
the developer. It is a writer (rule #4): it deletes the release files
already on its stick and writes new ones, and it reads disc images with a
reader of our own.

**If real.** A Linux the table never measured starts after the last click
(the trust model rests on those sha256s), a stick is left with half a
release that looks whole, or files are deleted on a drive that is not the
kit's stick. Everything happens before the last click and touches only the
stick, so no person's files are at risk; the boot files a cheap stick
corrupts are refused by shim, the image by `%pre` (R17). High, not
critical, for that reason.

**Decided (2026-11-08, the owner):** the program is already on the stick
and identifies it; how the kit reaches the stick waits (`architecture.md`,
"Linux releases beyond Fedora").

**Closes when.** On a real stick, from the real internet: a fresh fetch
lands whole and verifies, and a changed byte, a dropped connection, a
pulled stick and a stick without the room each refuse or resume as their
arm says, recorded in `v17-fetch.csv`.

**Where it stands.** `[###.]` held in a rehearsal on the development
machine (Windows' own WinHTTP, an NTFS folder, the rig's ISOs from a local
server with faults): Fedora's six arms, `v17-fetch.csv` lines 8 to 13, and
Ubuntu's whole-disc layout, lines 14 to 17, all `pass-plumbing`
([log](log/2026-11.md#2026-11-13-ubuntu-the-rest-of-the-branch-its-record-its-download-the-products-stick-on-the-rig-r40-r45-r44-r22-r41-v17-v18-roadmap-item-23)). Owed: a real FAT32 stick, the real internet, a stick
pulled mid-download.

## R45: An Ubuntu stick erases the computer it starts on, and picks the disk itself · critical · held-on-rig

**What.** Seen on the rig 2026-11-12: with `autoinstall` on the kernel line
and `autoinstall.yaml` on the stick, Ubuntu's installer asks nothing. Left
to its defaults it also chooses where: the `direct` layout takes "the
largest disk", `mode: use_gap` takes "the largest gap", and a file with no
storage section still installs (its documentation). Nothing in the
installer ties the file to one machine. Fedora's kickstart is fenced by
`%pre` (`upgrade-installer verify`: this machine, this job, the disk by
its identity). Ubuntu's fence is `upgrade-installer early`.

**If real.** A stick moved to another computer, or started a second time,
erases that computer with no question. On a machine with two drives or two
gaps the install lands where the person did not mean. Critical: the wrong
disk erased before any check of ours has run.

**Closes when.** The stick's own file carries no disk and no account, only
our early hook; the hook writes the real file after its checks pass (the
installer reads the file again after the hook: its documentation, to
prove); the disk is named by serial and every kept partition one by one,
never "largest". Then rig rows: a stick started on a guest that is not the
job's machine, a second start after a finished install, and a guest with
two disks and two gaps each end with the right disk written or nothing
written. Then one real machine.

**Where it stands.** `[###.]` held-on-rig. The stick's own file names a
disk that does not exist and only starts `upgrade-installer early`, which
writes the real file after its checks; the prologue starts Ubuntu's
installer with no other file (unit cases). On the rig, on a stick laid
out as the product's: another machine's stick and two free spaces
refused with both disks unchanged, the file without our check installed
nothing, the erase landed on the job's disk beside a larger one, and the
stick started again handed over to the installed system
(`ubuntu-install.csv` lines 11 to 17, line 13 apart; a second
start refused by the check itself, line 6; [log](log/2026-11.md#2026-11-13-ubuntu-the-rest-of-the-branch-its-record-its-download-the-products-stick-on-the-rig-r40-r45-r44-r22-r41-v17-v18-roadmap-item-23)). Owed: a real
machine.

## R46: The kit falls behind the newest Fedora and Ubuntu · medium · planned

**What.** The kit carries the releases that were measured into
`data/releases.json`, at fixed download links. Nothing watches Fedora's or
Ubuntu's release lists, so the table goes stale without anyone being told.
Found 2026-11-24: Fedora 45 was out and the kit still carried Fedora 44.
Nothing updates the installed Linux at first start either.

**If real.** (It is.) A person is moved to a release that is one behind, or
past its end of support. Later the old links move (Ubuntu's when the next
point release ships, Fedora's at end of life) and the download fails; that
failure is before anything is changed, so no files are at risk: medium.

**Decided (2026-11-24, the owner): a known gap, left until the project
matures.** Releases are bumped by hand for now. **Decided (2026-11-24, the
owner): the kit moves to Fedora 45 now.**

**Closes when.** A scheduled check compares the table with the distros' own
release lists and raises the gap; one command measures the new release into
a pull request; a kit past its release's end of support says so and
refuses; and settle-in updates the system at first start.

**Where it stands.** `[#...]` planned. Nothing built. The kit carries Fedora
45 since 2026-11-24, bumped by hand.
[log](log/2026-11.md#2026-11-24-the-kit-moves-to-fedora-45-and-the-installer-stops-reading-a-whole-image-into-memory-r46-v14-v3)

## R47: An NVIDIA card is left on the slow built-in driver, or the driver install breaks an install · high · held-on-machine

**What.** Linux starts an NVIDIA card on its built-in driver (nouveau): the
desktop works, games and 3D are slow. Until 2026-11-25 nothing in the kit
installed NVIDIA's own driver, and the scanner said it "is added
afterwards". Ubuntu's stick carries that driver in two branches (580 and
595), each with its kernel module built and signed by Canonical for the
installed kernel. `data/devices/nvidia.json` holds the cards each package
lists, measured from the ISO by `data/tools/measure-nvidia.py`. Fedora
carries none: it comes from RPM Fusion, online, built on the computer.

**If real.** Left on the built-in driver, nothing is lost, the computer is
slower. The new step is the danger. Ubuntu's installer runs
`ubuntu-drivers install` after the disk is written (read from its own code,
`subiquity/server/controllers/install.py` in snap 665 on the ISO). If it
fails the install fails, past the commit line; on the erase path there is no
Windows left. A driver that installs and then shows a black screen needs the
way back, which only the keep-Windows path has: high.

**Decided (2026-11-25, the owner): Ubuntu installs NVIDIA's own driver from
the stick, and Fedora is prepared for it.** The switch
(`drivers: {install: true}`) is turned on by the early check only when this
computer has an NVIDIA card the table lists with a signed module; the
installer picks the branch. The late step records the packages, settle-in
says which driver the card runs on, and nothing refuses on it. **Decided (2026-11-25, the owner): on
Fedora, settle-in may go online, add RPM Fusion and start the key step, and
it asks the person first.**

**Closes when.** On a real machine with Secure Boot on, an Ubuntu install
from the stick, offline, comes up with the card on NVIDIA's driver, for one
card in each branch, and the card still is after a kernel update. And
Fedora does the same by its own step, key step included, or its words say
plainly that it does not.

**Where it stands.** `[####]` held-on-machine, one card. On the Aspire
(MX150, branch 580, Secure Boot on) Ubuntu installed the driver from the
stick on both paths, and it held through a kernel update. Owed: a card in
branch 595, a card that drives the screen, Fedora's half (decided, not built).
[log](log/2026-12.md#2026-12-02-nvidias-own-driver-on-the-aspire-and-settle-in-read-the-card-a-second-too-early-r47-roadmap-item-25)

## R48: A hidden file at the stick's root is one the firmware or a kit program cannot use · medium · built

**What.** The stick's root showed about 30 items, seven of them programs. Now
it shows two: `UPGRADE.exe` and the `upgrade_` folder. The window's programs
moved to `upgrade_\programs\`, the technician's scripts to `upgrade_\tools\`,
and what a reader fixed at the root stays there with FAT's hidden and system
attributes: `EFI`, the installer's folders (`images`, or `boot`, `casper`,
`pool`, `dists`, `.disk`), `autoinstall.yaml`, `SHA256SUMS`,
`KIT-MANIFEST.txt`, `release.json`, `stick.json`, `machine-capture.json`.
`upgrade-stick` 0.3.0 and `upgrade-fetch` 0.3.0 set them. The layout's one
home is `evaluate/scan/src/kit.rs`.

**If real.** A firmware that will not start `EFI\BOOT\BOOTX64.EFI` from a
hidden folder leaves a stick that does not start. A Windows program that
cannot replace a hidden file (Windows refuses to copy over one) stops the
fetch or the job writer. Both stop before anything on the computer is
changed, so nothing is lost: medium. That a hidden attribute is not read when
a file is opened by name is an argument, not evidence (rule #2).

**Decided (2026-12-12, the owner):** one thing to start. The root shows
`UPGRADE.exe` and `upgrade_`; `UPGRADE.cmd` is gone (the window asks for
administrator access itself); the programs move rather than hide; the name
`UPGRADE.exe` stays.

**Closes when.** A stick written by `upgrade-stick` 0.3.0 shows only the two
names in Explorer, and starts the installer on the Aspire and on the G16, for
Fedora and for Ubuntu, with a fetch and a second job written onto it first
(rows in `r16-stick-writer.csv` and `oneclick-runs.csv`).

**Where it stands.** `[##..]` built, untried. The crates' tests pass and the
Windows builds type-check; no kit has been built, no stick written, nothing
started from a hidden `EFI`. The rig's sticks are made from Linux and carry
no attributes, so the rig cannot close this.
[log](log/2026-12.md#2026-12-12-one-thing-to-start-the-sticks-root-shows-upgradeexe-and-upgrade_-r16-r48)

# Closed

## R3: Distro kernel table is unverified and stale · high · closed

**What.** A hand-typed table of seven Linuxes and their kernels
(`data/distros.json`), two marked as guesses, drove the report's "ruled out"
and "recommended" lists. **If real.** (It was: on the G16 the report ruled
out "Ubuntu LTS (kernel 6.8)" while the kit's Ubuntu carries kernel 7.0.)
**Decided (2026-11-24, the owner): the report is about the kit's own Linuxes
only.** **Where it stands.** Closed by removal, not by a row: the table is
gone, each release's kernel is measured from its ISO into
`data/releases.json`, and a release too old for the computer is not offered.
[log](log/2026-11.md#2026-11-24-the-kernel-comes-from-the-kits-own-releases-r3-r46)

## R38: The installer's shell shares the countdown's console · critical · closed

**What.** Fedora's installer starts a root shell on the console the erase
countdown used, so a key pressed to cancel could go to the shell instead.
**If real.** A cancel nobody hears; the drives erased anyway.
**Closes when.** The countdown's console has no other reader.
**Where it stands.** Closed by removal, not by a row: the countdown left the
product (decided 2026-11-02, the owner; `upgrade-installer` 0.2.0, whose
frozen golden has no countdown screen). Its rig rows stay as history
(`v9-erase.csv` lines 40 to 43).
[log](log/2026-11.md#2026-11-02-the-last-click-is-the-commit-line-no-countdowns-the-file-copy-waits-r27-r33-r38-v9-v11-roadmap-items-2-21)

## F1: `break` inside `ForEach-Object` terminated the whole script · high · closed

**What.** `Get-HarvestFolderStats` limited work on large folders with a
45-second stopwatch and `break`. With no loop around it, PowerShell unwinds
past the function and ends the entire script, silently, with exit code 0.
**If real.** No error, no `state.json`, for anyone with a large Documents
or Pictures folder (the test machine's largest holds 447 files).
**Closes when.** The pipeline stops correctly and a test holds it there.
**Where it stands.** Closed: `Select-Object -First` replaced the `break`,
locked in by a harvester `-SelfTest` case (2026-08-22).
[log](log/2026-08.md#2026-08-22-the-four-fixed-defects-locked-in-by-self-tests-f1-f2-f3-f4)

## F2: `$args` collision reported zero Wi-Fi networks · high · closed

**What.** A local variable named `$args` inside a function hid PowerShell's
built-in `$args`. Passing it on sent nothing to `netsh`, so no profiles.
**If real.** The harvester cheerfully reported 0 networks on a machine with
14, and the person arrives in Linux with no Wi-Fi.
**Closes when.** The call reaches `netsh` with its arguments.
**Where it stands.** Closed: renamed to `$netshArgs` (2026-08-22). No direct
test (the bug sat on the live side of the parse seam), but the seam keeps
the parsing, where a silent empty result would hide, under test.
[log](log/2026-08.md#2026-08-22-the-four-fixed-defects-locked-in-by-self-tests-f1-f2-f3-f4)

## F3: UTF-8 SSIDs mangled · medium · closed

**What.** `Get-Content -Raw` reads as ANSI on PowerShell 5.1, turning
`<name>'s iPhone` into `<name>â€™s iPhone`.
**If real.** Any network name with a curly quote, accent or emoji made a
NetworkManager profile that never connects, looking like a broken Wi-Fi
driver rather than a text-encoding bug.
**Closes when.** The export is read with its declared encoding.
**Where it stands.** Closed: switched to `XmlDocument.Load()`, which honours
the declared encoding; harvester `-SelfTest` case (2026-08-22).
[log](log/2026-08.md#2026-08-22-the-four-fixed-defects-locked-in-by-self-tests-f1-f2-f3-f4)

## F4: Visual Studio rule could never match · low · closed

**What.** `(?<!Microsoft )Visual Studio (?!Code)` excluded "Microsoft Visual
Studio Community 2022": the very product the rule was written to flag, and
how nearly every real install is named.
**If real.** The app-risk database never warns about Visual Studio.
**Closes when.** The rule matches the real product name and a test holds it.
**Where it stands.** Closed: corrected to `Visual Studio (?!Code)`, locked in
by the scanner `-SelfTest` case "Microsoft Visual Studio Community 2022 must
match" (2026-08-22).
[log](log/2026-08.md#2026-08-22-the-four-fixed-defects-locked-in-by-self-tests-f1-f2-f3-f4)
