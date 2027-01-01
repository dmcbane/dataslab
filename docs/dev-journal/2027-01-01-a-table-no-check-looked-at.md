# A table that no check looked at

**Symptom.** An imported Thug was refused the skill Shoot, which the site had given for the sixth result on the Learning table.

**Root cause.** The content said "Stab", and the book says "Stab or Shoot" (page 15). The mistake was in released versions. `make check-book` compared sentences,
pages and the equipment tables, but not the skill tables beside the backgrounds, and nothing said that it left them out.

**Fix.** The entry, and `tools/check_book.py` now compares those tables too: 60 lists, three for each background.

**Note.** It came out by comparing 60 random characters of swncharactercreator.com with what Dataslab makes of their links. A second, independent source finds what
tests written from the same content can't.
