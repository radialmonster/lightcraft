# 1425-d1 report

Branch claude/1425-d1, head e071d17e37167eacfe74363f15221cd5b9946eb2 (pull request head a5494dfe18695f5b378c23a0c4237468d9114644 plus one commit).

## Finding (P2): stale stored content lets Import Anyway re-add a library file under an alias
Valid. Root cause: ImportJob::same_file_in_library (crates/engine/src/import/job.rs) looked for the library record whose file the ticked path is only among the records stored under the file's new content hash. A record whose file was replaced outside the app keeps its old hash, so it was never compared, and a `./` or link spelling of its file was added again as a new photo.
Change: the check no longer uses content at all. With Import Anyway entries, the job keeps every non-browsed library record's path (as before, records in Recently Deleted are left out of a fresh import), and the first time a ticked file is reached it keys them once with the existing FileKeys helper (one look per folder, the same helper the Move ownership check uses), then compares the ticked file's key. The files_by_content index and the hash argument are gone. Runs on the import's own thread, as before.
Test: import_anyway_never_takes_a_library_file_under_another_spelling (crates/engine/src/tests/import.rs) now also covers X and Y imported with different bytes, X replaced with Y's bytes, X ticked through `./` and (Unix) through a file link, for Add and Move; it asserts a path duplicate naming X, no new record, X's file and sidecar kept. With the job.rs change reverted it fails (add, `./`, replaced: imported 1, importedAnyway 1).
Looked again next to it: the commit side uses the prepared anyway set only, so nothing else decides this from the stored hash.

## Checks
Ran: cargo fmt --check (engine) ok; cargo clippy -p lightcraft-engine --lib --tests -D warnings ok; cargo test -p lightcraft-engine --lib tests::import (258 passed, 1 ignored) and the import_anyway / move alias filters (14 passed), RUST_TEST_THREADS=2; the new case reverted fails as above.
Not run: wasm check (the wasm32 target is not installed here; the change uses no new platform code, FileKeys was already used on this path), cargo xtask ci --quick, MCP and ui-egui tests (not touched).

## Threads
The open threads in the data (PRRT_kwDOU1ac_M7JDg-e, -g, -i, -k) are from the earlier head 3b868871d and were handled by commit 954a7bb98 and a5494dfe1; nothing more changed for them in this round.
PRRT_kwDOU1ac_M7JDg-e: Handled earlier: an aliased Import Anyway file is a path duplicate and a Move keeps any source a library record uses; this round also makes the alias check independent of stored content.
PRRT_kwDOU1ac_M7JDg-g: Handled earlier: live content matches are preferred over trashed ones in scan, preparation and commit, covered by a_trashed_original_never_hides_a_live_copy.
PRRT_kwDOU1ac_M7JDg-i: Handled earlier: the MCP import helper takes importAnyway and forwards it with paths resolved like the sources.
PRRT_kwDOU1ac_M7JDg-k: Handled earlier: review cells are Tab stops toggled by Space or Enter, with the tick exposed as the cell's toggled state.
REVIEW: Fixed: whether a ticked file is a library photo's own file is now decided by file identity against every library record, not among records with the new content, so a file replaced with another photo's bytes is reported as a path duplicate naming its own photo; the alias test covers this for Add and Move with `./` and a link.

## Pull request text
Title and body stay correct (the body's promise that a file the library already has under any spelling is never imported anyway now also holds for stale records).

## Follow-ups
None found.
