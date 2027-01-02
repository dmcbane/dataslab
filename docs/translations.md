# Translations

The app is in English, German, Spanish, French, Japanese, Brazilian Portuguese and Simplified Chinese. What it says is
translated. What the book says isn't: names of skills, foci, techniques, gear and backgrounds, and the rules text stay
English. The permission to use the book's text doesn't mention translations, so that has to be asked first.

A character made in any language is stored the same. `apps/desktop/e2e/languages.mjs` checks that.

## How it works

- The English text in the code is the key. There's no file for English.
- `apps/desktop/src/lang/<code>/*.json` has the translations, and `languages.json` lists the languages. `screens.json` is
  for what's in `apps/desktop/src`, `rules.json` for what comes from Rust.
- Rust never translates for the screens. It sends a `Said`: the English sentence, its template and its parts. Only what's
  made in Rust, the PDF and the note, is translated there, with the same files (`src-tauri/build.rs` packs them in).
- A missing translation shows the English text. A listed language has to be complete, or `make lint` fails.

## Writing texts

| What | TypeScript | Rust |
| --- | --- | --- |
| a text | `t("Remove {name}", { name })` | `say!("{name} is empty", name = book(name))` |
| what depends on a number | `tn(n, "{n} point", "{n} points")` | `say_n!(n, "{n} point", "{n} points")` |
| a constant, translated where it's shown | `k("Light")`, later `t(label)` | `k("level")`, later `word(…)` |
| a word with two meanings | `tIn("paper", "Letter")` | another English text |
| a sentence with elements in it | `rich("Costs {price}", { price: <b>5</b> })` | |
| a message from Rust | `said(message)` | |
| something in the book, or an attribute | `named(name)` | `book(name)`, or the attribute itself |
| a list | `listed(parts)`, `sentences(parts)` | `list(parts, Joint::And)` |

- Write whole sentences with places in them. Don't put sentences together from pieces, as the order differs.
- **What's stored, compared or sent stays English.** An `<option>` has the English value and a translated label.
- `Said::untranslated(…)` is for what comes from elsewhere, such as a library's error.
- Modules that node's tests read import from `lang/words.ts`. `lang/index.ts` needs Vite.
- Text of the book is in `<Prose>`, which says that it's English.

## Checks

- `node tools/i18n/check.mjs` finds texts that are put together, shown without being translatable, missing, unused, or that
  have other places or plural forms than they need. It's part of `make lint`.
- `node tools/i18n/check.mjs --missing de` lists what's left to translate, as JSON. Add a path such as `crates/` for a part.
- `make test-app` runs the whole test in a made-up language too, `x-marked`, which puts ⟦marks⟧ around all that can be
  translated, and fails where text has none. In development it's among the languages in the preferences.
- `SHEETS=folder SHEETS_IN=ja cargo test -p dataslab-desktop --lib sheets_to_look -- --ignored` writes sheets to look at.

## A new language

1. Add it to `languages.json`, under its own name, and make its folder.
2. Translate everything. `es`, `fr` and `pt-BR` have the plural form `many` besides `one` and `other`; `ja` and `zh-CN` have
   only `other`. `Language::form` in `crates/core/src/language.rs` has to know the forms too.
3. If its letters aren't in Noto Sans, add a font in `src-tauri/fonts/`, and to `families()` in `pages.rs`.
4. Run `make lint test test-app`, and look at the screens (`E2E_SHOTS=folder make test-app`) and the sheets.

## Words

Short and friendly, as one player to another: German, Spanish and French with *du*, *tú*, *tu*, Brazilian Portuguese with
*você*, Japanese in です・ます for sentences. Buttons and labels are as short as they can be. No official
translation of the game was used; these are words of our own. Nobody who grew up with these languages has read them yet, so
corrections are welcome.

| English | Meaning | German |
| --- | --- | --- |
| skill, focus, technique, discipline | | Fertigkeit, Fokus, Technik, Disziplin |
| level | of characters, skills and foci | Stufe |
| hit points, hit die | | Trefferpunkte (TP), Trefferwürfel |
| armor class (AC) | | Rüstungsklasse (RK) |
| save | roll to resist something | Rettungswurf |
| System Strain | what healing and cyberware cost the body | Systembelastung |
| Effort, commit Effort | what psychics use; it's bound for a time, then free again | Anstrengung, binden |
| encumbrance | points of weight, not kilograms | Traglast |
| Readied, Stowed | at hand, or packed away | griffbereit, verstaut |
| round | of ammunition, but "sixth round" is of combat | Schuss, Runde |
| burst, suppress | ways to fire a weapon | Feuerstoß, Niederhalten |
| Shock | damage even on a miss | Schock |
| GM | | Spielleitung |
| sheet | of a character | Bogen |
| gear, item | | Ausrüstung, Gegenstand |
| credits | the money, `Credits` | Credits |
| Growth, Learning, Any Skill | tables and results in the book, so in English | „Growth“ |
| Expert, Psychic, Warrior, Adventurer, partial psychic | the classes | Experte, Psioniker, Krieger, Abenteurer |
| theme | of the app | Design |
