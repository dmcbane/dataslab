# Dataslab: design plan

Status: **draft for review**, 2027-01-01, fifth version. Steps 1 to 7 are done. What's still open is [at the end](#open-questions).

## Decided

| Question | Decision |
|---|---|
| Scope | Characters first, with room for ships, factions and GM tools later |
| Rules | *Stars Without Number: Revised Edition* only |
| Code | A separate project. Ideas and fitting code are copied from personafix; no crates are shared |
| House rules | None. The rulebook decides wherever an old sheet or template differs from it |
| Repository | Public. Code under MIT or Apache 2.0, game content under its own notice |
| Content | Free edition content ships with the app, by permission. The app stays non-commercial |
| Import | From swncharactercreator.com and swnfreebooter.net, not from the Obsidian vault |

## Scope of version 1

**In:** character creation, advancement, import from two websites, tracking during play, sheets.

**Later, maybe:** ships, factions, GM tools, and the deluxe edition's extra chapters (transhumans, space magic, true AIs).

**Planned for later:** [translations](#translations), like those in personafix.

**Not planned:** a hub, plugins, a phone app. Personafix has or plans these; Dataslab should earn them first.

## Architecture

```
crates/core/       Rules engine: pure Rust, no files, database or UI
crates/data/       Campaign files (SQLite)
crates/content/    Loads game content and checks it
content/           Game content of the free edition with its effects
crates/import/     Reads characters from other tools
apps/desktop/      Tauri 2 app: thin Rust commands, React + TypeScript screens
```

Kept from personafix:

- **The rules engine stands alone**, so every rule can be tested without the app.
- **Append-only ledger.** A character is a creation record plus events. The current sheet is always worked out from them.
- **One SQLite file per campaign** (`.slab`), easy to copy and back up.
- **Commands are thin** wrappers around functions that tests can call with an in-memory database.

Left out:

- **The edition trait.** There is one ruleset, so plain functions will do.
- **A repository trait for the database.** In personafix it ended up as dead code.

## Ledger rules

Most of these come from bugs recorded in personafix's dev journal.

1. **One action is one event.** A level-up holds its hit point dice, skill points, focus, techniques and attribute boosts together.
   Split events could be half undone.
2. **Dice are stored, not just totals.** New maximum hit points depend on the previous maximum, so they can't be worked out later.
3. **Undo appends an event** that cancels the last one. Nothing is deleted.
4. **Exports hold the creation record as stored**, never the computed character. Otherwise an import applies the history twice. Printed sheets and notes are for reading, and can't be imported.
5. **Campaign files aren't trusted.** They open with `trusted_schema` off, and no SQL found inside one is ever run. As triggers would still run, a file
   whose schema isn't exactly Dataslab's is refused.
6. **Two versions are stored:** one for the tables and one for each record of a character. Anything newer than the program is refused, never half read.
7. **Every character has a revision**, which goes up with each change. Saving an old one is refused, so two windows can't overwrite each other.

**Four kinds of event** so far: a level-up, training (saved points spent between levels), attribute points lost or regained, and undo. What's gained in one is a list in the player's order, and each
entry holds the choices that come with it, such as a free technique.

**A level-up is a draft until it's recorded**, and only complete ones are: nothing may be missing, and every broken rule needs the GM's reason. The app's command
checks that again, whatever the screen says.

**The creation is locked while later events count**, except for name and goal, as they build on it. Undoing them unlocks it. What was undone stays in the history.

**Version 2 of the tables** added the events. Files of version 1 are first checked like any other, then brought up to date when they're opened. Older programs refuse
them from then on.

**Play is a ledger of its own.** What happens at the table is stored beside the levels, with its own undo. So a wound doesn't lock level 1, and undoing a level doesn't
take back a session.

- **A deed stores what came of it**, such as the damage that's there now, and not the rule that led to it. A later level or a corrected rule can't change what was played.
  Of gear, only the things that changed are stored, as a session has many shots.
- **Damage is stored, not the hit points left**, so a new maximum needs no correction. Being mortally wounded, frail or dead is stored too, and not guessed from 0 hit points.
- **The first change of gear copies all of it.** From then on, the equipment and credits of the start are locked until that's undone.
- **Attribute points lost** are the exception: they go into the ledger of levels, as later hit dice depend on when it happened.
- **Actions wait for each other** on the screen, as each needs the revision of the one before. Two quick clicks are two shots.

**Version 3 of the tables** added play.

## Sheets

**One document, two kinds of sheet.** The engine turns a character into a plain list of what a sheet says, and both the PDF and the note are written from it, so they
can't disagree.

- **Printing goes through a PDF**, which the computer's own program opens. The windows that Tauri has on Linux, macOS and Windows each print in another way, as personafix
  found out. [Typst](https://typst.app/) lays out the pages from a template that can read nothing but the character. Names and notes are data to it, never code.
- **A note is updated in place.** The sheet is between two marks, and only that part and Dataslab's own properties are replaced. A file without exactly one sheet is refused. The new
  file is complete before it takes the place of the old one.
- **Letters that the font lacks** would be empty boxes on paper, so the app names them. It has Latin, Greek and Cyrillic ones.
- **The rules text** is that of foci and techniques, up to the character's level. Gear only has its numbers.
- **Compared with the official form and Freebooter's sheets**, everything that the rules work with is there. Not there: species, homeworld, languages, contacts, employer,
  debts and achievements, which have no place in the app but the notes of imported characters, as well as cyberware, vehicles and ships.
- **How pages look can't be tested**, only what's on them and how many there are.
  `SHEETS=folder cargo test -p dataslab-desktop --lib -- --ignored` writes some to look at.

## Preferences

Theme, font, size of the text and paper belong to the person at the computer. So they're kept in the app's own storage, and not in campaign files, which get passed around.

- **The last three campaigns** are kept the same way, by name and path. A file that was moved stays in the list until it's taken off or pushed out.
- **Like the system is the default.** The other themes only replace the colors in `style.css`.
- **Themes of one's own** are complete copies, so a later version of the built-in one doesn't change them. Cloning asks the browser for the colors, so they're only in `style.css`.
  `themes.ts` sets them as styles of the page. It counts as dark if the text is lighter than the panels.
- **What's directly on the picture is always light**, as the picture is dark. In an own theme with light panels, the accent is lightened there until it can be read. Without the picture, its
  colors count everywhere.
- **Colors that are hard to read are named, not refused.** The built-in themes have to pass the same check in the tests.
- **The system font is `font: menu`** in `style.css`. WebKit on Linux doesn't know the name `system-ui`, and takes any font without serifs for it.
- **The preferences stay usable in every theme.** If its colors would hide them, they and their button have those of the dark theme. They never have an installed font, which could be one of pictures.
- **Tests read the colors from `style.css`.** They check the contrast of every theme, and simulate color blindness to check that good and bad stay apart in the themes made for it.
- **The layout uses container queries, not media queries.** In media queries, `rem` ignores the chosen size of the text.
- **What can't be saved still counts** until the app is closed, and the app says that it wasn't saved. What can't be read is said too, and the app starts without it.
- The app is in English only so far, so there's no choice of language. See [translations](#translations).

## Releases

1. Raise the version in `Cargo.toml` and write its part of the changelog.
2. Start the workflow *Release* by hand. It builds, tests, installs and starts the app on all three systems, and makes no release. Look at the pictures it took.
3. Push the tag, such as `v0.9.0`. That does the same again and makes a **draft** with the installers, their checksums and the changelog. Somebody looks at it and publishes it.

- **Only the last job can write** to the repository, and it runs no code of the libraries.
- **Linux is built on the oldest Ubuntu there is**, as a program doesn't start on systems older than its own.
- **Macs get a signature without a certificate.** With none at all, macOS calls the app damaged and offers no way to open it.
- **macOS 14.5** is the first that surely knows the CSS function `light-dark()`.
- **An AppImage sets paths to its own libraries**, and other programs break with them. So `appimage.rs` takes them away from the program that opens a sheet. The working folder has to
  stay, as WebKit is found from there.
- **The licences are collected by `tools/release.mjs`** when the installers are built. A library without one stops the build.

## Rules that shape the model

Checked against the Revised rulebook. These are the places where a simple model would go wrong.

| Rule | Consequence |
|---|---|
| A skill picked at creation starts at 0, then goes to 1; a third pick becomes another skill | Creation is an ordered list of picks, not a set of final levels |
| A focus's bonus skill is a pick at creation, but 3 skill points when gained later, and then ignores level minimums | The same focus is applied in two ways |
| Leftover points from such a focus stay with that skill | Credit is stored per skill |
| Skill points come with limits: an Expert's bonus point isn't for combat or psychic skills; a psychic must spend one a level on psychic ones | There are several pools of points, not one number |
| *Psychic Training* level 2 gives points for one discipline, also for levels already gained | Taking a focus can look back at the history |
| A technique is chosen at once when a psychic skill rises; more can be bought | The level-up screen must insist on the choice |
| On a level-up all hit dice are rolled again, each at least 1; the total counts only if higher, otherwise the maximum rises by 1 | Hit points need the history |
| At most five attribute boosts, each dearer, the later ones with a minimum level | Boosts are counted, not just added |
| Maximum Effort depends on skill, attributes, foci and the Metapsionics core technique, and is at least 1 | Foci change computed values |
| Effort is committed for as long as a power is in use, for the scene or for the day | Each point remembers when it comes back |
| A partial psychic has one discipline only | The choice of discipline is part of the class |

**Every total explains itself.** The engine returns the parts of a number with it, for example `Effort 5 = 1 base + 1 skill + 2 Con + 1 focus`.

**Warnings, not walls.** A character that breaks a rule can still be saved. Each warning can be accepted with a reason, which goes into the ledger.
Real characters need this: they carry GM rulings, rewards and old mistakes.

## Rules content

**Kevin Crawford allows it.** An email of 2027-01-01 answers one that described Dataslab as free, non-commercial and open source, with the game content in a
folder of its own under its own notice:

- **The free edition's text may be included as written**: psychic powers, foci, gear and backgrounds, much like what's in the SRDs of Sine Nomine's other games.
- **Setting content stays out.** Mentions of the Scream and other setting details are trimmed from the texts.
- **GM tools stay out.**
- **Credit:** naming the source and its author in the folder with the data is enough.

So these are the rules for [`content/`](../content):

- **Dataslab stays free of charge**, without ads or paid features.
- **The content isn't under MIT or Apache**, as those allow commercial use. Its [notice](../content/LICENSE.md) says whose it is and what the permission covers.
- **Everything comes from the free edition.** Anything only in the deluxe edition or in supplements stays out of the repository, tests and screenshots.
  `make check-book` compares the sentences, pages and equipment tables with the PDF. Backgrounds' tables, packages and gear with two tech levels were compared separately.
- Books and players' character sheets stay in `vendor/`, which git ignores.

The illustrations of the publisher's art pack may be used royalty-free, also in other projects, with credit to the artists. Its `README.txt` says so.

**Text isn't enough.** The engine also has to know what a focus *does*. So each entry has a small list of typed effects, such as
"Effort +1", "2 hit points per level" or "bonus skill". An effect that fits no type is shown as text and left to the players.
The effects are written by hand and ship with the content.

**Sources.** Only the free edition, which covers all of version 1. Gear comes from the rulebook's own equipment chapter. The separate
*Equipment Database* compendium is by another publisher and has optional rules, so it's left out at first.

## Importing characters

| | swncharactercreator.com | swnfreebooter.net |
|---|---|---|
| What there is | A share link, and a PDF with form fields | A PDF with plain text only |
| Levels | 1 | Any |
| Shows how the character was made | The link does: rolls, picks and foci. The PDF only has results | No, only results |
| How it's read | Link: its parameters. PDF: its fields | By the labels and layout of the text |

- **The link is the better source** for the first site, as it replays the creation steps. The PDF is the fallback.
- **The official fillable sheet has nearly the same fields** as that PDF, so hand-filled ones can be read as well. People type anything into them, so
  whatever isn't understood is shown for correction.
- **Freebooter has no data export.** Its characters are stored in the user's account there, and Dataslab won't reach into it.
- **Scanned sheets** aren't read.

An imported result has no history. So a character can also begin with a **snapshot**: everything as it stood at that level. Its ledger starts from there. What
later rules need but the sheet doesn't say, such as how many attribute boosts were bought, is asked for.

The app shows what was found before anything is added: what's still missing, where the rules give another number, and what wasn't taken over. Mistakes can be
corrected there or later, until the character has a level of its own. What no rule depends on goes into the character's notes.

A snapshot is **missing** something or has something **odd**. What's missing has to be filled in before the character can advance; what's odd is only remarked on.

Files come from anywhere, so they aren't trusted: size, pages, fields and nesting have limits, and a file beyond them is refused, never
read in part. One gap is known: the PDF library limits each compressed stream by itself and not all of them together, so a file made for it can
still use up the memory and end the app. Nothing saved is lost, as campaign files are written in transactions. Reading PDFs in a process of its own would close it, which is
worth it once Dataslab opens files that nobody chose by hand.

After an import, Dataslab works out every number itself and lists where the sheet differs. The sheet's numbers are never silently changed or silently believed.

swncharactercreator.com is GPL-3 and Freebooter's source isn't published. Their formats are read with original code, and nothing of theirs is copied.

## Status of the creation steps

swncharactercreator.com puts an icon beside the title of each step: a red cross, a green tick or a warning sign. They stay visible when a step is closed,
so one look shows what's left. Dataslab does the same and adds the reason in words, as the icon there doesn't say what is missing.

| Status | Meaning | Example |
|---|---|---|
| To do | Nothing chosen yet | "Choose a class" |
| Unfinished | Something is still missing | "1 skill pick left" |
| Breaks a rule | Complete, but not by the book | "Shoot is above level 1" |
| Allowed | The GM accepted it, with a reason | "Reward from the last campaign" |
| Done | Complete and by the book | |
| Optional | Can stay empty | "No goal yet" |

- **The rules engine decides the status**, from the same checks as the warnings, so the two can't disagree.
- **Steps can be done in any order.** Changing an earlier choice updates the later steps at once: a new class may reopen foci.
- **Icon, words and colour** together, never colour alone.
- The level-up screen works the same way.

**At random.** Each step can be chosen at random, and so can the whole character. The engine tries until the step has nothing to complain about, so the
rules are written down only once. Chance itself comes from the app. As every change is saved at once, the last random choice can be undone until something
is changed by hand. Names and goals come from Dataslab's own short lists.

## Steps

Each step starts with failing tests and ends with something usable. Personafix had a good rules engine for a while but no data, which made it
unusable, so content comes early here.

| # | Step | Done when |
|---|---|---|
| 1 | **Numbers.** Modifiers, saves, attack bonus, hit points, Effort, encumbrance, each with its parts | Made-up characters match results worked out by hand from the book |
| 2 | **Content.** Backgrounds, skills, foci, techniques and gear, with effects | Everything is there by count, each entry names its page in the free edition, and mistakes in the files are reported, not skipped |
| 3 | **Creation.** The app, a campaign file, the creation steps and their status | A level 1 character of every class can be made, saved and opened again |
| 4 | **Advancement.** Ledger, level-up, undo, psychic techniques | A character goes from level 1 to 10; undo brings back the exact state before |
| 5 | **Import.** Share links, form PDFs, Freebooter PDFs | Every sample in `vendor/characters/` is read, except scans, and its differences are listed |
| 6 | **Play.** Hit points, System Strain, Effort, gear, ammunition, credits | A whole session can be tracked without paper |
| 7 | **Sheets.** Print, and Markdown for an Obsidian vault | A sheet can replace one kept by hand |
| 8 | **Preferences.** Themes, fonts, text sizes and paper | Every screen can be read in every theme, and fits at the largest size |
| 9 | **Installers** for Linux, Windows and macOS, with the licences of the fonts and the content | Somebody without Rust or Node can install the app |

**So far:** steps 1 to 9 are done. Step 2 is the [file format](content-format.md), its loader and the free edition's content.
Vehicles, drones and services aren't part of it, as version 1 is about characters.

Not tracked: experience points, as groups award them in different ways (the app only shows how many the next level takes), dates, the rounds since somebody went down,
and what drugs and powers do beyond hit points, System Strain and Effort. Dice at the table are rolled at the table.

**Real sheets as a second check.** From step 1 on, tests that only run locally compare the engine with the sheets in `vendor/characters/`. `make test-sheets` runs them, also for the import, and `make show-sheets`
shows what the import reads. They're marked as ignored with the reason, so nobody takes them for passed. The encumbrance that Freebooter
prints is compared too. The book decides when they disagree, since sheets contain mistakes. Committed tests use made-up characters.

## Translations

Not started. They should work like those in personafix, which has English, German, French, Japanese, Brazilian Portuguese and Chinese. Its
[guide](https://github.com/dmcbane/personafix/blob/main/docs/translations.md) has the details. What to take over:

- **Only what's shown is translated.** Campaign files and comparisons stay in English, so a campaign opens the same in every language.
- **The English text in the code is the key**, and each language has JSON files for the rest. Sentences are never joined from pieces.
- **The rules don't know the language.** They return messages with their parts, and the screens and sheets translate them.
- **A check in `make lint` and CI** finds missing and unused texts, and a made-up language marks what can't be translated yet.
- **The choice of language** goes into the preferences.

What's different here:

- **The game's texts need their own answer.** Crawford's permission is for the free edition's text as written, and doesn't mention translations. Until he's asked, only Dataslab's own texts
  can be translated. Personafix takes translated names from Chummer's files, and there's no such source here.
- **Fonts:** Noto Sans, which the printed sheets use, has no Japanese or Chinese, and neither has OpenDyslexic.

## Open questions

- May the free edition's texts be translated? See [translations](#translations).
