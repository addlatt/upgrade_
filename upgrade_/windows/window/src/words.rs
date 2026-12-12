//! Every word the window shows, in one place. DRAFTS (2026-09-27): the owner
//! has not approved them yet. Plain words, no em dashes (CLAUDE.md, "How we
//! write"). Changing a sentence here changes nothing the scripts decide.

pub const TITLE: &str = "upgrade_";

pub const WELCOME_HEADING: &str = "Test this computer with Linux";
pub const WELCOME_LEAD: &str = "This checks that Linux will work on this computer. Nothing is installed, and nothing on this computer's drive is changed.";
pub const WELCOME_STEPS_HEADING: &str = "What happens";
pub const WELCOME_STEPS: [&str; 4] = [
    "It looks at this computer's hardware and drives. This takes a few minutes.",
    "It restarts the computer from this USB stick.",
    "Linux checks the screen, the Wi-Fi and the copy of Linux on the stick, writes what it found onto the stick, and restarts back into Windows by itself.",
    "When you sign in again, this window comes back and shows the result.",
];
pub const WELCOME_STICK: &str = "Leave the USB stick plugged in the whole time.";
pub const WELCOME_BITLOCKER: &str = "If this computer uses BitLocker, it is paused for one restart, so Windows starts again without asking for its recovery key.";
pub const START: &str = "Start the test";
pub const CLOSE: &str = "Close";

pub const RUNNING_HEADING: &str = "Testing this computer";
pub const RUNNING_CANCEL: &str = "Nothing has been changed yet. To stop, close this window.";
pub const RUNNING_ARMING: &str = "Setting up the restart. This takes a few seconds, and the window cannot be closed until it is done.";
pub const DETAILS: &str = "Details";

/// The step names, in order. The fifth is the only one that touches this
/// computer's start-up settings.
pub const STEPS: [&str; 5] = [
    "Check the USB stick",
    "Look at this computer",
    "Write the plan for this computer",
    "Prepare the instructions for Linux",
    "Set up the one-time restart onto the stick",
];

pub const KIT_HEADING: &str = "This USB stick is not complete";
pub const KIT_LEAD: &str = "These files should be on the stick and are missing:";
pub const KIT_FIX: &str = "Nothing was changed. Make the stick again, then try again.";

pub const RED_HEADING: &str = "This computer cannot be converted as it is";
pub const STOPPED_HEADING: &str = "The test stopped";
pub const NOTHING_CHANGED: &str = "Nothing was changed on this computer.";
pub const LOG_WHERE: &str = "Everything the test printed is in upgrade_\\convert.log on the USB stick.";

pub const RESTARTING_HEADING: &str = "Restarting in about 20 seconds";
pub const RESTARTING_LINES: [&str; 3] = [
    "Leave the USB stick in.",
    "The computer starts Linux from the stick, checks it, and comes back to Windows by itself. This takes a few minutes.",
    "Sign in as usual. This window opens again and shows the result.",
];

pub const BACK_HEADING: &str = "Welcome back";
pub const BACK_WAITING: &str = "Checking how the restart went...";
pub const BACK_POPUP: &str = "A small box may ask whether anyone had to press a key during the restart. Please answer it: it is part of the test.";
pub const BACK_TIMED_OUT: &str = "The check after the restart did not finish. Nothing on this computer's drive was changed. Leave the USB stick in and restart once more, or look in upgrade_\\convert.log on the stick.";

pub const RESULT_RAN: &str = "Linux ran on this computer";
pub const RESULT_REFUSED: &str = "Linux started, but stopped before it had checked everything";
pub const RESULT_DID_NOT_RUN: &str = "Linux did not start";
pub const RESULT_NO_STICK: &str = "The USB stick could not be found";
pub const RESULT_NO_STICK_LINE: &str = "Plug the stick back in and open UPGRADE.exe on it to see the result again.";
pub const RESULT_DID_NOT_RUN_LINE: &str = "The computer came back to Windows without starting from the USB stick.";
pub const RESULT_FOOT: &str = "Nothing was installed, and nothing on this computer's drive was changed. You can unplug the USB stick now.";

