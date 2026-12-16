# 0010 A setting is one row of a schema; the type stays the truth about its value

[Русская версия](0010-settings-schema.ru.md)
Status: accepted
Date: 2026-12-01

## Context
Adding one setting meant about six hand edits that could drift apart: the field and its default, the page row, the click handler, the search
entry, and two document rows. 218 settings were each reachable, but a new one could be forgotten in any of those places. The plan (rule 10,
S-9) wants everything customizable from the UI, which means more settings, not fewer.

## Decision
`shell/src/schema.rs` holds rows: the field, its shell.json key, its page, label, hint, search words, level (quick, area, everything) and kind (yes/no,
or a whole number with a range, a step and a unit). A page draws a row with `schema::toggle` or `schema::slider`; the click and the slider
need no handler (a fallback changes the setting through the same `lenient` path as a file); settings search is fed by the rows. `Settings`
stays a plain struct: the type is the truth about a value, the row says how a person meets it. Pages move onto rows one at a time, each
with identical golden pictures; hand-written rows keep working until moved. A record of every default (`shell/data/defaults.json`) makes a
change of a default a visible, deliberate edit.

## Consequences
- A new yes/no or number setting is: a field, a row, two document rows. The tests check that the row names a real setting on its grid, that
  the documents cover it and that its default matches the record.
- Other kinds (a choice, a colour, text) and the generic Look editor and "customize this" panels (CU3, CU4) are built on the same rows later;
  the `level` field is already there for them.
- The schema deliberately does not replace the settings type with a table: that would give up the compiler's checking of every use.
