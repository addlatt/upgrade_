#!/usr/bin/env bash
#
# The prologue as product code, on the Hyper-V rig (RISKS R18 step 1b, the
# shrink, the handoff): the one-click flow RUN-CONVERT.cmd drives on a real
# machine, run against a copy of UPGRIGHV.fresh.vhdx - the UNSHRUNK
# install-day disk (C: 85.8 GB, 100 MiB ESP, Windows only, BitLocker off).
# Not pre-install.vhdx: that one was shrunk by hand for the V1b bench and
# already carries a 32 GiB gap, so a prologue run on it would never have
# to shrink anything. Fault injection: `fsutil dirty set C:` before the
# flow, so the prologue must confirm the flag by the online scan, read the
# disk-health guardrail, schedule the spot-fix, restart, read the check's
# outcome, re-measure by both paths, take the fork, shrink C:, arm the
# handoff and restart into the installer - then the install runs exactly
# as in v2.sh and the existing v2-verdict writes its row too.
#
#   prologue.sh prepare       VM off: copy fresh.vhdx -> UPGRIGHV.prologue.vhdx (Windows side),
#                             swap it in at SCSI 0:0 (main disk out), Windows Boot Manager first
#   prologue.sh stick         MODE=prologue v1.sh stick (bench + autoshutdown markers; NO boot-install -
#                             the prologue writes that itself when it arms)
#   prologue.sh windows       power on, wait for PS Direct (no GRUB on this disk)
#   prologue.sh update-clear  let a Windows update that waits for a restart finish first (else the
#                             prologue's R25 restart drops the injected flag; 2026-10-07), record it
#   prologue.sh dirty         fsutil dirty set C: (the fault), record fsutil's answer
#   prologue.sh autologon off|on   the guest's AutoAdminLogon (the rig template signs itself in;
#                             the walk-away row needs NOBODY signed in when the resume fires -
#                             prologue 0.3.0, SYSTEM at startup); records artifacts/autologon.txt
#   prologue.sh probe         the walk-away probe (prologue -Probe) on a fresh copy with autologon off:
#                             prepare -> stick -> windows -> autologon off -> -Probe -> restart -> the
#                             SYSTEM task writes the row to the stick -> pulled -> transported verbatim
#                             into docs/validation-results/walkaway-probe.csv -> restore
#   prologue.sh storage-mode  the V5 one-click flow (upgrade-prologue storage-mode start --bench --no-prompt) on a fresh
#                             copy with autologon off: leg-1 scan -> Safe Mode once through the copied boot
#                             entry -> the SYSTEM task restarts from Safe Mode -> leg-2 scan as SYSTEM ->
#                             mode-unchanged (a VM has no SATA mode to flip) -> cleanup -> record pulled ->
#                             v5-verdict.py --from-run -> v5-controller-mode.csv (plumbing rows) -> restore
#   prologue.sh convert       run the stick's RUN-CONVERT.cmd through cmd with CONVERT on stdin;
#                             the prologue restarts the guest for the disk check
#   prologue.sh wait-off [s]  wait until the guest powers itself off: check restart -> resume ->
#                             shrink -> arm -> installer -> first Linux boot -> autoshutdown
#                             (screenshots every 60 s into artifacts/prologue/progress/)
#   prologue.sh inspect LABEL offline GPT + ESP manifest of the prologue disk
#   prologue.sh cycle linux|windows TAG   as v2.sh; the windows cycle waits for the prologue's
#                             own return record (prologue-return.json) and pulls every record
#   prologue.sh verdict       prologue-verdict.py -> docs/validation-results/r18-prologue.csv,
#                             then v2-verdict.py -> v2-install.csv (the install row)
#   prologue.sh service       (after run, slot applied) servicing simulated: Windows via GRUB, the kept copy put back
#                             over the slot, restart, Windows via GRUB, the guard's history entry awaited (R22, step 12)
#   prologue.sh rollback      VM off, after the cycles: Windows via GRUB leaves the bench command on the stick,
#                             Linux boots and runs `settle-in rollback` (decided 2026-10-12), record pulled,
#                             ESP inspected offline, then a keyless start must bring Windows up
#                             directly -> rollback-verdict.py -> r21-rollback.csv
#   prologue.sh restore       VM off: main UPGRIGHV.vhdx back, prologue disk detached
#   prologue.sh clean-slate   (Windows up, any fresh copy) the forced fallback's stop (roadmap item 20,
#                             2026-10-17): v1.sh's job with intent.path turned to clean-slate, no erase
#                             sentence; the prologue must stop at revalidate before any restart, C:
#                             unshrunk, nothing armed -> prologue-verdict.py -> r18-prologue.csv
#                             (A defaults to artifacts/prologue-clean-slate)
#   prologue.sh run           prepare -> stick -> windows -> inspect pre -> update-clear -> dirty -> autologon off
#                             -> update-recheck -> convert -> wait-off
#                             -> inspect post-install -> cycle windows w1 -> cycle linux l1
#                             -> cycle windows w2 -> cycle linux l2 -> inspect post-cycles -> verdict
#
# Secure Boot off (Hyper-V template clause). Rows are written by the verdict
# scripts, never by hand. Rig traps obeyed: PS Direct "up" probe matches the
# hostname exactly; shell values never interpolated into Python; evict the
# page cache before every WSL read of a Windows-written file.
set -euo pipefail
SELF=$(readlink -f "${BASH_SOURCE[0]}")
cd "$(dirname "$SELF")"
VMNAME=${VMNAME:-UPGRIGHV}
A=${A:-artifacts/prologue}
[ "${1:-}" = clean-slate ] && [ "$A" = artifacts/prologue ] && A=artifacts/prologue-clean-slate
HV=/mnt/c/upgrade-rig/hv
MAIN_VHDX_WIN="C:\\upgrade-rig\\hv\\vm\\$VMNAME.vhdx"
FRESH_VHDX_WIN="C:\\upgrade-rig\\hv\\vm\\$VMNAME.fresh.vhdx"
PRO_VHDX="$HV/vm/$VMNAME.prologue.vhdx"
PRO_VHDX_WIN="C:\\upgrade-rig\\hv\\vm\\$VMNAME.prologue.vhdx"
GUEST_STATE='C:\ProgramData\upgrade_\prologue'
CSV=../../docs/validation-results/r18-prologue.csv
CSV_V2=../../docs/validation-results/v2-install.csv
HARNESS_VERSION=0.1.0-hv
FIRMWARE='Hyper-V UEFI Release v4.1'
WIN_DOWNS=${WIN_DOWNS:-2}