pub const ROW_RIGHT_COMPUTER: &str = "The stick recognised this computer";
pub const ROW_SCREEN: &str = "Screen";
pub const ROW_WIFI: &str = "Wi-Fi";
pub const ROW_SOUND: &str = "Sound firmware";
pub const ROW_IMAGE: &str = "The copy of Linux on the stick";
pub const ROW_RESTART: &str = "The one-time restart onto the stick";

pub const OK: &str = "works";
pub const PROBLEM: &str = "problem found";
pub const NOT_CHECKED: &str = "not checked";

pub const HANDOFF_FIRED: &str = "worked, and the computer came back to Windows";
pub const HANDOFF_IGNORED: &str = "the computer did not use it; nothing was changed";
pub const HANDOFF_PERSISTED: &str = "the computer kept the setting after using it; it has been removed now";
pub const HANDOFF_REORDERED: &str = "the computer changed its start-up order; the one-time entry has been removed";

pub const NO_WINDOW: &str = "The upgrade_ window could not open on this computer (its graphics could not draw it).\n\nNothing was changed. The programs on the USB stick (upgrade-scan.exe, upgrade-job.exe and upgrade-prologue.exe, in its upgrade_\\programs folder) can be run from a command prompt by someone who knows how; UPGRADE.exe runs them in the same order. Ask for help rather than guessing.";

// ---------------------------------------------------------------- the chooser

pub const CHOOSE_HEADING: &str = "What would you like to do?";
pub const CHOOSE_VERIFY: &str = "Test this computer with Linux";
pub const CHOOSE_VERIFY_LINE: &str = "Nothing is installed and nothing on this computer's drive is changed.";
pub const CHOOSE_CONVERT: &str = "Convert this computer to Linux";
pub const CHOOSE_CONVERT_LINE: &str = "Keep Windows beside Linux, or erase everything and have Linux only. You choose after it has looked at this computer, and you type before anything changes.";
// What happens to Windows (decided 2026-11-23, the owner): the two answers are equals,
// asked on their own screen right after the scan, before anything is downloaded. Nothing
// is chosen for the person. Erasing keeps its sentence and its drive list unchanged (R27).
// No countdown since 2026-11-02 (the owner): the last click in this window is the commit line.
pub const FOUND_HEADING: &str = "What the scan found";
pub const FOUND_GREEN: &str = "This computer can be converted.";
pub const FOUND_YELLOW: &str = "This computer can be converted. Look at the yellow rows first.";
pub const FOUND_LIGHT_GREEN: &str = "Good";
pub const FOUND_LIGHT_YELLOW: &str = "Look";
pub const FOUND_LIGHT_RED: &str = "Stop";
pub const FOUND_REPORT: &str = "Every row is explained in the full report, saved on the stick:";
pub const FOUND_OPEN: &str = "Open the full report";
pub const REPORT_HEADING: &str = "The full report";
pub const REPORT_BACK: &str = "Back";
pub const REPORT_SAVED: &str = "This report is saved on the stick:";
pub const FOUND_NEXT: &str = "Continue";
pub const FOUND_NOTHING_CHANGED: &str = "The scan only read this computer. Nothing changes until you have typed your answer, later on.";
pub const PATH_HEADING: &str = "What should happen to Windows?";
pub const PATH_LEAD: &str = "Both are ordinary ways to do this. Nothing changes until you have typed your answer, later on.";
pub const PATH_KEEP: &str = "Keep Windows beside Linux";
pub const PATH_KEEP_LINE: &str = "Windows is shrunk to make room and stays on the computer, with everything in it. Linux is installed beside it. Once Linux has started it can copy your files into your folders there, and you can go back to Windows.";
pub const PATH_CLEAN: &str = "Erase everything, Linux only";
pub const PATH_CLEAN_LINE: &str = "Everything on this computer's drives is deleted: Windows, every program and every file. Nothing is kept and nothing is copied. Linux gets the whole computer. Copy what you want to keep off this computer first.";
pub const PATH_CHOSEN: &str = "What happens to Windows";
// the small picture of this computer's drive under each answer (2026-11-23; draft words)
pub const SPLIT_DRIVE: &str = "This computer's main drive";
pub const SPLIT_WINDOWS: &str = "Windows";
pub const SPLIT_LINUX: &str = "Linux";
pub const SPLIT_KEEP_NOTE: &str = "Linux starts with that much, plus room for your files. You can give it Windows' space later.";
pub const SPLIT_ERASE_NOTE: &str = "Linux gets all of it.";
pub const SPLIT_SHORT_A: &str = "Right now Windows can only make";
pub const SPLIT_SHORT_B: &str = "GB of room. The converter tries to make more. If it cannot, it stops and nothing is changed.";

