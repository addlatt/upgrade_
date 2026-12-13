#!/usr/bin/env bash
#
# Assemble the live-test USB kit into dist/kit/ - what actually goes on the
# stick for a physical V0 boot-handoff run - and verify every part of it
# before it leaves the tree.
#
#   ./make-kit.sh [--release ID] [--allow-dirty] [--no-windows] [--to DIR]
#
# --release names an entry in data/releases.json (default fedora-45). The kit
# carries that release's signed boot chain, installer and desktop images,
# fetched and checked against the table by rig/vm/fetch-release.sh, and says
# which release it is in release.json; the scanner and the job writer refuse
# it on a computer that cannot start it (decided 2026-10-03, the owner; R34).
#
# --release none builds the kit the person gets (roadmap item 24, decided
# 2026-11-07 and 2026-11-08, the owner): everything but the Linux. The
# window's picker fetches the release the person chooses onto the stick
# with upgrade-fetch.exe, checked against the same table. Write it to a
# stick with `upgrade-stick write ... --boot-size-gb 8`: the download goes
# on the boot volume, and the fetch refuses a stick without the room.
#
# One stick layout comes out, dist/kit/stick/ (copy its CONTENTS to the root
# of a FAT32 stick). It carries BOTH payloads - Fedora's signed shim+grub at
# EFI/BOOT/BOOTX64.EFI (the product path, Secure Boot on) and the unsigned
# UEFI Shell at EFI/SHELL/SHELLX64.EFI (the matrix rows) - plus the Windows
# side as one Rust product (decided 2026-10-11, the owner).
#
# One thing to start (decided 2026-12-12, the owner): the stick's root shows
# UPGRADE.exe and the upgrade_ folder, nothing else. The programs the window
# runs are in upgrade_/programs/, the technician's scripts in upgrade_/tools/,
# the readme at upgrade_/README.txt. What a reader fixed at the root (EFI,
# the installer's own folders, SHA256SUMS, KIT-MANIFEST.txt) stays there and
# is hidden by whatever writes the stick (upgrade-stick, upgrade-fetch). The
# layout's one home is evaluate/scan/src/kit.rs; step 7 asks it whether this
# folder keeps to it. No PowerShell ships on the stick since 2026-10-14: the
# three diagnostics are `upgrade-scan diag`, the storage-mode harness (V5) is
# `upgrade-prologue storage-mode`.
#
# --no-windows builds where there is no Windows to ask (a Linux machine, or
# the build half of .github/workflows/kit.yml). The two checks that need
# Windows are then not run here: the stick writer's self-test and a start of
# UPGRADE.exe. The manifest says they are owed. The workflow runs both on a
# Windows machine before it makes a release. Without the flag, a build with
# no powershell.exe is refused, as before.
#
# What is verified, in order - any failure stops the build:
#   1. the tree is committed (a row must map to a commit; --allow-dirty to
#      override, and the manifest then says so)
#   2. the Rust product's tests pass (./port-check.sh is the full check;
#      here: the Windows programs and the window build with their tests)
#   3. the one PowerShell holdover's self-test passes on Windows PowerShell
#      5.1 (the stick writer, which is not shipped) and schemas/check.py
#   4. the launchers' if-blocks carry no unescaped parenthesis
#   5. the EFI payload bits exist and are the ones the rig fetched
#      (rig/vm/fetch-payload-bits.sh; gitignored build inputs)
#   6. the grubenv block is exactly 1024 bytes with GRUB's header
#   7. after layout, the root holds only what the kit's layout names
#      (evaluate/scan/src/kit.rs) and SHA256SUMS re-verifies; with --to,
#      the copy re-verifies
#
# This script never writes to a device. --to copies into a DIRECTORY (a
# mounted stick, or a staging folder). The device writer is upgrade-stick.exe
# (evaluate/stick, R16; placed at dist/kit/upgrade-stick.exe, beside the
# stick's folder, never on the stick): point it at dist/kit/stick with
# --source and it partitions, formats, copies and re-verifies - after
# refusing everything that is not the one USB stick pointed at. Until R16's
# rows are earned again by the program, evaluate/windows/Write-UpgradeStick.ps1
# stays in the tree as the way back.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"
OUT="$ROOT/dist/kit"
BITS="$ROOT/rig/vm/artifacts/payload-bits"
PAYLOAD="$ROOT/upgrade_/windows/handoff-payload"

