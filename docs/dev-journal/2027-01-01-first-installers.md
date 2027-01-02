# What the first trial of the installers found

**Symptom.** Everything was green on Linux. The first trial of the workflow *Release* failed on Windows and Linux.

**Root cause.**

- Tauri serves the app's pages from `tauri://localhost`, but on Windows from `http://tauri.localhost`. The tests called commands from the first one, so on Windows each was
  refused with "not allowed. Plugin not found", which sounds like something else.
- `File::set_len` makes a file with a hole on Linux, and really sets the space aside on Windows. A test asked for 1 TiB.
- Tauri keeps its tool `linuxdeploy`, also an `.AppImage`, beside the installers.

**Fix.** The tests take the address of their system and a file of 1 GiB, and the workflow only collects files named after the app.

**Follow-up.** Always start the workflow by hand before a tag, and look at the pictures it takes of the running app.

**And again.** The second trial was green, but the pictures from Linux were black. The app ran and had drawn nothing yet. The check now waits until there's something on the
screen, and fails if nothing comes. So "it's still running" says little: look at the pictures.

# The AppImage opened no sheets

**Symptom.** None in any test. Using the built AppImage by hand, *Print…* opened nothing, and the dialog for a new campaign started in the AppImage's own folder, which can't be
written to.

**Root cause.** An AppImage sets `LD_LIBRARY_PATH`, `GTK_PATH`, `PYTHONHOME` and a dozen more for itself, and runs in its own folder. Each program it starts gets all of that:
the PDF viewer loaded libraries of Ubuntu 22.04 and stopped with "undefined symbol".

**Fix.** `appimage.rs` starts other programs without those paths, and the command `suggested` gives dialogs a folder. Don't change the working folder instead: the
bundled WebKit looks for its helpers from there.

**Follow-up.** To use a build without a desktop: Xvfb for the screen, `xdotool` for the mouse, `xwd` for pictures, and `dbus-run-session`. Take the AppImage from a trial, as one built here
has the same libraries as this computer and hides the mistake.

**It can be much worse than nothing opening.** Where `/usr/bin/open` is another name of `xdg-open`, the two called each other without end in those surroundings. A test of the unfixed AppImage left
34,000 processes behind within an hour, until nothing could be started anymore ("Cannot fork"). After trying a viewer by hand, look at what's still running.
