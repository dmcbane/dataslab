# Dataslab

A character manager for *Stars Without Number: Revised Edition*. It's named after the in-game dataslab, the compad's larger
sibling, and is a companion project to [personafix](https://github.com/dmcbane/personafix), which does the same for Shadowrun.

> **Status: early development.** There's no app yet, only the first part of the rules engine and the
> [file format](docs/content-format.md) for game content. The plan is in [docs/design.md](docs/design.md), and how unclear
> rules are read is in [docs/rulings.md](docs/rulings.md).

## What it will do

- **Create characters** by the book's steps, showing at a glance what's still missing
- **Advance them**, and keep a history of every level, purchase and change
- **Track play**: hit points, System Strain, Effort, ammunition, credits and encumbrance
- **Import characters** from swncharactercreator.com and SWN Freebooter
- **Explain its numbers**: every total shows what it is made of
- **Warn instead of forbid**: the GM can allow anything, with a note of why
- **Print a sheet**, or write one as Markdown for an Obsidian vault

Ships, factions and GM tools aren't part of the first version.

## Rules content

Dataslab is planned to include content from the game's free edition, and will stay non-commercial. Its author has said informally that non-commercial tools may use that
content; [docs/design.md](docs/design.md#rules-content) quotes him and explains the limits. Content from the deluxe edition and supplements won't be included.

Dataslab is an unofficial fan project. *Stars Without Number* is by Kevin Crawford, published by Sine Nomine Publishing.

## Development

Needs [Rust](https://rustup.rs/).

```sh
make test   # Run the tests
make lint   # Clippy and formatting
make help   # Show all commands
```

## License

The code is dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE). These licences don't cover game content, which belongs to
Sine Nomine Publishing.
