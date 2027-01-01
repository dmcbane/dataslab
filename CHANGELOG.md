# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.0.2] - 2027-01-01

### Added

- A [file format](docs/content-format.md) for game content: skills, backgrounds, foci, techniques, equipment and starting packages, with typed effects.
- A loader that checks the files and reports all problems at once, and `make check-content` to run it on a folder. There's no game content yet.

## [0.0.1] - 2027-01-01

### Added

- Rules engine for attribute modifiers, saves, attack bonus, hit points, Effort and encumbrance. Every total but the
  encumbrance shows what it's made of.
- A local check of the engine against one's own character sheets.
- [Rulings](docs/rulings.md) for what the rulebook leaves open.
