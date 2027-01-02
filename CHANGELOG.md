# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.12.2] - 2027-01-02

### Fixed

- *The system font*, in the preferences and in themes of one's own, is the one that's set on the computer. On Linux it was any font without serifs.

## [0.12.1] - 2027-01-01

### Fixed

- In themes of one's own with medium panels, drop-downs could have light text on a light ground on Linux.
- The theme editor no longer warns about text on the background when the picture covers it, and says what bars are.

## [0.12.0] - 2027-01-01

### Added

- **A theme editor** in the preferences. Any theme can be cloned, and the copies can be named, changed, cloned again and deleted. Without the theme that's shown, the app goes back to
  *Like the system*.
- A theme of one's own has twelve colors, the picture or none, and a font if wanted: one of the app's or any that's installed. The editor names colors that are hard to read together, and stays readable itself.

## [0.11.0] - 2027-01-01

### Added

- The last three campaigns are listed under *Open a campaign*. The list is kept on this computer, and each can be taken off it.
- Campaigns can be renamed. Their file keeps its name and place.

## [0.10.0] - 2027-01-01

### Added

- Going back to the campaign, or closing the window, warns when an imported character hasn't been added yet.

## [0.9.0] - 2027-01-01

### Added

- **Installers** for Linux (AppImage, deb and rpm), Windows and macOS (14.5 or newer, for Apple's processors and Intel's). They aren't signed, so Windows and macOS warn
  when the app is opened for the first time. The [README](https://github.com/dmcbane/dataslab#install) says what to do then.
- They come with the licences of the game content, the pictures, the fonts and every library in the app.

### Changed

- The program is a quarter smaller.
- On Linux, dialogs for new files start in the documents folder, and not wherever the program runs.

## [0.8.1] - 2027-01-01

### Fixed

- Preferences that can't be read no longer leave the window empty or get replaced without a word. The app starts without them and says why.

## [0.8.0] - 2027-01-01

### Added

- **Preferences**, in the top right corner of every screen. They count at once, and are kept on this computer, not in the campaign files.
  - Themes: like the system, light, dark, high contrast, and one each for people who can't tell red from green or blue from yellow.
  - Fonts: the system's, monospace, and OpenDyslexic.
  - Four sizes of text.
  - The paper to print on, which is also remembered when it's chosen while printing.

### Changed

- The layout follows the size of the text as well as the width of the window, so large text doesn't run out of its column.

## [0.7.1] - 2027-01-01

### Fixed

- Sheets and notes list each armor with its armor class and what it protects against, and the once-per-scene ability of Experts and Warriors.
- After printing, the app no longer claims that the PDF is open, as it can't know that.

## [0.7.0] - 2027-01-01

### Added

- **Print or export** in each character's tabs. A sheet for A4 or Letter opens in the computer's program for PDFs, or is saved as one. What changes during play gets a box to
  write in.
- The same sheet as a Markdown note for Obsidian, with the main numbers as properties. Saving it again only replaces the sheet, and keeps what was written around it and
  other properties. Files without a sheet aren't touched.
- Both can include the rules text of the character's foci and techniques.
- Attacks show their range.

## [0.6.0] - 2027-01-01

### Added

- A **Play** tab that tracks a session: damage, healing, being mortally wounded, System Strain, Effort, rest, gear, ammunition and credits. Everything goes into a log, and the
  last entry can be undone, apart from the levels. What breaks a rule needs the GM's reason.
- Gear is Readied, Stowed or elsewhere, and can be bought, sold, used up and moved. Magazines are counted, and reloading takes rounds or cells from what's carried.
- Encumbrance, movement and the unarmed attack on the sheet.
- Attribute points can be lost and regained. Losing Constitution takes the hit points of the former modifier.
- Imports keep which gear is Readied, Stowed or elsewhere.

### Changed

- **Campaign files are brought up to date when they're opened. 0.5.0 and older can't open them after that.**
- Only armor that's Readied counts for the armor class. At first, that's the best one.
- Content files: weapons with a magazine need `ammunition`, and gear has `rounds`, `rechargeable` and `worn`.

### Fixed

- A number field is empty again once its number was used.

## [0.5.0] - 2027-01-01

### Added

- Import characters: the PDFs of swncharactercreator.com and SWN Freebooter, the official form filled in on a computer, and share links of swncharactercreator.com.
- Before a character is added, the app shows what's still missing, where the rules give another number than the sheet, and what wasn't taken over.
- Imported characters can be corrected and completed, and then advance like any other.

### Changed

- Campaign files stay the same, but 0.4.1 and older can't read imported characters in them, and say so.

### Fixed

- The sixth result on the Thug's Learning table is Stab or Shoot, not only Stab. **Thugs who have it must choose one of them now.** Those with later levels have to undo
  them first, as the choices of level 1 are locked.

## [0.4.1] - 2027-01-01

### Fixed

- The sheet goes back to the character when a level-up is left by changing the tab.
- Points left of a focus are gone once their skill is at level 4, as nothing can be done with them.
- The note on hit points no longer names a number that *Die Hard* can change.

## [0.4.0] - 2027-01-01

### Added

- Level up, step by step like the creation: hit dice, foci, skills, techniques and attributes, with what each costs and the points that are left.
- Spend saved skill points between levels.
- A history of every level and training. The last one can be undone, which brings back the exact state before.

### Changed

- The choices of level 1 are locked while there are later levels. Name and goal aren't.
- Campaign files of earlier versions are brought up to date when they're opened. **Dataslab 0.3.0 and older can't open them after that.**

## [0.3.0] - 2027-01-01

### Added

- Artwork: a cockpit behind the app, and a dataslab on the start screen. The icon is drawn after it.

## [0.2.0] - 2027-01-01

### Added

- Choose a single step or the whole character at random, always by the book. The last random choice can be undone.

## [0.1.1] - 2027-01-01

### Fixed

- The number of a bought item can be typed normally.
- A campaign file that can't be read no longer keeps others from being opened.
- "Leave without saving" works even when the campaign file is gone.
- Choices from the same result rolled twice can be told apart.

## [0.1.0] - 2027-01-01

The first version of the app.

### Added

- Make level 1 characters of every class, step by step. Each step shows its status with the reason, and the sheet beside them explains every number.
- Start, open and close campaign files. Every change is saved at once.
- Roll dice in the app or type what real dice show.
- Broken rules can be allowed with the GM's reason.

## [0.0.7] - 2027-01-01

### Added

- Campaign files (`.slab`): one file holds the characters of a campaign, as their choices and rolls. Files of newer versions, files changed by other
  programs, and characters that can't be read are reported.

## [0.0.6] - 2027-01-01

### Added

- Character creation in the rules engine: the book's steps with their status, what can still be chosen, broken rules the GM can allow, and a sheet with
  armor class and attacks.
- *Wild Psychic Talent*'s Effort and its technique.
- Content format: `skill_damage`, for foci that add a skill to damage.

## [0.0.5] - 2027-01-01

### Fixed

- More mentions of the setting are taken out of the content.

## [0.0.4] - 2027-01-01

### Added

- The [content](content) of the free edition, with Kevin Crawford's permission: 19 skills, 20 backgrounds, 25 foci, 69 psychic techniques, 18 kinds of
  armor, 42 weapons, 65 pieces of gear and 10 starting packages.
- `make check-book` compares it with your own PDF of the book.

### Changed

- Content format: entries have the book's `text` instead of a `summary`, and packages have neither.

## [0.0.3] - 2027-01-01

### Changed

- Content format: a weapon has a list of `skills` instead of one `skill`.

### Added

- Weapons that are placed instead of aimed, and weapons that add the skill to their damage.

### Fixed

- A background's free skill can be a choice, such as any combat skill.
- Dice and bonuses with a stray `+`, such as `1d6++1`, are reported.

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