ALLOW_DIRTY=0 NO_WINDOWS=0 TO= RELEASE=fedora-45
while [ $# -gt 0 ]; do
    case "$1" in
        --allow-dirty) ALLOW_DIRTY=1; shift ;;
        --no-windows) NO_WINDOWS=1; shift ;;
        --to) TO=$2; shift 2 ;;
        --release) RELEASE=$2; shift 2 ;;
        *) echo "make-kit: unknown flag $1" >&2; exit 1 ;;
    esac
done

fail() { echo "make-kit: FAILED - $*" >&2; exit 1; }
step() { echo "make-kit: $*"; }

# --- 1. committed tree ------------------------------------------------------
GIT_REV=$(git rev-parse --short HEAD)
DIRTY=$(git status --porcelain --untracked-files=no | grep -v '^?? ' || true)
if [ -n "$DIRTY" ]; then
    if [ "$ALLOW_DIRTY" = 1 ]; then
        step "WARNING: tree has uncommitted changes; manifest will say dirty"
        GIT_STATE="dirty (uncommitted changes present at build time)"
    else
        fail "uncommitted changes in the tree - commit first so the evidence row maps to a commit (or --allow-dirty):
$DIRTY"
    fi
else
    GIT_STATE="clean"
fi

# --- 2. the Rust product's tests ----------------------------------------------
# (./port-check.sh is the whole check; the kit is never built from a tree whose crates fail)
for crate in evaluate/scan evaluate/harvest evaluate/job upgrade_/kickstart upgrade_/prologue; do
    (cd "$ROOT/$crate" && cargo test --locked --quiet >/dev/null 2>&1) || fail "cargo test fails in $crate (./port-check.sh)"
done
step "the Rust product's tests pass"

# --- 3. self-tests on Windows PowerShell 5.1 ---------------------------------
if [ "$NO_WINDOWS" = 1 ]; then
    step "WARNING: --no-windows: the stick writer's self-test and a start of UPGRADE.exe are not run; the manifest will say they are owed"
    WINDOWS_CHECKS="NOT RUN at this build (--no-windows): the stick writer's self-test on
                  Windows PowerShell 5.1 and a start of UPGRADE.exe on Windows are
                  owed before this kit is used (.github/workflows/kit.yml runs both);"
else
    command -v powershell.exe >/dev/null || fail "powershell.exe not reachable - the kit must be verified against Windows PowerShell 5.1 (or --no-windows: the two Windows checks are then owed, and the manifest says so)"
    WINDOWS_CHECKS="the one PowerShell holdover's self-test passed on Windows PowerShell 5.1;
                  UPGRADE.exe started on Windows;"
