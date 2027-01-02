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
