# 6885-w5: who made the settings after a forced catalog update; photo.inspect

Branch claude/6885-w5. Base (pull request head) 79b8db65f369b8f0bb2cef2634465c1e120e7373.
Commits: 50945a62 (the fix, docs, tests) and 0d46e08b (adds the History-cursor part to the new test and moves the import's History ops into a helper, `history_ops`, which clippy's cognitive-complexity limit on `apply_prepared` asked for). The first was
pushed as soon as it compiled, as the round's rules ask; no force-push, so the test addition is a second commit
(squash on merge if one is wanted). No merge of main. The format number (thread on journal.rs:247) is untouched.

## Confirmed first
The new test `a_forced_update_says_the_catalogue_made_the_settings` and `inspect_says_who_made_the_current_settings`
both fail on the pull request head (run with the fix reverted, keeping only the new struct field so it compiles):
forced test at "by(&s) == NoOne, marker Some(false)" after the updateExisting import (it read Person and the sidecar
said edited), inspect test at "a person made them" (inspect still printed the stored flag).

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
Why (2): inspect serialised the stored word (query.rs:516), which is not the answer either: the same two-records
problem, seen from the other side (a person's step after the word).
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
Earlier rounds: the previous rounds kept adding cases to who-made-it (lens chosen, sidecar marker, older records);
the common thread is reading provenance from facts that don't carry order. This change makes the ordered record
(History) the answer and leaves the word only for records with no History.
Simpler designs tried on paper: (a) clear the word on every person's change: needs an undoable op to restore it
(a new op or new op field on 70+ call sites, a format change of a new kind) plus three direct History writers (import
preset/recipe, Read Metadata from File) to clear it by hand; (b) compare the settings with the current step's: breaks
when As Shot numbers or other resolution changes the settings without a step. Both rejected.

## Neighbour list
- `Photo::settings_by` callers: catalogue import keep/count (lightroom_catalog.rs:1860) covered, tested; sidecar
  lc:edited (sidecar.rs:1371) covered, tested; Clear History `nobodys` (develop.rs:2212) covered (the forced update
  also sets the photo's word, so an emptied History still reads nobody's); Duplicate (convert.rs:1397) covered by the
  rule; packet on import look (lightroom_catalog.rs:2248) covered by the rule; `edited_here` (model.rs) same rule.
- photo.inspect (query.rs:516) changed; MCP/CLI/control channel use the same command. develop.get not affected (no
  provenance).
- History: PushHistory/SetHistory/trim (catalog lib.rs) not affected (the field rides along); Go to History Step
  (develop.rs:2275) covered via the cursor, tested; History panel (ui-egui history.rs) shows the step's label
  "Lightroom catalog", not affected otherwise; the first-edit Import step (lib.rs:3258, lens_choice.rs:85) not affected,
  History isn't empty there.
- Journal/format: HistoryStep is in snapshots and in PushHistory/SetHistory ops; the field is left out when false and
  listed under format 37 (journal.rs, docs/catalog-persistence.md). An older build drops it and reads the step as the
  person's: the conservative side (it keeps and counts, as for any record it wrote).
- Undo/redo: import batch's SetHistory/SetHistoryCursor inverses, tested; repeated rows of one photo in one import
  compose (the step on top takes the later row's settings); virtual copies clear History as before (not affected).
- Every HistoryStep literal in the repository (catalog, engine, ui-egui incl. tests and examples) gained
  `by_no_one: false`; text search over the whole tree, no cfg(windows/macos/wasm32) users of the struct literal.
- CPU/GPU/web worker: no render change; wasm check: see Checks.

## Tests
- lightroom_catalog::tests::a_forced_update_says_the_catalogue_made_the_settings: manual edit (Person, sidecar
  lc:edited True) -> forced update (catalogue's settings, preservedExistingEdits 0, person's "Exposure" step still in
  History, NoOne, sidecar False) -> default re-import (newer catalogue settings follow, 0 kept, NoOne) -> a later edit
  is the person's -> undo back past the forced update (person's 1.0, Person) -> default re-import keeps it, counted 1
  -> forced again, Go to History Step to the person's step (Person) and back to the catalogue's (NoOne).
- lightroom_catalog::tests::inspect_says_who_made_the_current_settings: inspect true before, absent after a manual
  edit while the stored word stays true.
- Fail without the fix: both (reverted run above). Half-right versions tried: rule reading only the latest step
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
