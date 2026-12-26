Reviewed: acb129368cb051872782fa37c08e4387b2082bdb
Verdict: CLEAN

Review of pull request #1425 at claude/1425-d5 (head acb1293), against its merge base 9ee3746 with upstream main. Most care went to the newest commit, acb1293, which answers threads PRRT_kwDOU1ac_M7JK9lP and PRRT_kwDOU1ac_M7JK9oA.

Neighbour list (made before reading the author's report)
- Every comparison of a stored content key (which may be `<digest>:dup<id>`) with a fresh probe digest: convert.rs content_facts_op, file_changed (callers: missing.rs relink `confirmed`, convert.rs reload_ops lens lookup), reload.rs stale-ticket path, sync.rs match_moved, merge.rs:593, lens_refresh.rs:262 (stored_hash), catalog index.rs:507, import scan.rs library_hashes/seen_hash, job.rs by_hash/ContentRanks, commit.rs FreshTrash/by_base/Duplicate lookup, lib.rs:1243 (SetContent op key), lightroom_catalog.rs:1715, ui-egui import/scan.rs ProbeMark, web store/backup (storage key = bytes hash).
- Promote paths in the commit: unchanged browsed file (Promote(id, None), pushed before every probed file) and a browsed file replaced since (Promote(id, Some(fresh)), placed in probe order); batch order (copy listed before or after the original); a promoted browsed Duplicate with its own `:dup` key; a later non-ticked file with the same content (Duplicate arm now finds the promoted id through new_hash); the job side (promote_browsed indexing by_hash); the UI's import_anyway_paths/importable (browsed rows can't be ticked).
The author's list covers the same places; nothing with a real scenario is missing.

Findings
None.

Checked and settled
- same_content_hash keeps the old both-None behaviour (equal) for file_changed and content_facts_op; reload.rs guards None first, as before.
- Relink of an intentional copy (and of a photo.duplicate record, which also carries `:dup`) to the same bytes is now `confirmed`: names kept, key kept with its suffix (content_facts_op keeps it). Lens stamps are no longer cleared on every reload of such a copy. No ordinary case changes: bare keys compare as before.
- Promote indexing is order independent in practice: unchanged promotes precede every probed file, and I checked with throwaway tests (not pushed) that a copy listed before its original ([b.png, z.png]) and an original replaced at another size since it was browsed both give one bare key plus one `:dup` key and importedAnyway 1. With a replaced original listed after its copy, the job already makes the original a duplicate of the copy, so no second bare key arises.
- The new new_hash entry only lets the Duplicate arm name the promoted photo for a later same-content file; it changes no Ready item's key except a ticked one.
- Reply lines and the proposed PR body sentence match the code.

Nits
- tests/import.rs a_file_imported_anyway_beside_a_promoted_browsed_original_is_a_copy covers only the unchanged Promote; the replaced-since-browsed Promote(id, Some) goes through the same three lines (my throwaway test of it failed with them reverted), so this is coverage, not a bug.
- The lens-lookup and stale-Reload uses of same_content_hash have no test of their own; they are one-line switches to the tested helper (rule 29 allows reading).

Out-of-scope follow-ups
None.

Checks run
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib, filters tests::import tests::lens_refresh tests::merge tests::import_move missing reload lightroom_catalog: 524 passed, 0 failed, 1 ignored.
- Both new tests pass at the head and fail with their fix reverted (relink: camera "File Cam" instead of "Corrected Cam"; promote: importedAnyway Null instead of 1).
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: pass.
- cargo fmt --all -- --check: pass. No CRLF in the commit; no scratch files; no other vendors' names in new prose.
Not run
- wasm check (wasm32 target not installed here), full engine suite, mcp and ui-egui tests (not touched by the newest commit), cargo xtask ci.