// ---------------------------------------------------------------- convert: the words of RUN-CONVERT.cmd (2026-10-07)

// Same screens on both paths, each in its own words (decided 2026-11-23, the owner):
// a heading says which of the two is happening, from the set-up to the restart.
pub const CONVERT_HEADING: &str = "Install Linux beside Windows";
pub const ERASE_HEADING: &str = "Erase this computer and install Linux";
pub const CONVERT_LEAD: &str = "Windows stays on this computer, with everything in it. To make room for Linux, Windows is made smaller, and Linux is installed in the space beside it. You can still start Windows from the computer's startup menu, until you choose, later and from Linux, to delete it and give its space to Linux.";
pub const CONVERT_ORDER: [&str; 6] = [
    "It looks at this computer (nothing is changed).",
    "You choose what the computer shows when it starts, and the password for your Linux account.",
    "It makes the plan for this computer. If anything on this computer would make the install unsafe, it stops here and says why.",
    "It asks you to type CONVERT.",
    "It makes room for Linux: it checks the plan against this computer once more, runs Windows' own disk check if Windows asks for one (with a restart), makes Windows smaller, pauses BitLocker for one restart, and restarts into the Linux installer on this stick.",
    "Everything that could stop it is checked before anything is changed. A restart in the middle is normal: leave the stick in and walk away, it continues by itself before anyone signs in. If it stops, a window says so at your next sign-in.",
];
// the time it takes (the G16, 2026-12-06: about an hour from the word to the desktop, the
// shrink alone 45 minutes with only Windows on screen; draft words, the owner's approval owed)
pub const CONVERT_TIME: [&str; 1] = [
    "This takes about an hour, sometimes more. For most of it the screen shows only Windows, or goes dark, and looks as if nothing is happening. That is normal: leave the computer alone, and do not switch it off.",
];
pub const CONVERT_WIFI: &str = "Your saved Wi-Fi networks and their passwords are copied onto this stick, so Linux can connect to them on its own. They are removed from the stick at the end of the install and from Linux once it has set them up.";
// item 16 (R33): the programs keep an idle computer awake; a closed lid and a flat battery they cannot stop (draft words, the owner's approval owed)
// the charger (decided 2026-12-12, the owner): shown, highlighted, on the last click's screen while
// the computer is on its battery; the button waits for the charger (words approved 2026-12-12, the owner;
// settle-in's power.rs says the same)
pub const CHARGER_PLUG_IN: &str = "Plug in the charger to continue. This computer is running on its battery, and what comes next must not stop halfway.";
pub const CONVERT_AWAKE: &str = "This computer is kept awake while it works. Keep the lid open and the charger plugged in until Linux has started.";

