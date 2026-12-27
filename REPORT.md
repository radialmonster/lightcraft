Reviewed: aa5736c2c1b03e4d65ba7d37065338e27327bdd0
Verdict: CLEAN

Pull request #5593 (Edit In), FINISH NOW scope: only commit aa5736c2c since the d9 review (head 296c8f153), which answers d9 finding 1.

Neighbour list (direct callers of the changed lines)
- edit_copy_records (convert.rs:708) is called only by edit_external (convert.rs:665) and its unit test (convert.rs:1556). Its records feed own_copy (convert.rs:744), which drops entries whose owner is None, and the held-name set used to number the render.
- Browsed (Local) records now enter the list: their names are held, their owner is filtered to None (convert.rs:730), so a browsed record is never opened or restored. This now matches import's by_path index, which includes Local records.
- A browsed and a library record cannot share one path: library.browse goes through import's path index (browse.rs:48), so the dedup-by-path at convert.rs:727 cannot drop a library copy behind a Local one.
- A virtual copy whose owner is a Local master: owner filtered to None, same rule. No other caller; no cfg(windows/macos/wasm) uses (plain search).

Findings
None.

Root cause
Import matches a render to any record at its path, Local ones included, while Edit In's held-name list was a hand-kept subset that left Local records out. The commit drops the subset filter, so the list and import's path index use the same set of records, and keeps Local records out only as candidates to open. That removes the cause d9 named (two predicates out of step) rather than adding a special case; the d9 probe scenario now ends with the render at beach-Edit-2.tif and the browsed record unchanged and still local.

Regression pass (this commit)
- Browsed record, file gone, at an Edit In name beside the original: before, the render took its name and import promoted the record with its own edits; now the render is numbered and the record is left as it was. Intended (d9 finding 1).
- Browsed record whose file exists at an Edit In name: before and after the render cannot take an existing file's name; it is now also never a candidate copy. No visible difference in ordinary use.
- Library, trashed, virtual records: unchanged.

Notes
- The test covers the held name but not the owner filter: a half-right fix that drops `!p.local` but keeps the browsed record as owner would still pass it (the browsed file is gone, so its bytes never match). Only reachable when a browsed file holds the render's exact bytes; nit.
- d9 nit on counting commits vs undo entries for the merge still stands (not blocking).

Checks run (head aa5736c2c, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings, rustc 1.101.0 (after rustup update stable): clean.
- cargo test -p lightcraft-engine --lib -- external_edit edit_copy: 21 passed, 0 failed.
- Revert run: convert.rs set back to 296c8f153 with the new test kept: external_edit_holds_the_names_of_records_in_the_originals_folder_only fails on the 'browsed' case (render at beach-Edit.tif, want beach-Edit-2.tif). Restored afterwards.
- No CRLF in the diff; no scratch files.
Not run: wasm32 check, full engine suite, ui-egui/CLI end-to-end tests, the app, Windows and macOS builds.
