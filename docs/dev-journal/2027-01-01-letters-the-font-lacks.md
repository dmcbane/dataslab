# The minus sign on printed sheets was missing from the font

**Symptom:** the PDF would have had an empty box in "15 base − 1 Dexterity". No error and no warning.

**Cause:** the Noto Sans files that come with the app are a selection of letters, and the real minus sign (U+2212) isn't among them. Typst says nothing about such letters.

**Fix:** `pages.rs` puts an en dash in its place, and compares everything on a sheet with the letters of the font. A test does so for all the rules text. What's still missing,
such as Japanese names, is told to the player.

**Also there:** blocks in a Typst grid without `row-gutter` were drawn over each other. Tests read the text and found nothing wrong, so look at the pages after changing
`sheet.typ`: see "Sheets" in the [design](../design.md).