// the RED screen's one way on (decided 2026-11-14, the owner: one window; draft words, the owner's approval owed)
pub const ACK_HEADING: &str = "If you want to go ahead anyway, read this first";
pub const ACK_LEAD: &str = "The scanner refuses computers whose drive is failing or whose Windows volume needs a repair, because converting them can silently lose files. You may go ahead anyway, at your own risk. Nothing else the scanner refuses can be passed this way.";
pub const ACK_GO: &str = "Go ahead, accepting data loss";
pub const ACK_BEFORE_HEADING_AGAIN: &str = "You accepted data loss. Once more:";
pub const ACK_BEFORE: [&str; 3] = [
    "copy every file you care about OFF this computer, now;",
    "assume anything still on it may be gone afterwards;",
    "know that a failing drive can stop working at any point, including in the middle of the conversion.",
];
pub const ACK_BEFORE_HEADING: &str = "Before you type anything:";
pub const ACK_TYPE: &str = "Type the following sentence exactly:";
pub const ACK_BANNER: &str = "DATA LOSS ACCEPTED";

pub const DESKTOP_HEADING: &str = "What this computer shows when it starts";
pub const DESKTOP_KDE: &str = "KDE Plasma desktop";
pub const DESKTOP_KDE_LINE: &str = "Looks and works most like Windows: a taskbar along the bottom, a start menu in the corner, windows you drag, snap and minimise. The easiest choice if you are used to Windows.";
pub const DESKTOP_GNOME: &str = "GNOME desktop";
pub const DESKTOP_GNOME_LINE: &str = "Simpler and calmer: one bar along the top, and a single button that shows all your open windows and apps at once. Fewer settings to think about, but it works a little differently from Windows, so expect a short getting-used-to.";
pub const DESKTOP_CONSOLE: &str = "Text console only";
pub const DESKTOP_CONSOLE_LINE: &str = "No desktop: a black screen where you type commands. Only for people who already use Linux. The KDE desktop is still installed and can be switched on later.";
pub const DESKTOP_UNSURE: &str = "Not sure? Choose KDE Plasma.";

pub const PASSWORD_HEADING: &str = "Your Linux account and its password";
pub const PASSWORD_LEAD: &str = "You sign in to Linux with this name and the password you choose now. The name starts as your Windows one; change it if you like (small letters and digits, no spaces). Write the password down if you need to: nothing else stores it.";
pub const NAME_LABEL: &str = "Sign-in name";
pub const NAME_NOT_SET: &str = "The sign-in name";
pub const PASSWORD_LABEL: &str = "Password";
pub const PASSWORD_AGAIN: &str = "Type it again";
pub const PASSWORD_NOT_SET: &str = "Not set";

pub const CONVERT_CONTINUE: &str = "Continue";
pub const CONVERT_STEPS: [&str; 5] = [
    "Check the USB stick",
    "Look at this computer",
    "Write the plan for this computer and the instructions for Linux",
    "Your decision",
    "Making room: the disk check, making Windows smaller, the restart",
];
pub const CONVERT_RUNNING_HEADING: &str = "Getting ready to install Linux beside Windows";
pub const ERASE_RUNNING_HEADING: &str = "Getting ready to erase this computer and install Linux";
pub const CONVERT_RUNNING_PROLOGUE: &str = "Getting this computer ready. It stops by itself if anything is not as it should be, and nothing is changed until it says so. The window cannot be closed now.";

pub const SIGN_IN_HEADING: &str = "Your Linux sign-in";
pub const SIGN_IN_USER: &str = "user";
pub const SIGN_IN_PASSWORD: &str = "password: the one you just chose";
pub const DECIDE_HEADING: &str = "Your decision";
pub const ERASE_DECIDE_HEADING: &str = "Your decision: erase this computer";
pub const DECIDE_LINES: [&str; 3] = [
    "This will change this computer's drive: Windows' disk check may run (with a restart), Windows will be made smaller, and Linux will be installed beside it. Windows can still be started from the computer's startup menu until you give its space to Linux later. If the disk check runs it may be slow: do not switch the computer off while it runs. If Windows has an update waiting to finish, the computer restarts first to let it finish, then carries on by itself.",
    "If Windows' restore points are what stops Windows being made smaller, they will be deleted. Restore points are Windows' own undo history for system changes, not your files, and deleting them cannot be undone. The same goes for Windows' change journal, its running list of which files changed recently: if it is what stops it, it is deleted and started again empty. Your files are not touched, but search and sync programs will look through them again afterwards.",
    "Nothing else is deleted before Linux is installed. Your files stay on the Windows side. Once Linux has started, it can copy them into your folders there.",
];
pub const DECIDE_TYPE: &str = "Type CONVERT (in capitals) to continue. Anything else stops.";
pub const DECIDE_NOT_CONFIRMED: &str = "Not confirmed. Nothing was changed.";

