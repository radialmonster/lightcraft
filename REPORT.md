# 6885-w5: who made the settings after a forced catalog update; photo.inspect

Branch claude/6885-w5. Base (pull request head) 79b8db65f369b8f0bb2cef2634465c1e120e7373.
Commits: 50945a62 (fix, docs, tests), 0d46e08b (History-cursor check in the test; the import's History ops moved
into `history_ops` for clippy's complexity limit). Two commits: the first was pushed on compiling, no force-push.
No merge of main; the format number (journal.rs:247 thread) is untouched.

## Root cause
Symptoms: (1) after a person's edit and an updateExisting import, the next default import keeps the catalogue's
settings as the person's and counts preservedExistingEdits, and a sidecar save writes lc:edited True; (2)
photo.inspect prints settings_by_no_one: true for a photo a person has since edited.
Why (1): the default import keeps settings when `settings_by() != NoOne` (lightroom_catalog.rs:1860), and the sidecar
writes the same answer (sidecar.rs:1371). Why Person: `Photo::settings_by` answered Person for ANY History step
(model.rs, old line 860), before looking at the photo's word. Why was the word not enough: the forced update set the
word only on a record with no History (old lightroom_catalog.rs:2215), and even if set it is outranked. Why does the
order matter: the photo's word and History are two unordered records of who changed the settings; "who made the
CURRENT settings" is a question of which change came last, and a bool beside History can't say that. The decision
that makes the bug possible: settings_by asked "has a person ever edited" instead of "who made the change the photo is
at now".
Why (2): inspect printed the stored word (query.rs:516), not the answer: the same problem from the other side.
Same cause, other symptoms: Go to History Step back to a person's step after a forced update (should be the person's;
and up again, nobody's); Duplicate's `edited_here` (convert.rs:1397) and the packet-on-import-look rule
(lightroom_catalog.rs:2248) giving the forced settings a person's treatment. All now follow the one answer.
Fix (one rule in one place): History is the ordered record, so its CURRENT step (at the cursor, else the latest)
answers, and a step can say nobody made it (`HistoryStep.by_no_one`). The forced update puts a step of the
catalogue's on top of the person's History (as an edit would: steps after the cursor drop, trimmed like any step; one
already on top takes the new settings rather than stacking) and still sets the photo's word, which answers when there is
no History (Clear History on such a photo empties History, as for any nobody's settings). The import batch carries
the new History with SetHistory + SetHistoryCursor, so Edit > Undo of the import gives the person's History and
settings back. photo.inspect reports `settings_by() == NoOne`, not the stored word.
Earlier rounds kept adding facts to who-made-it (lens chosen, sidecar marker, older records); none carry order. Now the
ordered record (History) answers. Rejected: clearing the word on every person's change (needs a new undoable op on 70+
call sites plus three direct History writers); comparing settings with the current step (As Shot resolution breaks it).

## Neighbour list
- `Photo::settings_by` callers: catalogue import keep/count (lightroom_catalog.rs:1860) covered, tested; sidecar
  lc:edited (sidecar.rs:1371) covered, tested; Clear History `nobodys` (develop.rs:2212) covered (the forced update
  also sets the photo's word, so an emptied History still reads nobody's); Duplicate (convert.rs:1397) covered by the
  rule; packet on import look (lightroom_catalog.rs:2248) covered by the rule; `edited_here` (model.rs) same rule.
- photo.inspect (query.rs:516) changed; MCP/CLI/control channel use the same command. develop.get not affected (no
  provenance).
- History ops/trim not affected (the field rides along); Go to History Step covered via the cursor, tested; the
  History panel shows the step "Lightroom catalog"; the first-edit Import step not affected (History isn't empty).
- Format: the field is left out when false, listed under format 37 (journal.rs, docs/catalog-persistence.md); an older
  build drops it and reads the step as the person's (keeps and counts: the conservative side).
- Undo/redo: the import's SetHistory/SetHistoryCursor inverses, tested; repeated rows of one photo compose (the step on
  top takes the later row's settings); virtual copies clear History as before.
- Every HistoryStep literal in the repository gained `by_no_one: false` (whole-tree text search; no cfg-gated users).
- CPU/GPU/web worker: no render change; wasm check: see Checks.

## Tests
- lightroom_catalog::tests::a_forced_update_says_the_catalogue_made_the_settings: manual edit (Person, sidecar
  lc:edited True) -> forced update (catalogue's settings, preservedExistingEdits 0, person's "Exposure" step still in
  History, NoOne, sidecar False) -> default re-import (newer catalogue settings follow, 0 kept, NoOne) -> a later edit
  is the person's -> undo back past the forced update (person's 1.0, Person) -> default re-import keeps it, counted 1
  -> forced again, Go to History Step to the person's step (Person) and back to the catalogue's (NoOne).
- lightroom_catalog::tests::inspect_says_who_made_the_current_settings: inspect true before, absent after a manual
  edit while the stored word stays true.
- Fail without the fix (reverted, keeping only the new field): both, at the NoOne/lc:edited False check after the
  forced update and at "a person made them". Half-right versions tried: rule reading only the latest step
  (ignoring the cursor): ran, the forced test fails at the Go to History Step check (added for that). Not run: the word
  set on every forced update without the step (it is outranked by History exactly as in the reverted run).

## Checks
Ran: cargo fmt --all --check (clean); cargo +stable clippy (rustc 1.101.0, after rustup update stable) -p
lightcraft-catalog -p lightcraft-engine -p lightcraft-ui-egui -p lightcraft --all-targets -D warnings: clean;
lightcraft-catalog lib tests: 627 passed, 5 ignored; lightcraft-engine lib tests filtered lightroom_catalog, history,
sidecar, settings_by, inspect: 467 passed (and earlier lightroom_catalog/history/sidecar/lens_choice/convert: all
passed), RUST_TEST_THREADS=2; cargo +stable check --target wasm32-unknown-unknown -p lightcraft-catalog -p
lightcraft-engine: ok.
Not run: the full engine and ui-egui test suites, cargo xtask ci, the web app's wasm build, and the ui-egui tests whose
HistoryStep literals changed (compiled under clippy --all-targets only).

## Replies
PRRT_kwDOU1ac_M7J8AzN: Fixed: History's current step now says who made the settings, and an updateExisting import puts a step of the catalogue's on top of the person's History (kept below for undo and Go to History Step), so the next default import follows the catalogue without counting a kept edit and the saved sidecar says not edited; undoing the import makes them the person's again. Tested manual edit -> forced update -> default re-import with the sidecar marker checked in between.
PRRT_kwDOU1ac_M7J8AzI: Fixed: photo.inspect now reports `Photo::settings_by()`'s answer instead of the stored flag, tested before and after a manual edit.
PRRT_kwDOU1ac_M7Jf9SD: Not part of this change; the format number is still set when the conflicts with main are resolved.

## Pull request text (sentences that change)
Add: "Who made a photo's settings is answered by History's current step; an Update existing import that replaces a
person's settings adds a step of the catalog's on top of their History, which stays below to go back to, and undoing
the import makes the settings theirs again. photo.inspect reports that answer."
Format note: format 37 now also covers `HistoryStep.by_no_one`.

## New issues
None found.
