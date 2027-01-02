# Large text ran out of its column

**Symptom.** With the text size set to very large, narrow windows scrolled sideways, and columns were too narrow for their content. At the normal size, the same windows were fine.

**Root cause.** The text size is set as `font-size` on `<html>`, and everything is measured in `rem`. But in `@media (max-width: 60rem)`, `rem` means the browser's initial
font size (16 px), whatever `<html>` says. So the layout changed at the same window width for every text size.

**Fix.** `#root` is a size container, and the width rules are `@container` queries. There, `rem` follows `<html>`.

**Follow-up.** The e2e scenario "preferences" checks every screen and creation step at four window widths and the largest size for sideways scrolling.
