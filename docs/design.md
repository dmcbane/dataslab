# Dataslab: design plan

Status: **draft for review**, 2027-01-01. Nothing is built. Questions that need an answer are [at the end](#open-questions).

## Decided

| Question | Decision |
|---|---|
| Scope | Characters first, with room for ships, factions and GM tools later |
| Rules | *Stars Without Number: Revised Edition* only |
| Code | A separate project. Ideas and fitting code are copied from personafix; no crates are shared |

## Scope of version 1

**In:** character creation, advancement, tracking during play, sheets.

**Later, maybe:** ships, factions, GM tools, and the deluxe edition's extra chapters (transhumans, space magic, true AIs).

**Not planned:** a hub, plugins, translations, a phone app. Personafix has or plans these; Dataslab should earn them first.

## Architecture

```
crates/core/       Rules engine: pure Rust, no files, database or UI
crates/data/       SQLite storage and migrations
crates/content/    Reads rules content from the user's own copy of the book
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
4. **Exports hold the creation record as stored**, never the computed character. Otherwise an import applies the history twice.
5. **Campaign files aren't trusted.** They open with `trusted_schema` off, and no SQL found inside one is ever run.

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
| Maximum Effort depends on skill, attributes and foci, and is at least 1 | Foci change computed values |
| Effort is committed for as long as a power is in use, for the scene or for the day | Each point remembers when it comes back |
| A partial psychic has one discipline only | The choice of discipline is part of the class |

**Every total explains itself.** The engine returns the parts of a number with it, for example `Effort 5 = 1 base + 1 skill + 2 Con + 1 focus`.

**Warnings, not walls.** A character that breaks a rule can still be saved. Each warning can be accepted with a reason, which goes into the ledger.
Real characters need this: they carry GM rulings, rewards and old mistakes.

## Rules content

**What may be included is unresolved.** No licence or fan-tool policy from Sine Nomine that covers the Revised Edition has been found so far; some of the
likely pages couldn't be read. Until that's settled, Dataslab follows personafix's stricter rule:

- The repository holds original code, including the arithmetic of the rules.
- Backgrounds, foci, techniques and gear are imported from the user's own copy into `content/`, which git ignores.
- No book text or tables in code, tests, documents or screenshots. Tests use made-up foci and gear.

If an open licence turns up, the content could ship with the app and the importer would matter less.

**Importing text isn't enough.** The engine also has to know what a focus *does*. So each entry has a small list of typed effects, such as
"Effort +1", "2 hit points per level" or "bonus skill". An effect that fits no type is shown as text and left to the players.
The list of effects is written by hand and kept with the imported content, so it needs its own backup.

**Sources.** The deluxe edition has the last word, and the free edition serves as a cross-check. Gear comes from the rulebook's own equipment chapter. The separate
*Equipment Database* compendium is by another publisher and has optional rules, so it's left out at first.

## Steps

Each step starts with failing tests and ends with something usable. Personafix had a good rules engine for a while but no data, which made it
unusable, so content comes early here.

| # | Step | Done when |
|---|---|---|
| 1 | **Numbers.** Modifiers, saves, attack bonus, hit points, Effort, encumbrance, each with its parts | Made-up characters match results worked out by hand from the book |
| 2 | **Content.** Import backgrounds, skills and foci, with effects | Counts match the book, and anything that can't be read is reported, not skipped |
| 3 | **Creation.** The app, a campaign file and the creation steps | A level 1 character of every class can be made, saved and opened again |
| 4 | **Advancement.** Ledger, level-up, undo, psychic techniques | A character goes from level 1 to 10; undo brings back the exact state before |
| 5 | **Play.** Hit points, System Strain, Effort, gear, ammunition, credits | A whole session can be tracked without paper |
| 6 | **Sheets.** Print, and Markdown in the layout of the existing vault template | A sheet can replace one kept by hand |

Steps 1 to 3 are the first version worth trying at the table, as 0.1.0.

## Open questions

1. **Are these house rules, or slips in the vault's sheet template?** The plan follows the book.

   | | Template | Book |
   |---|---|---|
   | Stowed items | Half of Strength | All of Strength |
   | Hit points | One roll, times level | One die per level, rolled again at each level-up |
   | Effort | Skill and attribute | Also bonuses from foci |

2. **Will the repository be public, under MIT or Apache 2.0 like personafix?** The plan assumes yes.
3. **Should existing characters be imported from the vault?** The plan assumes no. Most sheets are partly empty, so entering them by hand also tests the creation steps.