VMPS1="$(wslpath -w vm.ps1)"
PS()  { powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$VMPS1" "$@" -Name "$VMNAME" < /dev/null; }
PSC() { powershell.exe -NoProfile -Command "$1" < /dev/null; }
vm_state() { PSC "(Get-VM $VMNAME).State" | tr -d '\r\n '; }
need_off() { s=$(vm_state); [ "$s" = Off ] || { echo "prologue: VM must be Off (state: $s)" >&2; exit 1; }; }
guest() { PS ps "$1" 2>&1 | tr -d '\r'; }
evict() { python3 -c 'import os,sys; fd=os.open(sys.argv[1],os.O_RDONLY); os.posix_fadvise(fd,0,0,os.POSIX_FADV_DONTNEED); os.close(fd)' "$1"; }
stick_letter() { guest '(Get-Volume -FileSystemLabel UPGV0 -ErrorAction SilentlyContinue | Select-Object -First 1).DriveLetter' | tr -d ' \n'; }
shot() { PS shot "C:\\upgrade-rig\\hv\\shots\\prologue-$1.png" >/dev/null 2>&1 || true; cp "$HV/shots/prologue-$1.png" "$A/" 2>/dev/null || true; }
wait_off() {
    t0=$(date +%s); mkdir -p "$A/progress"; n=0
    while [ "$(vm_state)" != Off ]; do
        [ $(( $(date +%s) - t0 )) -ge "${1:-5400}" ] && { shot stuck; echo "prologue: not Off within ${1:-5400} s" >&2; return 2; }
        sleep 15; n=$((n+1))
        if [ $((n % 4)) -eq 0 ]; then PS shot "C:\\upgrade-rig\\hv\\shots\\prologue-progress.png" >/dev/null 2>&1 || true; cp "$HV/shots/prologue-progress.png" "$A/progress/$(printf '%04d' $((n/4))).png" 2>/dev/null || true; fi
    done
    echo "prologue: Off after $(( $(date +%s) - t0 )) s"
}
wait_windows() { t0=$(date +%s); while :; do guest 'hostname' 2>/dev/null | grep -qx 'UPGRIGHV' && { echo "prologue: Windows up after $(( $(date +%s) - t0 )) s"; return 0; }; [ $(( $(date +%s) - t0 )) -ge "${1:-600}" ] && { shot win-stuck; echo "prologue: no Windows within ${1:-600} s" >&2; return 2; }; sleep 10; done; }
# GRUB's bench timeout is 10 s from the menu, which appears about 10 s after the start: the first key
# must land inside that window and it stops the countdown. Downs first, no pauses, the screenshot after
# (the service step of 2026-10-10 lost the race with a screenshot and paced keys: Fedora booted instead)
pick_windows() { for i in $(seq 1 "$WIN_DOWNS"); do PS key 40; done; shot "grub-selected-${1:?tag}"; }
slot_applied_utc() { [ -s "$1" ] && python3 -c 'import json,sys; print((json.load(open(sys.argv[1])).get("windows_slot") or {}).get("applied_utc",""))' "$1" 2>/dev/null || true; }
stick_offline() {
    # the guest is Off: read the stick's records from its VHDX (converted to a raw image; shell values never interpolated into Python)
    local raw="${A:?}/stick-${1:?}.raw"; rm -f "$raw"
    qemu-img convert -f vhdx -O raw "$HV/vm/v1-stick.vhdx" "$raw" || { echo "prologue: could not read the stick image" >&2; return 2; }
    for f in prologue.json prologue-return.json outcome.json boots.log job.json ks.cfg rollback.json bench-command.out; do mtype -i "$raw@@1M" "::/upgrade_/$f" > "$A/$f" 2>/dev/null || rm -f "${A:?}/${f:?}"; done
    for f in prologue.log verify.json verify.log outcome.log efibootmgr-after.txt windows-slot.json tools.jsonl post.log grub.cfg; do mtype -i "$raw@@1M" "::/upgrade_/report/$f" > "$A/$f" 2>/dev/null || rm -f "${A:?}/${f:?}"; done
    rm -f "$raw"; echo "prologue: stick read offline ($1)"
}
pull() {  # $1 guest path, $2 local name
    guest "Get-Content '$1' -Raw -ErrorAction SilentlyContinue" > "$A/$2" 2>/dev/null || true
    if [ ! -s "$A/$2" ] || grep -q "Cannot find path" "$A/$2"; then rm -f "$A/$2"; fi
}
pull_all() {
    L=$(stick_letter)
    if [ -n "$L" ]; then
        for f in prologue.json prologue-return.json outcome.json boots.log job.json ks.cfg; do pull "${L}:\\upgrade_\\$f" "$f"; done
        for f in prologue.log verify.json verify.log outcome.log efibootmgr-after.txt windows-slot.json post.log grub.cfg; do pull "${L}:\\upgrade_\\report\\$f" "$f"; done
    fi
    for f in state.json state-stopped.json state-returned.json prologue.log windows-slot.json; do pull "$GUEST_STATE\\$f" "guest-$f"; done
    guest "bcdedit /enum firmware | Select-String 'identifier|description|path'" > "$A/bcd-firmware-${1:-x}.txt" 2>/dev/null || true
}

case "${1:-}" in
prepare)
    need_off; mkdir -p "$A"
    [ -f "$HV/vm/$VMNAME.fresh.vhdx" ] || { echo "prologue: $VMNAME.fresh.vhdx missing" >&2; exit 1; }
    PSC "Get-VMHardDiskDrive $VMNAME | Where-Object { \$_.Path -notlike '*stick*' } | Remove-VMHardDiskDrive"
    echo "prologue: copying fresh.vhdx -> prologue.vhdx on the Windows side..."
    PSC "Copy-Item -Path '$FRESH_VHDX_WIN' -Destination '$PRO_VHDX_WIN' -Force"
    evict "$PRO_VHDX" || true
    PSC "Add-VMHardDiskDrive -VMName $VMNAME -ControllerType SCSI -ControllerNumber 0 -ControllerLocation 0 -Path '$PRO_VHDX_WIN'"
    PSC "\$fw = Get-VMFirmware -VMName $VMNAME; \$win = \$fw.BootOrder | Where-Object { \$_.FirmwarePath -like '*bootmgfw.efi' } | Select-Object -First 1; \$rest = \$fw.BootOrder | Where-Object { \$_ -ne \$win }; if (\$win) { Set-VMFirmware -VMName $VMNAME -BootOrder (@(\$win) + \$rest) }; 'first: ' + (Get-VMFirmware -VMName $VMNAME).BootOrder[0].FirmwarePath"
    PS disk list
    ;;
