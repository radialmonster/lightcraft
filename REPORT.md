# 6885-w6: forced catalog update, one History step per photo; only rows that gave settings

Branch claude/6885-w6, head 549f0f662, base 0d46e08b251572579f9889e3e04eea9e8aaee54e (claude/6885-w5) + one commit.
No merge of main; format number untouched.

## Root cause
Finding 1 (log size): w5 stored the catalogue's step by rewriting state wholesale: history_ops wrote Op::SetHistory of
the full History, and the word flip (settings_by_no_one) went through RemovePhoto + AddPhoto of the whole record, now
also on photos with History. Why: the step was built on the staged Photo and then diffed into "replace History" ops,
instead of being expressed as the one change it is. The catalog already has that op: Op::PushHistory (truncates at the
cursor, trims to the limit, has its own undo inverse). And the word is not needed on a photo with History (History's
current step answers), so the record rewrite was needed only because the word was set where it says nothing.
Finding 2 (stamp without settings): no_one_made_catalog_settings ran for every !keep_develop row; "the row wasn't kept"
was taken for "the row gave the catalogue's settings". Rows whose settings text fails to map, or that have none, give
nothing, yet stamped the person's settings nobody's.
Other symptoms of the same causes: a default re-import over a forced photo rewrote History again each time (now one
step, or none when equal); a forced row giving nothing over a History-less record with a hand-chosen lens (Person) or
an older record (Unknown) set the word and made it NoOne (now left as it was).
Fix: no_one_made_catalog_settings returns the step to push (and mirrors PushHistory on the staged photo so later rows of
the same photo compose); the caller emits Op::PushHistory. The word is set only when History is empty (as before w5),
so no Remove/AddPhoto for photos with History. A `gave_settings` flag (new record, untouched reset, mapped settings Ok,
packet merge that changed develop) gates it. Clear History of nobody's settings over a History keeps its one
"Cleared History" step with by_no_one set, so the word is never needed there; with no History, nothing to clear as before.
Code removed: history_ops and the step-rewrite-on-top branch.

## Neighbour list
- no_one_made_catalog_settings: one caller (apply_prepared), changed. Ops for library photos: PushHistory (changed);
  new records (added.add) carry History in AddPhoto (not affected: virtual copies clear History, new records have none).
- Repeated rows of one photo: staged copy in `planned` keeps the pushed step (StartState doesn't touch History), batch
  applies the pushes in order; covered (equal settings -> no second step). See New issues for one edge.
- Undo/redo: PushHistory inverse (SetHistory + cursor) restores History and cursor; tested with the person at an earlier step.
- Clear History (develop.rs): changed. Go to History Step, settings_by, sidecar lc:edited, inspect, Duplicate: not
  affected (they read settings_by, unchanged).
- Word flip RemovePhoto+AddPhoto: now only for History-less records, as at 79b8db65.
- CPU/GPU/web: no render change; wasm check ran. No signature used under cfg(windows/macos/wasm32) changed (text search:
  the only changed fn is private to lightroom_catalog.rs).

## Tests (lightroom_catalog::tests)
- a_forced_update_logs_one_step_whatever_the_history: log bytes of a forced update over 2 vs 60 steps (5942 vs 5943
  bytes now; w5: 25336 vs 334567), and forcing the same settings again adds no step.
- a_forced_row_without_settings_leaves_the_persons: unreadable text and empty text over a person's edit: settings,
  History, Person, sidecar lc:edited True, then a default import keeps and counts 1.
- undoing_a_forced_update_gives_back_the_persons_history_step: person at an earlier step, forced update drops later
  steps and pushes one; undo gives back History, cursor and settings; Clear History after redo stays nobody's and a
  default import follows the catalogue.
- Reverted to w5 code: the first two fail; the third passes on w5 (it guards the new Clear History rule).
- Half-right versions tried: word set on every forced update (Remove/AddPhoto kept): log test fails (17283 vs 171900);
  gate only on the Err arm (no-settings row still stamped): fails at "none"; Clear History left emptying History: the
  third test fails at "Clear History leaves them nobody's".
- The w5 tests (a_forced_update_says_the_catalogue_made_the_settings, inspect_says_...) pass unchanged.

## Checks
Ran: cargo fmt --all --check; rustup update stable then cargo +stable clippy (rustc 1.101.0) -p lightcraft-engine
-p lightcraft-catalog --all-targets -D warnings: clean; lightcraft-engine lib tests filtered lightroom_catalog,
history, sidecar, inspect: 470 passed (RUST_TEST_THREADS=2); lightcraft-catalog lib tests: 627 passed, 5 ignored;
cargo +stable check --target wasm32-unknown-unknown -p lightcraft-catalog -p lightcraft-engine: ok.
Not run: ui-egui / desktop clippy (no ui file changed in this commit), full suites, cargo xtask ci.

## New issues
- Repeated rows, later row unreadable: two catalogue rows resolving to one library photo, the first with readable
  settings (pushes a catalogue step), the second with settings text that fails to map. library_row_start
  (lightroom_catalog.rs:2306) restarts the second row's develop from the stored person's settings, so the photo ends
  with the person's settings under the first row's catalogue step (reads nobody's). Expected: the person's. Main has
  no step, so not on main in this form; very rare (duplicate rows of one file). Not fixed here: it needs History to
  restart with the develop state (a second mechanism); proposed for the next round if wanted.

## Replies (for the three commits together)
PRRT_kwDOU1ac_M7J8AzN: Fixed: History's current step now says who made the settings. An updateExisting import that
gives a person's photo the catalog's settings pushes one step of the catalog's on top of their History (none when the
current step already is the catalog's with the same settings), so the next default import follows the catalog without
counting a kept edit, the saved sidecar says not edited, and the person's steps stay below to go back to; undoing the
import gives back their History, step and settings. It logs one History step per photo, whatever the History's length.
A row whose settings can't be read, or that has none, leaves the person's settings theirs. Clear History afterwards
keeps them the catalog's. Tested: manual edit -> forced update -> default re-import with the sidecar marker, log size
over a short and a long History, rows without usable settings, undo from an earlier History step.
PRRT_kwDOU1ac_M7J8AzI: Fixed: photo.inspect now reports Photo::settings_by()'s answer instead of the stored flag,
tested before and after a manual edit.

## Pull request text (sentences that change)
Replace the w5 sentence with: "Who made a photo's settings is answered by History's current step; an Update existing
import that gives a person's photo the catalog's settings adds one step of the catalog's on top of their History,
which stays below to go back to, and undoing the import makes the settings theirs again. A row whose settings can't be
read, or that has none, leaves them the person's. photo.inspect reports that answer."
Docs: docs/lightroom-catalog-import.md, after "`updateExisting=true` explicitly replaces them": "the catalog's settings
go on top of the photo's History as one step saying nobody here made them (none when the current step already is the
catalog's with the same settings), with the person's steps below it to go back to; a row whose settings can't be read,
or that has none, leaves the person's settings theirs."