pub const CONVERT_RESTARTING_HEADING: &str = "Restarting to install Linux beside Windows, in about 15 seconds";
pub const CONVERT_RESTARTING_LINES: [&str; 3] = [
    "Leave the USB stick in.",
    "Windows is still here and still bootable; it stays that way until you reclaim it in Linux.",
    "You can walk away. The conversion continues by itself; if it stops, a window says so at your next sign-in, and the record is in upgrade_\\outcome.json on the stick.",
];
pub const CONVERT_STOPPED_HEADING: &str = "The conversion stopped";
pub const CONVERT_STOPPED_FOOT: &str = "Windows is as it was. The record is in upgrade_\\outcome.json on this stick.";

// ---------------------------------------------------------------- erase: the words of RUN-ERASE-AND-INSTALL.cmd (2026-10-08)

// The same shape as the keep-Windows screen (decided 2026-11-23, the owner): a lead, the
// "What happens" list, the lines after it. Every sentence of the old "Read this first"
// list is still here, word for word.
pub const ERASE_LEAD: &str = "This deletes EVERYTHING on this computer's drives: Windows, every program, every setting and every file. Nothing is kept and nothing is copied anywhere. Linux is installed in its place.";
pub const ERASE_COPY_FIRST: &str = "Before you type anything, copy every file you want to keep OFF this computer.";
pub const ERASE_ORDER: [&str; 5] = [
    "It looks at this computer (nothing is changed).",
    "You choose what the computer shows when it starts, and the password for your Linux account.",
    "You type one sentence, below, to say that everything will be deleted.",
    "It writes the plan for this computer. The plan names every drive that will be erased.",
    "The last button you click in this window is the last moment to stop. When you click it, the computer restarts into the installer and the drives are erased. There is no countdown and no way to stop it after that click. You can walk away.",
];
pub const ERASE_AFTER: [&str; 2] = [
    "If you change your mind later, you can put Windows back, but it will be a new, empty Windows: nothing on this computer today comes back. On many older computers that means Windows 10, which no longer gets free security updates.",
    "Every refusal happens before anything is erased. If a safety check fails in the installer, it stops before erasing anything and Windows comes back untouched.",
];
pub const ERASE_TYPE: &str = "To erase everything on this computer and install Linux, type the following sentence exactly. Anything else stops here.";
pub const ERASE_STEPS: [&str; 5] = [
    "Check the USB stick",
    "Look at this computer",
    "Write the plan for this computer: it names every drive that will be erased",
    "Your decision",
    "The restart into the installer",
];
pub const ERASE_DECIDE_LINES: [&str; 2] = [
    "This is the last moment to stop. When you click the button below, the computer restarts and the drives are erased. There is no countdown and no turning back after this click. Leave the USB stick in.",
    "If Windows has an update waiting, the computer restarts first to let it finish, then carries on by itself.",
];
pub const ERASE_GO: &str = "Restart and erase this computer";
pub const ERASE_RESTARTING_HEADING: &str = "Restarting to erase this computer and install Linux, in about 15 seconds";
pub const ERASE_RESTARTING_LINES: [&str; 2] = [
    "Leave the USB stick in. There is no turning back now: the drives are erased and Linux is installed.",
    "If a safety check fails in the installer, it stops before erasing anything and Windows comes back untouched. You can walk away.",
];

// ---------------------------------------------------------------- roll back (from Linux; decided 2026-10-17, the owner)

