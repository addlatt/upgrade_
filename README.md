<div align="center">

# upgrade_

### Move your computer to Linux. One stick, one click, done.

Plug in a USB stick, pick a desktop, hit convert, and walk away. When you
come back it's a working Linux machine, already on your Wi-Fi.

[![Licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue)](LICENSE)
![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-orange)
![Source: Windows 10/11](https://img.shields.io/badge/source-Windows%2010%20%2F%2011-0078D6)
![Target: Fedora or Ubuntu](https://img.shields.io/badge/target-Fedora%20%7C%20Ubuntu-51A2DA)
![Built in Rust](https://img.shields.io/badge/built%20in-Rust-B7410E)
![Secure Boot: on](https://img.shields.io/badge/Secure%20Boot-stays%20on-2ea44f)

[Why](#why) · [How it works](#how-it-works) · [Where it stands](#where-it-stands) ·
[The scanner](#the-scanner-evaluate) · [First principle](#first-principle) ·
[Roadmap](#roadmap) · [Contributing](#contributing)

</div>

> [!IMPORTANT]
> **Pre-alpha. Feel free to try it at your own risk.** It's probably smart to
> back up anything you absolutely cannot lose. Two real laptops have been
> converted so far, one of them through every step, for Fedora and for
> Ubuntu. Two machines are not proof for yours. The kit is
> [one download](https://github.com/addlatt/upgrade_/releases/latest), but it is unsigned, and no
> computer has been converted from that download yet. Every step: [docs/STATUS.md](docs/STATUS.md).

---

## Why

Your hardware should be yours to customize.

Windows 10 stopped getting security updates in October 2025. Tons of
perfectly good machines can't run Windows 11, but they run Linux just fine.
The machine was never the problem. The problem is knowing how: which
version of Linux, which BIOS setting, which driver is missing, and how to
not lose your photos on the way.

**This project knows all that so you don't have to.**

## How it works

There are three parts. They're split by one question: can this step still
be undone?

```mermaid
flowchart LR
    subgraph W["On Windows"]
        E["<b>evaluate</b><br/>scan · ask you<br/>write the stick · refuse"]
        C{{"YOUR LAST CLICK<br/>no turning back after it"}}
        P["<b>upgrade_</b> prologue<br/>disk check · shrink<br/>BitLocker · boot handoff"]
    end
    subgraph I["Linux installer on the stick"]
        V["check it's the right machine<br/>and the hardware works"]
        X["install · check it boots<br/>write outcome.json"]
    end
    subgraph L["On Linux · first boot"]
        S["<b>settle-in</b><br/>check again · Wi-Fi, clock, SSH<br/>copy your files · undo, if you want"]
    end
    E --> C --> P --> V --> X --> S
    V -. "any check fails" .-> R["back to Windows,<br/>nothing erased"]
```

| Part | Runs on | What it does |
|---|---|---|
| **`evaluate`** | Windows, read-only | Looks the machine over and asks what you want. Grabs the stuff only Windows knows (where your folders are, the BitLocker key and so on), writes the stick, and says no to anything it can't do safely. |
| **`upgrade_`** | Windows → Linux | Does the actual move. Normally it shrinks Windows and puts Linux next to it. It only erases the disk if you ask it to. |
| **`settle-in`** | Linux | Makes sure the hardware works, sets up Wi-Fi and the clock, then gets out of your way. If you kept Windows, it copies your files and browser bookmarks over from the Windows side, and can later delete Windows to give Linux the whole disk. |

> [!NOTE]
> **Right now it only works from Windows.** Nothing about the idea (look,
> commit, settle in) needs Windows, but all the code today reads a Windows
> machine: WMI, `bcdedit`, BitLocker, `netsh`. Other systems may be supported in the future.

### The commit line

Every conversion has exactly one point of no return. Windows stays bootable
right up until then.

| Path | The point of no return | What protects you |
|---|---|---|
| **Keep Windows** | **Clean-up**, deleting the old Windows part. It only happens if you ask for it from Linux and type a sentence. Until then Windows, with your files, stays one pick away in the boot menu. | You decide, after Linux is already running |
| **Erase and install** | **Your last click.** After the typed sentence and the drive list, the button you click is the point of no return. There's no countdown and no cancel after it. | A sentence you type out, every drive named, and checks that must all pass before anything is erased |

That leads to two rules:

1. The screen says *"you can still stop"* right up to your last click, and
   says plainly at that click that there's no turning back.
2. **Anything that might say no has to say it before anything is erased.** After that,
   the only way back is a slow recovery, from a drive that might be the
   thing that's failing.

The full design is in [docs/architecture.md](docs/architecture.md).

---

## Where it stands

**Pre-alpha.** Two real laptops have been converted.

- **Acer Aspire A515-51G** (a dying drive): every step, for Fedora and
  for Ubuntu. One click on Windows, nobody at the keyboard, a Linux desktop at
  the end with the clock set and Wi-Fi joined. It has erased the disk, kept
  Windows beside Linux, copied files over, deleted Windows to give Linux the
  whole disk, and gone back to a fresh Windows.
- **ASUS ROG Zephyrus G16** (a healthy drive, BitLocker and Secure Boot on):
  Ubuntu beside Windows, files copied over, then Windows deleted to give Linux
  the whole disk. It is the machine this project is now written on.

Runs failed on the way; every one is in the record. Not shown yet: Fedora 45 on
a real machine (the kit carries it now; the Acer ran 44), Fedora on a healthy
drive, a third maker's laptop, files that live only in OneDrive. Every step, with
the test row behind each bar: [docs/STATUS.md](docs/STATUS.md). The story, run by
run: [docs/log/](docs/log/).

---

## The scanner: `evaluate`

The scanner only looks, it never touches. It tells you if your machine can
switch to Linux, what'll break, and what to do first. It doesn't change,
encrypt, delete or send anything.

It also works out **the Linux kernel version your hardware needs** and
compares it with the Linuxes the kit can install. A Linux that's older than
your laptop boots with no Wi-Fi, and it looks like Linux is broken when nothing
was. So a Linux that's too old for your machine isn't offered,
and if none is new enough the answer is RED.

| Check | Why |
|---|---|
| **Intel RST / VMD** | With this switched on, Linux can't see your SSD at all. It looks like the installer is broken, but it's really one BIOS setting. It's the most common fake "Linux won't install". |
| **Drive health** | Reads the drive's health counters, the error log, the volume status and Windows' own check log. A dying drive is RED. |
| **Wi-Fi card** | Broadcom cards need a driver you'd have to download, with the internet you don't have yet. Newer MediaTek cards need kernel 6.7 or newer. |
| **Graphics** | New AMD chips need a recent kernel or you get a black screen. NVIDIA needs a Linux that installs its driver for you. |
| **Speaker amps** | On laptops with Cirrus or TI amps, headphones work but the built-in speakers stay silent. Really common since 2023. |
| **BitLocker** | Resize an encrypted disk without the recovery key and your data is gone for good. |
| **Fast Startup** | Windows secretly hibernates instead of shutting down, which makes the disk unsafe to resize. The converter turns it off itself, so the scan only notes it. |
| **Free space** | Measured two separate ways (run as admin) to see which route fits your machine. |
| **Your programs** | Adobe, Office, CAD, games with anti-cheat. Sometimes the honest answer is "don't switch this one." |

Anything it doesn't recognise gets listed at the bottom of the report. Send
in those lines and you help the next person.

### Try it

You don't need a USB stick to scan. Download [the kit](https://github.com/addlatt/upgrade_/releases/latest/download/upgrade-kit.zip),
unzip it, and run this in PowerShell from its `stick` folder:

```powershell
.\upgrade_\programs\upgrade-scan.exe scan
```

```text
--json         also save a JSON copy
--no-file      just print it, don't save
--out <dir>    save it somewhere other than the Desktop
--kit <dir>    where the kit's boot files are (default: the kit it runs from)
```

> [!TIP]
> **Run it as Administrator if you can.** Otherwise Windows won't say
> whether your disk is encrypted, and that's the one thing that can cost you
> everything. It still works without admin, it just won't give you a full
> green light and tells you why.

---

## First principle

> **If we can't do your machine safely, we say so and stop.**

**There's no way to skip a RED.**

There's one small exception, dated 2026-09-13 ([RISKS R23](docs/RISKS.md)).
If a machine gets turned down because of its drive, the same window lets
you type out a specific sentence. That unlocks exactly two
refusals, drive health and volume health, and nothing else. From then on
every screen says **DATA LOSS ACCEPTED**. Making that exception any bigger
is exactly what this rule is here to stop.

When it says no, it tells you what would change its mind, like how many GB
to free up. It'll still turn away machines with
Intel RST/VMD switched on, because that setting can't be changed safely from
software on every brand of laptop.

Yes, that means turning some people away. That's the right call. A tool
like this gets trusted once, and loses that trust forever the first time it
wipes someone's photos. So anything that writes to a disk has to meet a much
higher bar than the scanner. That's why those parts got built last, only
after the proof was in, and why every "no" gets tested harder than every
"yes".

What we don't know yet is all written down in [docs/RISKS.md](docs/RISKS.md),
and the plan for finding out is in [docs/VALIDATION.md](docs/VALIDATION.md).
Give both a read before trusting any single check.
A pass on the test rig (a virtual machine) only proves the plumbing: a
simulated machine is built from our own guess about the hardware, and that
guess is usually the thing being tested. Each risk says what needs real hardware.

---

## Roadmap

What we mean to build, in what order, what each step waits on, and the
decisions still owed: [docs/ROADMAP.md](docs/ROADMAP.md). Devices beyond Windows
PCs (old Surfaces, handhelds, Macs, TVs): [docs/research/](docs/research/).

---

## Working on it

Start with [CLAUDE.md](CLAUDE.md): the mission, the rules, the layout of the
repo and the working conventions. Build the kit with `./make-kit.sh` and run
the scanner from it (`upgrade-scan.exe scan`); `./build-rust.sh` builds the
Windows programs alone.

The Windows side is **Rust**, cross-built from Linux with a pinned toolchain,
so one build gives the same bytes on any machine. The PowerShell it replaced
is recorded in frozen goldens the Rust is held to
([docs/archive/RUST-PORT.md](docs/archive/RUST-PORT.md)); one script remains, the stick
writer, until its Rust twin has earned the same rows.

Before you open a pull request, `./port-check.sh` must pass, and
`./docs-check.sh` too when any `.md` file changed. CLAUDE.md, "Working
conventions", says what each one checks.

## Contributing

Check out [CONTRIBUTING.md](CONTRIBUTING.md). Adding a device is one line in
a table in `data/`, with a source ("it should work" isn't a source). That's
on purpose. The hardware list only gets good when lots of people add to it,
and it's what makes every future report better.

**The best thing you can do right now: run `upgrade-scan.exe dump-machine machine-capture.json`
and send that file.** It lists hardware only. Don't post the full report: it can hold account
details. Apart from the two laptops above, every "no" has only been tested with made-up machines.

## Licence

GPL-3.0, see [LICENSE](LICENSE).

The whole deal here is "read the code yourself", and GPL makes sure every
copy of it stays readable. The nightmare is someone making a closed copy
that quietly softens the safety checks while riding on this project's good
name. GPL-3.0 rules that out.