stick)   MODE=prologue ./v1.sh stick ;;
windows)
    # WSL keeps what it just wrote (the stick image, its VHDX, the kit) in its
    # page cache and Hyper-V then cannot allocate the guest's RAM ("Insufficient
    # system resources", storage-mode runs 1 and 6): evict before every start
    for f in "$HV/vm/v1-stick.vhdx" "$PRO_VHDX" artifacts/v1-stick.img ../../dist/kit/stick/upgrade_/LiveOS/*.squashfs ../../dist/kit/stick/images/install.img; do evict "$f" 2>/dev/null || true; done
    # and the build outputs (2026-10-08: cargo's target dirs starved three starts), then wait for room
    python3 evict-builds.py --wait
    PS start; wait_windows 900 ;;
update-clear)
    # The fresh rig disk carries a Windows update waiting for a restart (CBS
    # RebootPending; first met 2026-10-07, the first run with the prologue's R25
    # gate, 0.9.0+). The gate restarts before the disk check, and a clean restart
    # drops a dirty bit set by fsutil: the guest's System log showed NTFS 98
    # "healthy" at the next mount and no autochk (run 2, r18-prologue.csv line
    # 13, flag-not-confirmed). So the bench lets the update finish first, and
    # records what it read before and after in update-before.txt.
    mkdir -p "$A"
    rd() { echo "\$c = Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending'; \$w = Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired'; '$1: cbs=' + \$c + ' wu=' + \$w"; }
    guest "$(rd before)" | tee "$A/update-before.txt"
    if grep -q 'True' "$A/update-before.txt"; then
        echo "prologue: an update waits for a restart; restarting the guest once before the flag is injected"
        guest 'shutdown /r /t 0' >/dev/null 2>&1 || true
        sleep 45; wait_windows 900
        guest "$(rd after)" | tee -a "$A/update-before.txt"
        grep -q 'after: cbs=False wu=False' "$A/update-before.txt" || { echo "prologue: the update is still waiting after a restart - read $A/update-before.txt" >&2; exit 1; }
    fi
    ;;
update-recheck)
    # The same read again, just before convert: on 2026-10-16 update-clear read no
    # update waiting, then one queued itself in the minutes after the flag was set,
    # the prologue's update restart cleared the flag (r18-prologue.csv line 21,
    # flag-not-confirmed). If one waits now: restart once, then set the flag again.
    rd() { echo "\$c = Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending'; \$w = Test-Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired'; '$1: cbs=' + \$c + ' wu=' + \$w"; }
    guest "$(rd recheck)" | tee -a "$A/update-before.txt"
    if tail -1 "$A/update-before.txt" | grep -q 'True'; then
        echo "prologue: an update queued itself after the flag was set; restarting once and setting the flag again"
        guest 'shutdown /r /t 0' >/dev/null 2>&1 || true
        sleep 45; wait_windows 900
        guest "$(rd after-recheck)" | tee -a "$A/update-before.txt"
        tail -1 "$A/update-before.txt" | grep -q 'cbs=False wu=False' || { echo "prologue: the update is still waiting after a restart - read $A/update-before.txt" >&2; exit 1; }
        "$SELF" dirty
    fi
    ;;
dirty)
    mkdir -p "$A"
    guest 'fsutil dirty set C:; fsutil dirty query C:' | tee "$A/dirty.txt"
    grep -q 'is Dirty' "$A/dirty.txt" || { echo "prologue: the flag did not set" >&2; exit 1; }
    ;;
autologon)
    mkdir -p "$A"; v=${2:?off|on}; [ "$v" = off ] && n=0 || n=1
    # the unattend template's AutoLogon is the Winlogon key; PS Direct needs no
    # interactive session, so the bench keeps working with it off
    guest "Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon' -Name AutoAdminLogon -Value '$n' -Type String; 'AutoAdminLogon=' + (Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon').AutoAdminLogon" | tee "$A/autologon.txt"
    grep -q "AutoAdminLogon=$n" "$A/autologon.txt" || { echo "prologue: autologon did not switch" >&2; exit 1; }
    ;;
probe) "$SELF" prepare; "$SELF" stick; "$SELF" probe-run ;;
probe-run)
    # the guest side alone (after prepare + stick): a retry when the host could not start the VM
    "$SELF" windows; "$SELF" autologon off
    L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume in the guest" >&2; exit 1; }
    guest "Remove-Item -Recurse -Force '$GUEST_STATE' -ErrorAction SilentlyContinue; Remove-Item ${L}:\\upgrade_\\probe.json,${L}:\\upgrade_\\walkaway-probe.csv -Force -ErrorAction SilentlyContinue"
        guest "& ${L}:\\upgrade_\\programs\\upgrade-prologue.exe probe --stick ${L}:" | tee "$A/probe-start.log"
    grep -q 'restarting in 15 s' "$A/probe-start.log" || { echo "prologue: the probe did not reach a restart - read $A/probe-start.log" >&2; exit 1; }
    # the guest can take longer than its 15 s to actually go down: wait for a NEW boot
    # (LastBootUpTime changes), not merely for PS Direct to answer (run 1: it answered
    # the old session 2 s in, and the bench fell over the restart)
    boot0=$(guest '(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString("o")' 2>/dev/null || true); t0=$(date +%s)
    until b=$(guest '(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString("o")' 2>/dev/null || true); [ -n "$b" ] && [ "$b" != "$boot0" ]; do
        [ $(( $(date +%s) - t0 )) -ge 600 ] && { echo "prologue: no new boot within 600 s" >&2; break; }; sleep 10
    done
    echo "prologue: new boot after $(( $(date +%s) - t0 )) s"
    L=$(stick_letter || true); t0=$(date +%s)
    until guest "Test-Path ${L}:\\upgrade_\\probe.json" 2>/dev/null | grep -q True; do [ $(( $(date +%s) - t0 )) -ge 300 ] && { echo "prologue: no probe.json within 300 s" >&2; break; }; sleep 10; done
    guest "query user 2>&1 | Out-String" > "$A/probe-sessions.txt" 2>/dev/null || true
    pull "${L}:\\upgrade_\\probe.json" probe.json; pull "${L}:\\upgrade_\\walkaway-probe.csv" walkaway-probe.csv; pull "${L}:\\upgrade_\\report\\probe.log" probe.log
    for f in state-probe.json prologue.log; do pull "$GUEST_STATE\\$f" "guest-$f"; done
    PS stop; wait_off 300; "$SELF" restore
    # the row is the prologue's own, transported verbatim (never rewritten here)
    python3 - "$A/walkaway-probe.csv" ../../docs/validation-results/walkaway-probe.csv "$HARNESS_VERSION" <<'PY'
import sys, pathlib
src, dst, harness = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
lines = [l for l in src.read_text(encoding="utf-8-sig").splitlines() if l.strip()]
if len(lines) < 2: sys.exit("probe: no row on the stick")
header, row = lines[0], lines[-1]
if not dst.exists(): dst.write_text(header.replace('"timestamp",', '"timestamp","harness",', 1) + "\n", encoding="utf-8")
dst.open("a", encoding="utf-8").write(row.replace('",', '","' + harness + '",', 1) + "\n")
print("probe: transported ->", dst, "|", row[:160])
PY
    ;;
storage-mode) "$SELF" prepare; "$SELF" stick; "$SELF" storage-mode-run ;;
storage-mode-run)
    # the guest side alone (after prepare + stick)
    SM_STATE='C:\ProgramData\upgrade_\storage-mode'; SA="$A/storage-mode"; mkdir -p "$SA/progress"
    "$SELF" windows; "$SELF" autologon off
    L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume in the guest" >&2; exit 1; }
    # the harness is `upgrade-prologue storage-mode` since 2026-10-14 (it was Test-StorageMode.ps1, the last PowerShell on the stick)
    guest "Test-Path ${L}:\\upgrade_\\programs\\upgrade-prologue.exe" | grep -q True || { echo "prologue: upgrade-prologue.exe is not on the stick - rebuild the kit (make-kit.sh) and the stick" >&2; exit 1; }
    guest "Remove-Item -Recurse -Force '$SM_STATE' -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force ${L}:\\upgrade_\\storage-mode -ErrorAction SilentlyContinue"
    # The rig guest boots with its clock 7 h ahead (Hyper-V hands it the host's
    # local time as the RTC) and the time-sync integration service pulls it back
    # at some later boot - run 4 (2026-09-14): it jumped back across the Safe
    # Mode boot, and Task Scheduler then queued every boot-trigger task, ours
    # included, until real time caught up with the timestamps it had stored.
    # Set the guest to the host's UTC before the flow so nothing jumps mid-run.
    guest "Set-Date -Date ([DateTime]::Parse('$(date -u +%Y-%m-%dT%H:%M:%SZ)', \$null, [Globalization.DateTimeStyles]::RoundtripKind).ToLocalTime()) | Out-Null; 'guest utc now ' + (Get-Date).ToUniversalTime().ToString('o')" | tee "$SA/clock.txt"
    # what the guest looks like before: no Schedule key in Safe Mode's list, no task, one Windows entry
    guest "Test-Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Minimal\\Schedule'; (Get-ScheduledTask -TaskName 'upgrade_ storage-mode resume' -ErrorAction SilentlyContinue) -ne \$null; (bcdedit /enum osloader | Select-String '^identifier').Count" > "$SA/before.txt"
    boot0=$(guest '(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString("o")' 2>/dev/null || true)
    guest "& ${L}:\\upgrade_\\programs\\upgrade-prologue.exe storage-mode start --stick ${L}: --bench --no-prompt" | tee "$SA/start.log"
    grep -q 'armed: Safe Mode once' "$SA/start.log" || { echo "prologue: the harness did not arm - read $SA/start.log" >&2; guest "Get-Content '$SM_STATE\\storage-mode.log' -Raw" > "$SA/guest-storage-mode.log" 2>/dev/null || true; exit 1; }
    "$SELF" storage-mode-wait
    ;;
storage-mode-wait)
    # After the arm. Safe Mode has no PS Direct (the integration services are
    # not on its list), so the bench watches screenshots and waits for the
    # record to say done. Hyper-V's firmware HONOURS shutdown /fw's
    # boot-to-firmware indication but has no setup UI: it stops at "Virtual
    # Machine Boot Summary - No boot devices were found - Restart now" (run 4,
    # 2026-09-14; synthetic Enter does not press that button, only a hard
    # reset moves it on). So -Bench restarts plainly instead of into the
    # firmware, and the /fw behaviour stays a recorded rig finding. Budget: 20 min.
    SM_STATE='C:\ProgramData\upgrade_\storage-mode'; SA="$A/storage-mode"; mkdir -p "$SA/progress"
    t0=$(date +%s); n=0
    # the Safe Mode boot needs a sign-in (Task Scheduler does not run the task
    # there); a PS Direct call hangs for minutes in Safe Mode, so poll with a
    # timeout and type the rig's sign-in when the guest has been silent a while
    silent=0; done_flag=0
    until [ $done_flag = 1 ]; do
        [ $(( $(date +%s) - t0 )) -ge 1500 ] && { echo "prologue: storage-mode flow not done within 1500 s" >&2; break; }
        if timeout 60 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$VMPS1" ps "Test-Path '$SM_STATE\\state-done.json'" -Name "$VMNAME" < /dev/null 2>/dev/null | grep -q True; then done_flag=1; continue; fi
        if timeout 60 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$VMPS1" ps 'hostname' -Name "$VMNAME" < /dev/null 2>/dev/null | grep -q UPGRIGHV; then silent=0; else silent=$((silent+1)); fi
        # three silent polls in a row = Safe Mode's sign-in screen: sign in for the person (the RunOnce
        # restarts). Typed on every further silent poll too - run 6b typed once while the screen was
        # still coming up and the guest then sat at the prompt for 25 min.
        # password first, then Enter; a trailing Enter dismisses the "incorrect" dialog a stray
        # keystroke may have raised (run 7: Enter-first submitted an empty password every time)
        [ $silent -ge 3 ] && { echo "prologue: guest silent ($silent) - typing the Safe Mode sign-in"; PS type rig >/dev/null 2>&1 || true; PS key 13 >/dev/null 2>&1 || true; sleep 4; PS key 13 >/dev/null 2>&1 || true; }
        n=$((n+1)); PS shot "C:\\upgrade-rig\\hv\\shots\\sm-$(printf %03d $n).png" >/dev/null 2>&1 || true; cp "$HV/shots/sm-$(printf %03d $n).png" "$SA/progress/" 2>/dev/null || true
        sleep 20
    done
    [ $done_flag = 1 ] && echo "prologue: storage-mode flow reached done after $(( $(date +%s) - t0 )) s" || echo "prologue: storage-mode flow NOT done (timeout) after $(( $(date +%s) - t0 )) s"
    L=$(stick_letter || true)
    # pull the record, the log and every leg file
    for f in storage-mode.json storage-mode.log; do guest "Get-Content '${L}:\\upgrade_\\storage-mode\\$f' -Raw -ErrorAction SilentlyContinue" > "$SA/$f" 2>/dev/null || true; done
    for f in state-done.json state-stopped.json storage-mode.log storage-mode.json notice.json; do guest "Get-Content '$SM_STATE\\$f' -Raw -ErrorAction SilentlyContinue" > "$SA/guest-$f" 2>/dev/null || true; done
    guest "Get-ChildItem '${L}:\\upgrade_\\storage-mode' -Recurse -File | ForEach-Object { \$_.FullName.Substring(3) }" | tr -d '\r' | grep -i 'leg' | while read -r rel; do
        [ -n "$rel" ] || continue; local_rel=$(echo "$rel" | sed 's|\\|/|g; s|^upgrade_/storage-mode/||'); mkdir -p "$SA/$(dirname "$local_rel")"
        guest "Get-Content '${L}:\\$rel' -Raw" > "$SA/$local_rel" 2>/dev/null || true
    done
    find "$SA" -type f -size 0 -delete 2>/dev/null || true
    # the cleanup read back from the guest itself: no Schedule key, no task, no RunOnce, the copied entry gone, no bootsequence
    guest "'schedule_key=' + (Test-Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Minimal\\Schedule'); 'task=' + ((Get-ScheduledTask -TaskName 'upgrade_ storage-mode resume' -ErrorAction SilentlyContinue) -ne \$null); 'runonce=' + ((Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce' -ErrorAction SilentlyContinue).PSObject.Properties.Name -join ','); 'osloaders=' + (bcdedit /enum osloader | Select-String '^identifier').Count; 'bootmgr_bootsequence=' + [bool](bcdedit /enum '{bootmgr}' | Select-String 'bootsequence'); 'safeboot_entries=' + [bool](bcdedit /enum osloader | Select-String 'safeboot')" > "$SA/after.txt" 2>/dev/null || true
    cat "$SA/after.txt"
    PS stop; wait_off 300; "$SELF" restore
    "$SELF" storage-mode-verdict
    ;;
storage-mode-verdict)
    SA="$A/storage-mode"
    [ -s "$SA/storage-mode.json" ] || { echo "prologue: no record in $SA" >&2; exit 1; }
    python3 - "$SA/storage-mode.json" <<'PY'
import json, sys
r = json.load(open(sys.argv[1], encoding="utf-8-sig"))
sb = r.get("safe_boots") or []; res = r.get("resumes") or []
print("flow_result:", r.get("flow_result"), "| legs:", len(r.get("legs") or []), "| safe boots:", [(b.get("RunAs"), b.get("SessionId"), b.get("OptionValue")) for b in sb],
      "| resumes:", [(x.get("RunAs"), x.get("SessionId"), x.get("Unattended"), x.get("StickWaitSeconds")) for x in res], "| fw:", [f.get("Method") for f in (r.get("fw_reboots") or [])],
      "| cleanup:", r.get("cleanup"))
PY
    # the rows: v5-verdict exits 1 for plumbing rows (no Intel controller) by design; the flow verdict is above
    python3 ../v5-verdict.py --from-run "$SA" --note "rig: Hyper-V Gen 2, no SATA mode to flip; plumbing of the one-click flow" || true
    ;;
convert)
    mkdir -p "$A"
    L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume in the guest" >&2; exit 1; }
    guest "Remove-Item -Recurse -Force '$GUEST_STATE' -ErrorAction SilentlyContinue; Remove-Item ${L}:\\upgrade_\\prologue.json,${L}:\\upgrade_\\prologue-return.json,${L}:\\upgrade_\\outcome.json -Force -ErrorAction SilentlyContinue"
    # Hyper-V has no USB: the product's job writer refuses this SCSI "stick" (bus
    # SAS) as it must (R16; seen 2026-09-12, artifacts/prologue/convert-runconvert-
    # refused.log). So steps 1-3 of RUN-CONVERT.cmd are the rig's schema-validated
    # job stand-in (v1.sh job -> v1-job.py + upgrade-kickstart, as V1/V2 did) and
    # step 5 - the prologue, the code under test - runs exactly as the launcher
    # runs it. The typed word is the launcher's; here it is passed straight.
    ./v1.sh job
    # RISKS R36: Windows' clock against the host's BEFORE any Linux boot, the baseline the verdict
    # compares every later Windows boot with (the rig's guest reads the host's UTC as local time, so
    # it is hours off from the start; what must not happen is a Linux boot moving it further)
    guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value ('windows-clock-before,' + (Get-Date).ToUniversalTime().ToString('o') + ',host-utc=$(date -u +%FT%TZ)')" >/dev/null 2>&1 || true
        guest "& ${L}:\\upgrade_\\programs\\upgrade-prologue.exe start --stick ${L}: --confirm-word CONVERT" | tee "$A/convert.log"
    grep -q 'restarting in 15 s' "$A/convert.log" || { echo "prologue: the prologue did not reach a restart - read $A/convert.log" >&2; exit 1; }
    ;;
wait-off) wait_off "${2:-5400}" ;;
inspect)
    need_off; python3 ../vm/v1b-inspect.py "$PRO_VHDX" "${2:?label}" "$A" | tail -3
    ;;
cycle)
    need_off; which=${2:?linux|windows}; tag=${3:?tag}
    PS start; sleep 10
    if [ "$which" = windows ]; then
        pick_windows "$tag"; PS key 13
        applied_before=$(slot_applied_utc "$A/prologue-return.json")
        # Windows answers, or the guest powers itself off first: when the return applies shim in Windows'
        # slot (architecture step 12; here forced by the bench marker) it restarts within a minute, before
        # PS Direct answers, GRUB's default boots Linux and the bench marker shuts the guest down (run b, 2026-10-10)
        t0=$(date +%s); up=""
        while :; do
            guest 'hostname' 2>/dev/null | grep -qx 'UPGRIGHV' && { up=1; echo "prologue: Windows up after $(( $(date +%s) - t0 )) s"; break; }
            [ "$(vm_state)" = Off ] && { echo "prologue: the guest powered itself off after $(( $(date +%s) - t0 )) s, before Windows answered"; break; }
            [ $(( $(date +%s) - t0 )) -ge 900 ] && { shot "win-stuck-$tag"; echo "prologue: neither Windows nor a power-off within 900 s" >&2; return 2; }
            sleep 10
        done
        if [ -z "$up" ]; then
            stick_offline "$tag"
            applied_now=$(slot_applied_utc "$A/prologue-return.json")
            if [ -n "$applied_now" ] && [ "$applied_now" != "$applied_before" ]; then
                echo "prologue: the return applied shim in Windows' slot at $applied_now (guest clock) and restarted; Linux booted through GRUB's default and shut down"
                # this Windows boot's line, from the return's own record, written to the stick at the next Windows start
                echo "windows-boot,$applied_now,via-grub,from-return-record,slot-applied-by-return,host-utc=$(date -u +%FT%TZ)" >> "$A/deferred-boot-lines"
            else
                echo "prologue: the guest powered off without Windows answering and without a new slot record - read $A" >&2; return 2
            fi
        else
            L=$(stick_letter)
            if [ -s "$A/deferred-boot-lines" ]; then
                while IFS= read -r line; do guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value '$line'" >/dev/null 2>&1 || true; done < "$A/deferred-boot-lines"
                rm -f "${A:?}/deferred-boot-lines"
            fi
            # the boot line first, with the host's clock beside the guest's (RISKS R36)
            guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value ('windows-boot,' + (Get-Date).ToUniversalTime().ToString('o') + ',via-grub,host-utc=$(date -u +%FT%TZ),BootCurrent=' + ((bcdedit /enum '{fwbootmgr}' | Select-String 'bootsequence|displayorder' | Select-Object -First 1) -replace '\\s+',' '))" >/dev/null 2>&1 || true
            # the prologue's return check runs as SYSTEM at startup and leaves its record on the stick
            t0=$(date +%s)
            until guest "Test-Path ${L}:\\upgrade_\\prologue-return.json" 2>/dev/null | grep -q True; do [ $(( $(date +%s) - t0 )) -ge 420 ] && break; sleep 15; done
            pull_all "$tag"
            applied_now=$(slot_applied_utc "$A/prologue-return.json")
            if [ -n "$applied_now" ] && [ "$applied_now" != "$applied_before" ]; then
                echo "prologue: the return applied shim in Windows' slot at $applied_now (guest clock); the guest restarts itself into GRUB"
                wait_off 900
            else
                PS stop; wait_off 300
            fi
        fi
    else
        shot "grub-default-$tag"; wait_off 900
    fi
    ;;
pull) mkdir -p "$A"; pull_all "${2:-manual}"; ls -la "$A" ;;
service)
    # R22 on firmware that ignores the Linux entry, simulated (architecture step 12): Windows'
    # servicing puts its own boot manager back in the slot. The guard task in the kept Windows
    # must re-apply the arrangement at the next Windows start, and say so in its record's history.
    # VM off, after the cycles with the slot applied: Windows via GRUB, the kept copy put back over
    # the slot (what servicing does), restart, Windows via GRUB again, wait for the guard's entry.
    need_off; PS start; sleep 10; pick_windows service; PS key 13
    wait_windows 600; L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume" >&2; exit 1; }
    before=$(guest "@((Get-Content '$GUEST_STATE\\windows-slot.json' -Raw | ConvertFrom-Json).history).Count" | tr -d ' \n'); before=${before:-0}
    guest "mountvol S: /S; Copy-Item S:\\EFI\\Microsoft\\Boot\\bootmgfw-kept.efi S:\\EFI\\Microsoft\\Boot\\bootmgfw.efi -Force; 'slot now (servicing simulated): ' + (Get-FileHash S:\\EFI\\Microsoft\\Boot\\bootmgfw.efi -Algorithm SHA256).Hash; mountvol S: /D" | tee "$A/service.log"
    echo "prologue: guard history before: $before; restarting the guest"
    guest "Restart-Computer -Force" >/dev/null 2>&1 || true
    sleep 40; pick_windows service-2; PS key 13
    wait_windows 600; t0=$(date +%s)
    until after=$(guest "@((Get-Content '$GUEST_STATE\\windows-slot.json' -Raw | ConvertFrom-Json).history).Count" 2>/dev/null | tr -d ' \n'); [ -n "$after" ] && [ "$after" -gt "$before" ]; do
        [ $(( $(date +%s) - t0 )) -ge 420 ] && { echo "prologue: the guard wrote no history entry within 420 s" >&2; break; }; sleep 15
    done
    echo "prologue: guard history after: ${after:-?}" | tee -a "$A/service.log"
    guest "mountvol S: /S; 'slot after the guard: ' + (Get-FileHash S:\\EFI\\Microsoft\\Boot\\bootmgfw.efi -Algorithm SHA256).Hash; 'shim: ' + (Get-FileHash S:\\EFI\\fedora\\shimx64.efi -Algorithm SHA256).Hash; mountvol S: /D" | tee -a "$A/service.log"
    guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value ('windows-boot,' + (Get-Date).ToUniversalTime().ToString('o') + ',via-grub-after-servicing,host-utc=$(date -u +%FT%TZ),guard_history=' + '${after:-?}')" >/dev/null 2>&1 || true
    pull_all service
    PS stop; wait_off 300
    ;;
rollback)
    # VM off with the converted disk in place (after the cycles). Decided 2026-10-12 (the owner): the
    # rollback runs from the Linux side. Windows via GRUB leaves the bench command on the stick and
    # restarts; GRUB's default boots Linux, the bench marker runs `settle-in rollback --stick` (the
    # files from the snapshot, the marker for the guard, Windows first through efivarfs) and powers
    # off; the ESP is inspected offline; then a start with NO key pressed: the firmware must bring
    # Windows up by itself, the guard must stand down and remove itself; verdict -> r21-rollback.csv
    need_off; PS start; sleep 10; pick_windows rollback; PS key 13
    wait_windows 600; L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume" >&2; exit 1; }
    guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value ('windows-boot,' + (Get-Date).ToUniversalTime().ToString('o') + ',via-grub-before-rollback,host-utc=$(date -u +%FT%TZ)')" >/dev/null 2>&1 || true
    guest "Set-Content -Path ${L}:\\upgrade_\\bench-command -Value rollback -NoNewline" >/dev/null
    guest "bcdedit /enum '{fwbootmgr}'" > "$A/bcd-fwbootmgr-before-rollback.txt" 2>/dev/null || true
    echo "prologue: bench command left on the stick; restarting into GRUB's default (Linux), where settle-in rollback runs"
    guest "Restart-Computer -Force" >/dev/null 2>&1 || true
    sleep 20; shot grub-default-rollback; wait_off 900
    stick_offline rollback
    [ -s "$A/rollback.json" ] || { echo "prologue: settle-in rollback left no record on the stick (see $A/bench-command.out)" >&2; }
    cp "$A/rollback.json" "$A/rollback-linux.json" 2>/dev/null || true
    "$SELF" inspect post-rollback
    PS start; t0=$(date +%s)
    until guest 'hostname' 2>/dev/null | grep -qx 'UPGRIGHV'; do
        [ "$(vm_state)" = Off ] && { echo "prologue: the guest powered off instead of reaching Windows (GRUB default?)" >&2; break; }
        [ $(( $(date +%s) - t0 )) -ge 600 ] && { shot rollback-stuck; echo "prologue: no Windows within 600 s" >&2; break; }
        sleep 10
    done
    if guest 'hostname' 2>/dev/null | grep -qx 'UPGRIGHV'; then
        shot windows-direct
        guest "Add-Content -Path ${L}:\\upgrade_\\boots.log -Value ('windows-boot,' + (Get-Date).ToUniversalTime().ToString('o') + ',direct-after-rollback,BootCurrent=' + ((bcdedit /enum '{fwbootmgr}' | Select-String 'displayorder' | Select-Object -First 1) -replace '\\s+',' '))" >/dev/null 2>&1 || true
        # the guard runs as SYSTEM at startup; it reads the marker and removes itself
        t0=$(date +%s)
        until guest "schtasks /Query /TN 'upgrade_ windows-slot guard' 2>&1" 2>/dev/null | grep -q "ERROR"; do [ $(( $(date +%s) - t0 )) -ge 300 ] && break; sleep 15; done
        guest "mountvol S: /S; Get-Content S:\\upgrade_\\rolled-back.json -Raw -ErrorAction SilentlyContinue; mountvol S: /D" > "$A/rolled-back.json" 2>/dev/null || true
        grep -q '"schema"' "$A/rolled-back.json" 2>/dev/null || rm -f "${A:?}/rolled-back.json"
        guest "schtasks /Query /TN 'upgrade_ windows-slot guard' 2>&1" > "$A/guard-task-after-rollback.txt" 2>/dev/null || true
        pull "${L}:\\upgrade_\\boots.log" boots.log
        pull "$GUEST_STATE\\windows-slot-undone.json" guest-windows-slot-undone.json
        PS stop; wait_off 300
    fi
    python3 rollback-verdict.py "$A" ../../docs/validation-results/r21-rollback.csv "$HARNESS_VERSION" "$FIRMWARE"
    ;;
verdict)
    mkdir -p "$A"
    # a run that never started leaves no convert.log; a verdict on an empty folder is noise, not evidence (2026-10-10)
    [ -s "$A/convert.log" ] || { echo "prologue: no convert.log in $A: the flow did not run here, so no row is written" >&2; exit 1; }
    python3 prologue-verdict.py "$A" "$CSV" "$HARNESS_VERSION" "$FIRMWARE" || true
    python3 v2-verdict.py "$A" "$CSV_V2" "$HARNESS_VERSION-prologue" "$FIRMWARE"
    ;;
clean-slate)
    mkdir -p "$A"; rm -f "$A"/*
    L=$(stick_letter); [ -n "$L" ] || { echo "prologue: no UPGV0 volume in the guest" >&2; exit 1; }
    guest "Remove-Item -Recurse -Force '$GUEST_STATE' -ErrorAction SilentlyContinue; Remove-Item ${L}:\\upgrade_\\prologue.json,${L}:\\upgrade_\\prologue-return.json,${L}:\\upgrade_\\outcome.json -Force -ErrorAction SilentlyContinue"
    A=artifacts/v1 ./v1.sh job > "$A/v1-job.log"
    # the job writer can no longer write this job (it answers only keep-windows or stop since
    # 2026-10-17): an old or hand-made job is what the prologue's guard is for
    python3 -c 'import json,sys; j=json.load(open(sys.argv[1])); j["intent"]["path"]="clean-slate"; j["intent"]["path_reason"]="rig: a job from before item 20"; json.dump(j,open(sys.argv[2],"w"),indent=2)' artifacts/v1/job.json "$A/job-clean-slate.json"
    PS copy "$(wslpath -w "$A/job-clean-slate.json")" "${L}:\\upgrade_\\job.json" | tr -d '\r'
    guest "(Get-Partition -DriveLetter C).Size" | tr -d ' \r\n' > "$A/c-size-before.txt"
    guest "& ${L}:\\upgrade_\\programs\\upgrade-prologue.exe start --stick ${L}: --confirm-word CONVERT; 'exit ' + \$LASTEXITCODE" | tee "$A/convert.log"
    sleep 20
    guest 'hostname' 2>/dev/null | grep -qx 'UPGRIGHV' || { echo "prologue: the guest went away: the prologue restarted instead of stopping" >&2; exit 1; }
    guest "(Get-Partition -DriveLetter C).Size" | tr -d ' \r\n' > "$A/c-size-after.txt"
    guest "((bcdedit /enum '{fwbootmgr}' 2>&1 | Select-String bootsequence) -join ' ')" > "$A/bootsequence-after.txt"
    pull_all clean-slate
    echo "C: before $(cat "$A/c-size-before.txt"), after $(cat "$A/c-size-after.txt"); bootsequence: '$(tr -d '\r\n' < "$A/bootsequence-after.txt")'"
    grep -i "revalidate\|clean slate" "$A/convert.log" | head -3
    ;;
restore)
    need_off
    PSC "Get-VMHardDiskDrive $VMNAME | Where-Object { \$_.Path -notlike '*stick*' } | Remove-VMHardDiskDrive; Add-VMHardDiskDrive -VMName $VMNAME -ControllerType SCSI -ControllerNumber 0 -ControllerLocation 0 -Path '$MAIN_VHDX_WIN'"
    PS disk list
    ;;
run)
    "$SELF" prepare; "$SELF" stick; "$SELF" inspect pre-install; "$SELF" windows; "$SELF" update-clear; "$SELF" dirty; "$SELF" autologon off; "$SELF" update-recheck; "$SELF" convert
    "$SELF" wait-off 5400; "$SELF" inspect post-install
    "$SELF" cycle windows w1; "$SELF" cycle linux l1; "$SELF" cycle windows w2; "$SELF" cycle linux l2
    "$SELF" inspect post-cycles; "$SELF" verdict
    ;;
*) sed -n '2,42p' "$SELF"; exit 1 ;;
esac