pub const CHOOSE_ROLLBACK: &str = "Roll back: Windows first again";
pub const CHOOSE_ROLLBACK_LINE: &str = "For a computer converted with Windows kept. It is done from Linux; this shows how. Deletes nothing.";
pub const ROLLBACK_HEADING: &str = "Roll back from Linux";
pub const ROLLBACK_FROM_LINUX: &str = "Start the computer into Linux with this USB stick plugged in, open \"Go back to Windows\" from the app menu, and follow it. It puts Windows first again and deletes nothing: Linux stays on the disk until you ask for its space back. It runs from Linux because a change made from Windows did not hold on every computer. Nothing was changed here.";

// ---------------------------------------------------------------- the walk-away probe (RUN-PROBE.cmd)

pub const CHOOSE_PROBE: &str = "Walk-away probe (read-only, one restart)";
pub const CHOOSE_PROBE_LINE: &str = "Tests that the conversion can continue after a restart with nobody signed in. Nothing on the disk is changed.";
pub const PROBE_HEADING: &str = "Walk-away probe";
pub const PROBE_LINES: [&str; 3] = [
    "This tests one thing: that the conversion can continue after a restart with NOBODY signed in. It registers the same startup task the conversion uses, restarts, and on the way back records who ran it, whether anyone was signed in, and how long this USB stick took to appear. Then it removes the task. Nothing on the disk is changed.",
    "When Windows comes back, DO NOT SIGN IN for two minutes. Leave it at the sign-in screen with the stick in. Then sign in as usual: a window shows the result, and the row is on this stick (upgrade_\\walkaway-probe.csv). Never edit that file.",
    "This restarts the computer once.",
];
pub const PROBE_GO: &str = "Restart now";
pub const PROBE_RUNNING: &str = "Setting up the probe";
pub const PROBE_RESTARTING_HEADING: &str = "Restarting in about 15 seconds";
pub const PROBE_RESTARTING_LINE: &str = "Leave the stick in. When Windows comes back, do not sign in for two minutes.";


// ---- the picker and the download (roadmap item 24; drafts, 2026-11-08)
pub const PICKING_HEADING: &str = "Looking at this computer";
pub const PICKING_LINE: &str = "Checking which Linux this computer can start. Nothing is changed. This takes a minute or two.";
pub const PICK_HEADING: &str = "Choose your Linux";
pub const PICK_LEAD: &str = "This window downloads the one you choose onto this USB stick, checks every byte of it, and then shows the next step. Nothing on this computer changes while it downloads.";
pub const PICK_SIZE: &str = "The download is large: several gigabytes, and the next screen shows its exact size. On a fast connection it takes 10 to 20 minutes; on a slow one, longer. Leave the stick in.";
pub const PICK_CANNOT: &str = "This computer cannot use it:";
pub const PICK_UNKNOWN: &str = "The check could not tell whether this computer can start it, so it is not offered.";
pub const PICK_NONE_HEADING: &str = "This computer cannot start the Linux this stick can fetch";
/// Decided (2026-11-24, the owner): with an NVIDIA chip, Ubuntu is the first choice. The words approved by the owner, 2026-11-24.
pub const PICK_NVIDIA: &str = "Recommended for this computer. It has an NVIDIA graphics chip, and Ubuntu sets up NVIDIA's own driver during the install, with nothing for you to do. The other choices run that chip on a basic driver: fine for everyday use, slower for games.";
pub const PICK_GO: &str = "Download and continue";
pub const FETCH_HEADING: &str = "Getting";
pub const FETCH_STARTING: &str = "Starting the download...";
pub const FETCH_NOTHING_CHANGED: &str = "Nothing on this computer has changed.";
pub const FETCH_CLOSE: &str = "To stop, close this window. Nothing on this computer is lost. The stick holds no Linux until a download finishes; you can start it again later.";
pub const FETCH_STOPPED_HEADING: &str = "The download did not finish";
pub const FETCH_STOPPED_FOOT: &str = "Nothing on this computer was changed. The stick holds no Linux until a download finishes. Check the internet connection, then try again.";
pub const FETCH_AGAIN: &str = "Try again";
pub const FETCHED_LINE: &str = "is on this USB stick, and every byte of it was checked.";