fi
PS() { powershell.exe -NoProfile -ExecutionPolicy Bypass "$@" 2>&1 | tr -d '\r'; }
selftest() {  # $1 = label, $2 = script path (WSL)
    local out
    out=$(PS -File "$(wslpath -w "$2")" -SelfTest) || true
    if echo "$out" | grep -q 'all checks passed'; then
        step "self-test passed: $1"
    else
        echo "$out" | tail -20 >&2
        fail "self-test did not pass: $1"
    fi
}
[ "$NO_WINDOWS" = 1 ] || selftest "stick writer" "$ROOT/evaluate/windows/Write-UpgradeStick.ps1"
# the installer's two steps (verify in %pre, outcome in %post): one static program, its
# parity test against the scripts it replaced runs first (needs a user namespace)
(cd "$ROOT/upgrade_/linux/installer" && cargo test --locked --quiet >/dev/null 2>&1) || fail "upgrade-installer tests fail (cd upgrade_/linux/installer && cargo test)"
(cd "$ROOT/upgrade_/linux/installer" && cargo build --locked --release --quiet --target x86_64-unknown-linux-musl) || fail "upgrade-installer does not build"
# a build with CARGO_TARGET_DIR set lands there, not in the crate's own target
# folder: reading the crate's folder then packed an old installer (2026-11-24)
INSTALLER_BIN="${CARGO_TARGET_DIR:-$ROOT/upgrade_/linux/installer/target}/x86_64-unknown-linux-musl/release/upgrade-installer"
# settle-in: the first-startup program, one self-contained file (Rust, static,
# decided 2026-09-27); its tests run before it is built into the kit
(cd "$ROOT/settle-in" && cargo test --locked --quiet >/dev/null 2>&1) || fail "settle-in tests fail (cd settle-in && cargo test)"
(cd "$ROOT/settle-in" && cargo build --locked --release --quiet --target x86_64-unknown-linux-musl) || fail "settle-in does not build"
SETTLE_IN_BIN="${CARGO_TARGET_DIR:-$ROOT/settle-in/target}/x86_64-unknown-linux-musl/release/settle-in"
SETTLE_IN_VERSION=$("$SETTLE_IN_BIN" --version | awk '{print $2}')
(cd "$ROOT/settle-in/window" && cargo build --locked --release --quiet) || fail "the settle-in window does not build"
SETTLE_IN_WINDOW="${CARGO_TARGET_DIR:-$ROOT/settle-in/window/target}/release/settle-in-window"
sh -n "$ROOT/settle-in/linux/upgrade_-settle-in.sh" || fail "the settle-in console hook does not parse"
# "Go back to Windows" carries wimlib-imagex (static, pinned source; built once into settle-in/target/wimlib/)
WIMLIB="$ROOT/settle-in/target/wimlib/wimlib-imagex"
[ -x "$WIMLIB" ] || "$ROOT/settle-in/tools/build-wimlib.sh" "$ROOT/settle-in/target/wimlib" >/dev/null || fail "wimlib-imagex does not build (settle-in/tools/build-wimlib.sh)"
# ... and, for the walk-away way back (R33, 2026-09-29), cabextract (Microsoft's
# catalog is an LZX cabinet; static, pinned source) and the gate (upgrade-gate.exe,
# Rust for Windows, started first in WinPE on the stick; its tests run first)
CABEXTRACT="$ROOT/settle-in/target/cabextract/cabextract"
[ -x "$CABEXTRACT" ] || "$ROOT/settle-in/tools/build-cabextract.sh" "$ROOT/settle-in/target/cabextract" >/dev/null || fail "cabextract does not build (settle-in/tools/build-cabextract.sh)"
GATE_EXE=$("$ROOT/settle-in/gate/build.sh") || fail "the gate (upgrade-gate.exe) does not build or its tests fail"
step "settle-in $SETTLE_IN_VERSION: tests pass, static build; window built"
grep -q 'boot-install' "$PAYLOAD/grub.cfg" || fail "grub.cfg lacks the boot-install branch"
grep -q 'boot-reclaim' "$PAYLOAD/grub.cfg" || fail "grub.cfg lacks the reclaim branch (RISKS R41)"
# the Ubuntu stick's menu (roadmap item 23): the same markers, the same mark, and never a start without `autoinstall`
for m in converted boot-verify boot-install 'save_env --file /EFI/BOOT/grubenv upg_fired'; do grep -q -- "$m" "$PAYLOAD/grub-ubuntu.cfg" || fail "grub-ubuntu.cfg lacks '$m'"; done
[ "$(grep -c '^ *linux ' "$PAYLOAD/grub-ubuntu.cfg")" = "$(grep -c '^ *linux  */casper/vmlinuz autoinstall ' "$PAYLOAD/grub-ubuntu.cfg")" ] || fail "grub-ubuntu.cfg starts Ubuntu's installer without autoinstall (it would ask the person, RISKS R45)"
grep -q '^ *linux  */casper/vmlinuz autoinstall upg.mode=reclaim ---$' "$PAYLOAD/grub-ubuntu.cfg" || fail "grub-ubuntu.cfg lacks the reclaim branch (RISKS R41)"
grep -q 'settle-in reclaim run' "$PAYLOAD/ks-reclaim.cfg" || fail "ks-reclaim.cfg does not run settle-in's reclaim"
! grep -qE '^(liveimg|part|clearpart|autopart|%include|ignoredisk)' "$PAYLOAD/ks-reclaim.cfg" || fail "ks-reclaim.cfg must install nothing"
# UPGRADE.exe: the window in front of the scripts (Rust, decided 2026-09-27);
# its tests run before it is built for Windows (upgrade_/windows/window/build.sh)
UPGRADE_EXE=$("$ROOT/upgrade_/windows/window/build.sh") || fail "the window (UPGRADE.exe) does not build or its tests fail"
# run a copy from Windows' temp folder: started from \\wsl.localhost it hung here
# and never ran (first kit build, 2026-09-27; likely Windows' prompt for a
# program on a network path), while copies in temp started every time
if [ "$NO_WINDOWS" = 1 ]; then
step "UPGRADE.exe built, tests pass (not started: --no-windows)"
else
WINTMP=$(powershell.exe -NoProfile -Command '[IO.Path]::GetTempPath()' | tr -d '\r')
cp "$UPGRADE_EXE" "$(wslpath "$WINTMP")upgrade-window-probe.exe" || fail "could not copy UPGRADE.exe to Windows' temp folder"
timeout 60 powershell.exe -NoProfile -Command "\$p = Start-Process -FilePath '${WINTMP}upgrade-window-probe.exe' -ArgumentList '--version' -Wait -PassThru -WindowStyle Hidden; exit \$p.ExitCode" >/dev/null 2>&1 || fail "UPGRADE.exe does not start on Windows (--version)"
rm -f "$(wslpath "$WINTMP")upgrade-window-probe.exe"
step "UPGRADE.exe built, tests pass, starts on Windows"
fi
# the Windows side's Rust programs (RISKS R32)
RUST_EXES=$("$ROOT/build-rust.sh") || fail "the Rust binaries do not build (build-rust.sh)"
step "Rust binaries built: $(echo "$RUST_EXES" | xargs -n1 basename | tr '\n' ' ')"

