Reviewed: 0d46e08b251572579f9889e3e04eea9e8aaee54e
Verdict: NOT CLEAN

review-6885-w5: only 50945a62 + 0d46e08b (on 79b8db65), against the maintainer's notes J8AzN (forced update) and J8AzI (inspect).

## Root cause
"Who made the current settings" was answered by "has History any step at all", so a forced catalogue update on top of a person's History still read as the person's. Making History's current step carry its maker (HistoryStep.by_no_one, read at the cursor) removes that cause in one place, and every caller (import keep/count, sidecar lc:edited, Clear History, Duplicate, inspect) now follows it; Go to History Step and undo answer correctly, which a word beside History could not. The rule is right; the blocking problem is how the new step is written to the library (finding 1), plus where it is stamped (finding 2).

## Neighbour list (mine)
settings_by callers (lightroom_catalog.rs:1860 keep/count, sidecar.rs:1371, develop.rs:2212 Clear History, convert.rs:1397 Duplicate, model.rs:881 edited_here), photo.inspect, Go to History Step / previous / next, PushHistory after the cursor, repeated rows (library_row_start / planned), virtual copies (History cleared, lightroom_catalog.rs:1885), presets and Import adjustments steps on import (commit.rs:1218/1239, Person as before), sync/paste/reset (PushHistory, Person), Read Metadata from File (sidecar_op step, Person), sidecar read on import (sidecar.rs:703), older records (word true + person's History = Person as before; older build drops by_no_one = Person, conservative), undo (SetHistory/SetHistoryCursor/Remove+AddPhoto inverses), trim (200), journal size. All behave as the author says except the two findings.

## Findings
1. A forced update now writes every edited photo's whole History into the log, often twice. lightroom_catalog.rs:2126 (history_ops -> Op::SetHistory with the full list) and lightroom_catalog.rs:2105-2112 (word flip now also on photos with History, done as RemovePhoto + AddPhoto of the whole record). Measured: one History step serializes to ~2.7 KB (Op::SetHistory of 20 default-ish steps = 53 KB; Op::SetDevelop = 2.7 KB). Scenario: an existing library (records written before this change have the word false), 10,000 photos a person edited with ~10 steps each; File > import the catalogue with Update existing. Before: ~3-4 KB of ops per photo (~35 MB batch). Now: SetHistory ~27 KB + AddPhoto ~28 KB per photo, ~550 MB built as one JSON string in memory and appended as one log record, then a forced compaction (log_cap 256 MiB); every later forced update repeats the SetHistory part. Ordinary use, clearly worse than main in time, disk and peak memory (worse still on the web build). Fix at the cause: add the step with Op::PushHistory (one step per photo; the catalog op already truncates at the cursor, trims to HISTORY_LIMIT and has its own undo inverse), and stack a new step rather than rewrite the top one (or skip when the top step already holds equal settings). Don't flip the stored word on a photo that has History (History answers there); for Clear History of nobody's settings keep one by_no_one "Cleared History" step instead of emptying History, so the word is never needed and no Remove/AddPhoto is written for these photos.
2. The catalogue's step is stamped even when the import put nothing of the catalogue's on the photo. lightroom_catalog.rs:2077 calls no_one_made_catalog_settings for every !keep_develop row, and :2230-2234 now pushes a by_no_one step over the person's History. Scenario: Update existing with a catalogue row whose settings text fails to map (warning "image N settings: ...", :2064) or that has no develop row and no cached packet: p.develop is still the person's edit, but a "Lightroom catalog" step marked nobody's goes on top; the sidecar then says lc:edited False and the next default import overwrites the person's settings without counting them (the steps below stay, so Go to History Step can recover). Fix: record whether this row actually gave the photo the catalogue's settings (mapped Ok, packet merged develop, or untouched reset) and call no_one_made_catalog_settings only then.

## Notes
- The step label "Lightroom catalog" names another vendor; it matches the existing SetDevelop label on main, so not new prose.
- Reply texts: J8AzI reply is true of the code. J8AzN reply is true of behaviour, but the patch also changes what goes into the log (finding 1), which the reply does not mention.
- The forced-update test asserts relations and fails without the fix per the author; I did not re-run it reverted.

## New issues
None outside the two findings (both are in code this PR adds).

## Checks
Ran: cargo fmt --all --check (clean); lightcraft-engine lib tests filtered forced_update, inspect_says, settings_by, history, sidecar at RUST_TEST_THREADS=2: 304 passed; a serialization-size probe (scratch test, removed). cargo +stable clippy (rustc 1.101.0) -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: clean (only a cargo manifest-field warning).
Not run: ui-egui/lightcraft clippy (only HistoryStep literals changed there), full suites, the reverted-test run, wasm check, xtask ci.
