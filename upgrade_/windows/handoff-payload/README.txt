upgrade_  -  the kit stick
==========================

To start: double-click UPGRADE at the top of this stick. That is the only
thing to run. It scans this computer, says what it found, asks what you
want, downloads the Linux you pick, and does the move: Linux beside your
Windows (Windows is kept, shrunk aside, as the way back), or a clean slate
that erases the computer if you choose that.

The last button you click in the window is the last moment to stop. After
it there is no countdown and no turning back. Every check still runs
first, and a check that fails stops before anything is erased.

With Windows kept, Linux offers on its first start to bring the files you
choose across from the Windows side. A clean slate carries no files.

If the scanner refuses this computer because its drive is failing or its
Windows volume needs a repair, the same window says so in full and then
offers one way on: one sentence, typed exactly. It lifts that refusal and
nothing else. Every screen after it says DATA LOSS ACCEPTED.

THIS FOLDER (upgrade_)
----------------------
What the programs write lands here: the job, the reports, the installer's
and the programs' records. Never edit them. They are the evidence.

programs\   the programs UPGRADE runs (upgrade-scan.exe, upgrade-job.exe,
            upgrade-prologue.exe, upgrade-fetch.exe, upgrade-harvest.exe).
            Nothing in it needs to be run by hand.
tools\      for a technician, below.
settle-in\  what finishes the job on the Linux side.

TOOLS FOR A TECHNICIAN (tools\; read-only unless it says otherwise)
-------------------------------------------------------------------
DIAG-VOLUME.cmd, DIAG-SMART.cmd, DIAG-SECUREBOOT.cmd: what Windows says
about the C: volume, the drive's health, and Secure Boot's revocations.
They change nothing. Each writes one file under reports\ or report\ here.

RUN-STORAGE-MODE.cmd: the scanner's "storage controller mode" line in
BOTH SATA modes (RST/RAID and AHCI), one click. It restarts into the
firmware's setup screen twice and boots Safe Mode once; the window tells
you what to change each time. Your files are not touched. Not for a
computer with BitLocker on (it refuses and changes nothing).

WHAT ELSE IS ON THE STICK
-------------------------
The stick's top folder holds more than Windows shows. The Linux installer
and its boot files must sit there, where the computer and the installer
look for them, so they are marked hidden: EFI, and either images (Fedora)
or boot, casper, pool, dists and .disk (Ubuntu). So are SHA256SUMS and
KIT-MANIFEST.txt, which name the commit this kit was built from and every
file's checksum. To re-check the stick from Linux, in its top folder:
sha256sum -c SHA256SUMS