# --- .cmd launchers: an unescaped ( or ) in an echo inside an if-block closes
# the block early in cmd, and the lines after it run unconditionally. The
# data-loss launcher did exactly that on the Aspire (2026-09-17 and -20): it
# paused and exited right after writing the job (RISKS R18).
for c in "$ROOT"/evaluate/windows/usb-kit/*.cmd; do
    bad=$(awk '/^if .*\(\r?$/ {inb=1; next} /^\)/ {inb=0} inb && /echo.*[()]/ && !/\^[()]/ {print FILENAME":"NR": "$0}' "$c")
    [ -z "$bad" ] || fail "unescaped parenthesis inside an if-block (write ^( and ^)): $bad"
done
(cd "$ROOT" && python3 schemas/check.py >/dev/null) || fail "schemas/check.py failed - the contracts the prologue and the outcome step write against are broken"
step "schemas check passed"

# --- 5. payload bits --------------------------------------------------------
[ -f "$BITS/Shell.efi" ] || fail "missing $BITS/Shell.efi - run rig/vm/fetch-payload-bits.sh"
# the release: its boot chain, installer and desktop images, each checked
# against data/releases.json (fetch-release.sh refuses any other bytes)
if [ "$RELEASE" != none ]; then
"$ROOT/rig/vm/fetch-release.sh" "$RELEASE" >/dev/null || fail "release $RELEASE could not be fetched or does not match data/releases.json (rig/vm/fetch-release.sh $RELEASE)"
REL="$ROOT/rig/vm/artifacts/releases/$RELEASE"
RBITS="$REL/bits"
RJ="$REL/release.json.table"
rq() { python3 -c "import json,sys; j=json.load(open('$RJ')); print($1)"; }
[ -n "$(rq "j.get('Installer') or ''")" ] || fail "release $RELEASE has no unattended installer in data/releases.json"
NETINST_SRC=$(rq "j['Netinst']['Url']")
# the shim payload's grub MUST be the install-media build (reads EFI/BOOT/grub.cfg)
grep -q 'save_env' <(strings -n 6 "$RBITS/EFI/BOOT/grubx64.efi") || fail "grubx64.efi lacks save_env - wrong GRUB build"
step "release $RELEASE ($(rq "j['Name']")): boot chain, installer and desktop images match data/releases.json"
else
step "release none: the window fetches the one the person picks (upgrade-fetch.exe, data/releases.json)"
fi

# --- 6. the grubenv block ---------------------------------------------------
[ "$(stat -c %s "$PAYLOAD/grubenv")" = 1024 ] || fail "grubenv is not 1024 bytes"
[ "$(head -c 25 "$PAYLOAD/grubenv")" = "# GRUB Environment Block" ] || fail "grubenv lacks the GRUB header"
grep -q 'upg_fired' "$PAYLOAD/grub.cfg" || fail "grub.cfg does not set upg_fired"
grep -q 'boot-verify' "$PAYLOAD/grub.cfg" || fail "grub.cfg lacks the V1 boot-verify branch"
grep -q 'GRUB_FIRED_VAR: &str = "upg_fired"' "$ROOT/upgrade_/prologue/src/lib.rs" || fail "the prologue and grub.cfg disagree on the marker variable"
grep -q 'fired.txt' "$ROOT/upgrade_/prologue/src/verify.rs" && grep -q 'fired.txt' "$PAYLOAD/startup.nsh" || fail "the verify handoff and startup.nsh disagree on the marker file"

PROLOGUE_VERSION=$(grep -m1 '^version' "$ROOT/upgrade_/prologue/Cargo.toml" | cut -d'"' -f2)

# --- layout: ONE stick, both payloads --------------------------------------
rm -rf "$OUT"
D="$OUT/stick"
mkdir -p "$D/EFI/BOOT" "$D/EFI/SHELL"
crlf() { sed 's/\r$//; s/$/\r/' "$1" > "$2"; }
# the one thing at the root a person starts; everything else of ours is under upgrade_/
# (the layout: evaluate/scan/src/kit.rs)
PROGRAMS="$D/upgrade_/programs"; TOOLS="$D/upgrade_/tools"
mkdir -p "$PROGRAMS" "$TOOLS"
cp "$UPGRADE_EXE"                   "$D/UPGRADE.exe"
crlf "$PAYLOAD/README.txt"          "$D/upgrade_/README.txt"
for exe in $RUST_EXES; do case "$(basename "$exe")" in upgrade-stick.exe) cp "$exe" "$D/../upgrade-stick.exe" ;; *) cp "$exe" "$PROGRAMS/$(basename "$exe")" ;; esac; done
for c in "$ROOT"/evaluate/windows/usb-kit/*.cmd; do crlf "$c" "$TOOLS/$(basename "$c")"; done
# signed payload: the product path, at the removable-media default location
# (the release's own shim and GRUB; with --release none the fetch puts them here)
if [ "$RELEASE" != none ]; then
cp "$RBITS/EFI/BOOT/BOOTX64.EFI" "$D/EFI/BOOT/BOOTX64.EFI"
cp "$RBITS/EFI/BOOT/grubx64.efi" "$D/EFI/BOOT/grubx64.efi"
fi
cp "$PAYLOAD/grub.cfg"  "$D/EFI/BOOT/grub.cfg"
cp "$PAYLOAD/grubenv"   "$D/EFI/BOOT/grubenv"
# the same menu for a stick that carries Ubuntu: Ubuntu's GRUB reads it from boot/grub/
# (upgrade-fetch leaves the disc's own out); on a Fedora stick nothing reads it
mkdir -p "$D/boot/grub"
cp "$PAYLOAD/grub-ubuntu.cfg" "$D/boot/grub/grub.cfg"
# unsigned payload: the matrix rows (Test-Handoff.ps1 -Payload shell)
cp "$BITS/Shell.efi"    "$D/EFI/SHELL/SHELLX64.EFI"
cp "$PAYLOAD/startup.nsh" "$D/startup.nsh"
# V1: the unmodified Fedora installer boot files, and the %pre verifier.
# grub.cfg boots them only when upgrade_/boot-verify exists on the stick
# (the rig's v1.sh puts it there beside job.json + ks.cfg); without it the
# stick is the V0 marker stick, unchanged.
mkdir -p "$D/upgrade_"
if [ "$RELEASE" != none ]; then
mkdir -p "$D/images/pxeboot"
cp "$RBITS/images/pxeboot/vmlinuz"    "$D/images/pxeboot/vmlinuz"
cp "$RBITS/images/pxeboot/initrd.img" "$D/images/pxeboot/initrd.img"
cp "$RBITS/images/install.img"        "$D/images/install.img"
fi
cp "$INSTALLER_BIN" "$D/upgrade_/upgrade-installer"
# reclaim (R41): the kickstart grub.cfg starts on a converted stick Linux has marked; it installs nothing
sed 's/\r$//' "$PAYLOAD/ks-reclaim.cfg" > "$D/upgrade_/ks-reclaim.cfg"
# settle-in and its service; the outcome step installs them only if their checksums match SHA256SUMS
mkdir -p "$D/upgrade_/settle-in"
cp "$SETTLE_IN_BIN" "$D/upgrade_/settle-in/settle-in"
sed 's/\r$//' "$ROOT/settle-in/linux/upgrade_-settle-in.service" > "$D/upgrade_/settle-in/upgrade_-settle-in.service"
cp "$SETTLE_IN_WINDOW" "$D/upgrade_/settle-in/settle-in-window"
sed 's/\r$//' "$ROOT/settle-in/linux/upgrade_-settle-in.desktop" > "$D/upgrade_/settle-in/upgrade_-settle-in.desktop"
sed 's/\r$//' "$ROOT/settle-in/linux/upgrade_-settle-in.sh" > "$D/upgrade_/settle-in/upgrade_-settle-in.sh"
sed 's/\r$//' "$ROOT/settle-in/linux/org.upgrade.settle-in.policy" > "$D/upgrade_/settle-in/org.upgrade.settle-in.policy"
cp "$WIMLIB" "$D/upgrade_/settle-in/wimlib-imagex"
cp "$CABEXTRACT" "$D/upgrade_/settle-in/cabextract"
cp "$GATE_EXE" "$D/upgrade_/settle-in/upgrade-gate.exe"
sed 's/\r$//' "$ROOT/settle-in/linux/upgrade_-go-back-to-windows.desktop" > "$D/upgrade_/settle-in/upgrade_-go-back-to-windows.desktop"
# "Bring my files from Windows" (the pull, 2026-11-07): installed only on keep-Windows
sed 's/\r$//' "$ROOT/settle-in/linux/upgrade_-bring-files.desktop" > "$D/upgrade_/settle-in/upgrade_-bring-files.desktop"
# the desktops: Fedora's own live squashfs images, unmodified, one per
# desktop the intent capture offers (rig/vm/fetch-release.sh). The
# kickstart's liveimg line names one of them; the verify step reads it back
# against SHA256SUMS in the live session before anything is installed.
if [ "$RELEASE" != none ]; then
mkdir -p "$D/upgrade_/LiveOS"
for d in gnome kde; do
    [ -f "$RBITS/LiveOS/$d.squashfs" ] || fail "release $RELEASE has no '$d' desktop image (the launchers offer gnome and kde)"
    cp "$RBITS/LiveOS/$d.squashfs" "$D/upgrade_/LiveOS/$d.squashfs"
done
# which release this stick carries (the job writer reads it and refuses one
# the scan found this computer cannot start), and the installed system's boot
# files' SBAT facts from the table (the scanner judges them; the images they
# came from are pinned by sha256 above)
python3 - "$RJ" "$D" <<'PY'
import json, os, sys
j = json.load(open(sys.argv[1])); d = sys.argv[2]
rel = {'id': j['Id'], 'name': j['Name'], 'family': j['Family'], 'release': j['Id'].rsplit('-', 1)[-1], 'measured': j['Measured']}
open(os.path.join(d, 'release.json'), 'w').write(json.dumps(rel, indent=2) + '\n')
bc = os.path.join(d, 'upgrade_', 'boot-chain'); os.makedirs(bc, exist_ok=True)
for b in j['Boot'] if isinstance(j['Boot'], list) else [j['Boot']]:
    if not b['Role'].startswith('installed '): continue
    name = b['Role'].split(' ', 1)[1] + '-' + os.path.splitext(b['File'])[0]
    open(os.path.join(bc, name + '.sbat'), 'w').write(b['Sbat'] + '\n')
    lv = b['SbatLevel'] if isinstance(b['SbatLevel'], list) else ([b['SbatLevel']] if b['SbatLevel'] else [])
    if lv: open(os.path.join(bc, name + '.sbatlevel'), 'w').write('\n'.join(lv) + '\n')
PY
fi

# --- manifest + checksums -----------------------------------------------------
if [ "$RELEASE" != none ]; then
RELEASE_LINES=$(cat <<REL
release:          $RELEASE ($(rq "j['Name']"), measured $(rq "j['Measured']")) - data/releases.json; release.json on this stick
  shim            $(sha256sum "$RBITS/EFI/BOOT/BOOTX64.EFI" | cut -c1-64)   -> EFI/BOOT/BOOTX64.EFI
  grub            $(sha256sum "$RBITS/EFI/BOOT/grubx64.efi" | cut -c1-64)   -> EFI/BOOT/grubx64.efi
  install.img     $(sha256sum "$RBITS/images/install.img" | cut -c1-64)   -> images/install.img (+ pxeboot vmlinuz, initrd.img)
  from installer: $NETINST_SRC
$(rq "chr(10).join('  %-15s %s  <- %s' % (x['Id'] + ' image', x['ImageSha256'], x['Url']) for x in (j['Desktops'] if isinstance(j['Desktops'], list) else [j['Desktops']]))")
REL
)
else
RELEASE_LINES="release:          none - the window fetches the one the person picks (upgrade-fetch.exe $(grep -m1 '^version' "$ROOT/evaluate/fetch/Cargo.toml" | cut -d'"' -f2)), checked against data/releases.json"
fi
RELEASE_LINES="$RELEASE_LINES
  Shell.efi       $(sha256sum "$BITS/Shell.efi" | cut -c1-64)   -> EFI/SHELL/SHELLX64.EFI"
(cd "$D" && find . -type f ! -name SHA256SUMS ! -name KIT-MANIFEST.txt | sort | xargs sha256sum > SHA256SUMS)
crlf /dev/stdin "$D/KIT-MANIFEST.txt" <<MANIFEST
upgrade_ kit  -  one stick, both payloads, the Windows side in Rust
built:            $(date -u +%Y-%m-%dT%H:%M:%SZ)
commit:           $GIT_REV ($GIT_STATE)
prologue:         upgrade-prologue.exe $PROLOGUE_VERSION (the handoff, the resume, the return, the slot and its guard)
window:           UPGRADE.exe $(grep -m1 '^version' "$ROOT/upgrade_/windows/window/Cargo.toml" | cut -d'"' -f2)  $(sha256sum "$UPGRADE_EXE" | cut -c1-64)   (Verify and the probe behind --developer)
settle-in:        $SETTLE_IN_VERSION  $(sha256sum "$SETTLE_IN_BIN" | cut -c1-64)   -> upgrade_/settle-in/settle-in
rust programs:    $(for e in upgrade-scan upgrade-harvest upgrade-job upgrade-prologue upgrade-fetch; do printf '%s %s  ' "$e.exe" "$(sha256sum "$PROGRAMS/$e.exe" | cut -c1-64)"; done)   -> upgrade_/programs/
toolchain:        $("$ROOT/build-rust.sh" --toolchain)   (RISKS R14: rebuild-check.sh proves a second checkout gives these bytes)
$RELEASE_LINES
verified at build: the Rust product's tests pass;
                  $WINDOWS_CHECKS
                  grubenv block 1024 B with GRUB header.
files (sha256):   SHA256SUMS in this folder - re-check with: sha256sum -c SHA256SUMS
MANIFEST
(cd "$D" && sha256sum -c --quiet SHA256SUMS) || fail "checksum re-verify failed in $D"
# the root shows one program: the kit's own layout judges the folder just built
(cd "$ROOT/evaluate/scan" && UPGRADE_KIT_ROOT="$D" cargo test --locked --quiet --lib kit::tests::the_built_kit_keeps_to_the_layout -- --ignored >/dev/null 2>&1) || fail "the stick's root holds something the layout has no place for, or a program is missing (cd evaluate/scan && UPGRADE_KIT_ROOT=$D cargo test --lib kit::tests::the_built_kit -- --ignored --nocapture)"
step "the stick's root shows UPGRADE.exe and upgrade_ only"
step "wrote $D (commit $GIT_REV, prologue $PROLOGUE_VERSION)"

# --- optional copy to a directory (a mounted stick) ---------------------------
if [ -n "$TO" ]; then
    [ -d "$TO" ] || fail "--to $TO is not a directory (this script never writes to a device; mount the stick and point at its root)"
    cp -r "$D"/. "$TO"/
    sync
    (cd "$TO" && sha256sum -c --quiet SHA256SUMS) || fail "the copy at $TO does not verify against SHA256SUMS"
    step "copied the stick layout to $TO and re-verified every file"
fi
