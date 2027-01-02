# Dataslab

![A rugged dataslab on the console of a ship, with a ringed planet outside the window](docs/images/cockpit.webp)

A character manager for *Stars Without Number: Revised Edition*. It's named after the in-game dataslab, the compad's larger
sibling, and is a companion project to [personafix](https://github.com/dmcbane/personafix), which does the same for Shadowrun.

> **Status: early development.** The app makes characters of every class, imports them from other tools, levels them up, tracks them during play, keeps them in campaign files, and puts them on paper or into notes.
> The plan is in [docs/design.md](docs/design.md), and how unclear rules are read is in [docs/rulings.md](docs/rulings.md).

## What it will do

- **Create characters** by the book's steps, showing at a glance what's still missing
- **Advance them**, and keep a history of every level, purchase and change
- **Track play**: hit points, System Strain, Effort, ammunition, credits and encumbrance
- **Import characters** from swncharactercreator.com (PDF or share link), SWN Freebooter (PDF) and the official form filled in on a computer
- **Explain its numbers**: every total shows what it is made of
- **Warn instead of forbid**: the GM can allow anything, with a note of why
- **Print a sheet**, or write one as Markdown for an Obsidian vault
- **Suit your eyes**: light, dark and high contrast, themes for color blindness, a theme editor, a font for people with dyslexia, and four sizes of text

Ships, factions and GM tools aren't part of the first version.

## Install

The installers are on the [releases page](https://github.com/dmcbane/dataslab/releases):

| System | File |
|---|---|
| Windows | `Dataslab_…_x64-setup.exe` |
| macOS 14.5 or newer | `Dataslab_…_universal.dmg` |
| Debian, Ubuntu and Mint | `Dataslab_…_amd64.deb` |
| Fedora and openSUSE | `Dataslab-….x86_64.rpm` |
| Other Linux | `Dataslab_…_amd64.AppImage`. Allow it to be executed, then start it |

The Linux packages are built on Ubuntu 22.04, and don't start on systems older than that (glibc 2.35).

They aren't signed, as that costs money every year. So the system warns the first time:

- **Windows:** choose *More info*, then *Run anyway*.
- **macOS:** try to open it once. Then go to *System Settings*, *Privacy & Security*, and choose *Open Anyway*.

`SHA256SUMS.txt` has the checksums, to see whether a download is complete.

## Rules content

Dataslab includes skills, backgrounds, foci, psychic techniques and equipment from the game's free edition, by permission of its author, Kevin Crawford. It will stay
non-commercial. Content from the deluxe edition and supplements isn't included, nor is the setting. See [content/LICENSE.md](content/LICENSE.md).

Dataslab is an unofficial fan project. *Stars Without Number* is by Kevin Crawford, published by Sine Nomine Publishing.

## Development

Needs [Rust](https://rustup.rs/), [Node](https://nodejs.org/) 22 or newer, and [what Tauri needs](https://v2.tauri.app/start/prerequisites/) on your system.

```sh
make app    # Build the app: target/release/dataslab
make run    # Start it for development
make installers  # Build the installers for your system: target/release/bundle
make test   # Run the tests
make lint   # Clippy and formatting
make help   # Show all commands
```

## License

The code is dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE). These licences don't cover:

- **Game content**, which belongs to Sine Nomine Publishing. See [content/LICENSE.md](content/LICENSE.md).
- **The font of the printed sheets**, Noto Sans, which has [its own licence](apps/desktop/src-tauri/fonts/OFL.txt).
- **The font for people with dyslexia**, OpenDyslexic, which also has [its own licence](apps/desktop/src/fonts/OFL.txt).
- **The two pictures**, the cockpit and the slab. See [docs/images/LICENSE.md](docs/images/LICENSE.md).
