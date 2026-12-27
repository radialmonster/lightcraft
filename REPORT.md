Reviewed: bf981614d009f46fda9bb9bd80adc6775db61c2f
Verdict: NOT CLEAN

# review-1425-d7 (whole PR #1425 at claude/1425-d7 against merge base 9ee374622e)

## Neighbour list (mine, made before reading the author's)
- Engine scan (review): library_hashes, seen_hash/earlier, browsed twins, ContentRanks.
- ImportJob prepare: by_path, by_hash, import_anyway / same_file_in_library, known/skip set, pending_hashes, promote_browsed, changed browsed files, later batches of one job.
- Prepared::revalidate_add (Lightroom catalog import only; library.import does not call it).
- commit_prepared: Restore/Fresh/Skip of trashed matches, FreshTrash purge, import_content_hash (:dup<id>), new_hash, Duplicate existing index, finish_moves + in_use/source_user, undo of the one op.
- Other users of content_hash: Reload/Sync content_facts_op and file_changed, lib.rs SetContent "replaced" test, missing/relink stored_hash, lens_refresh, merge output reuse, Lightroom catalog duplicates, catalog index (duplicates finder), quick preview content_key (cache key keeps :dup).
- Desktop dialog: importable, checked_by_default, Check All, file-type toggles, Shift-click range, keyboard ticking, import_anyway_paths -> task.rs params, summary counts, badge/tooltip, accessibility tree.
- MCP import helper (importAnyway made absolute), CLI/control channel through library.import, web (no Move).
- Same file under two spellings: a library record vs an import file (covered by the PR), two import files of one batch (not covered: finding 1).
Compared with the author's: the author's list covers the Move bookkeeping well, but has no entry for two files of one import that are the same file. That is finding 1.

## Findings

1. (Medium, data mix-up) An import-anyway file that is the same file as an earlier file of the same import makes a second library record for one file.
   crates/engine/src/import/job.rs:552-583 (import_anyway / same_file_in_library) only compare the file with the library snapshot's records (anyway_records). The files this import has already accepted go into by_path by exact path text only (job.rs:718 area). So a second spelling of a file that this import has already accepted is not caught.
   Probe (unix, run at this head, then removed): a folder with a.png and link.png -> a.png (or paths [a.png, dir/./a.png]), library.import with importAnyway [the second spelling]: report imported [1,2], importedAnyway 1, and the catalog has 2 records whose files canonicalize to a.png. In the desktop review a folder holding a symlink beside its target lists the link as a content duplicate with earlier = the target and no browsed_twin, so is_import_anyway is true and one click ticks it.
   Why it matters: the PR's own rule (specs.rs importAnyway, types.rs import_anyway doc, MCP description) is "a file the library already has, under any spelling of its path, never is" imported anyway. Two records on one file share it: deleting one from disk removes the other's file, and a later Move keeps or removes it according to a record the user did not mean to make. On main the second spelling is always a content duplicate and is skipped, so this is new with the PR.
   Root-cause fix: identify a file by its compare_key for every file the import accepts, not only for the library snapshot. When import_anyway accepts a file (and when any Ready add-in-place file is accepted), add its FileKeys key to the same map that same_file_in_library reads (anyway_keys), and report a later spelling of it as a "path" duplicate of that earlier file. Test: the probe above with relations (one record per real file; the second spelling reported as a path duplicate), for a link and for a ./ spelling, Add mode; and a Move variant (one source removed, never two records for it).
   Related, not probed: the same gap lets a trashed record be relinked by Restore (default onDeleted) to the second spelling F of a source S that is imported anyway and moved in that batch; in_use was worked out at prepare time and does not hold that record, so the Move removes S, the restored photo's file. The job.rs doc (note_sources_in_use: "The library can't gain such a record between here and the commit") is not true for a record the same commit relinks. The fix above (F becomes a path duplicate of S) removes this too.

## Root cause
Newest commit bf98161 (threads PRRT_..JMfnq / JQY8j, Move + Import as new keeps the source of a purged trashed photo): my own cause before reading the author's: the set of records that use a Move source was decided while the batch was prepared, from the library before the commit, and the commit then changes that library (Fresh purges trashed records). bf98161 keeps the record ids found at prepare time and looks each one up after the commit (gone: keeps nothing; still on that file by compare_key: keeps; pointed elsewhere: keeps nothing; can't be looked at: keeps). That removes the cause for records that existed at prepare time. It is not a flag or a special case. The tests fail on the half-right forms the author lists (first record only, existence only, one wording). I could not run a plain revert, because the test asserts the new Vec<PhotoId> type and would not compile against d603. Another path to the fault: a record that gets the source only during the commit (Restore relink, finding 1's related case) is not in the ids. That comes from finding 1's root cause, not from this commit's design.
d603f3e0c (range, tooltip, Local filter): the range now uses one predicate shared with importAnyway (is_import_anyway) instead of the checked_by_default proxy. That is the root fix: the range again ticks Recently Deleted files under "Leave them" and the copy twin. The tooltip reads the matched photo's deleted flag. The Local exclusion is one function (in_library_by_content) for the review, job and commit lookups. Fresh trash matching keeps every trashed record on purpose, as documented. Prepared::revalidate_add still indexes Local records. That matches main and is reached only by the Lightroom catalog import, where importAnyway is always empty; see nit 2.
Earlier wanikhawar P2 (stale digest + symlink): settled at its root by same_file_in_library over all records, by file key, independent of content. But it covers library records only (finding 1).

## Regression pass (results that differ from main)
- Dialog importable(): a non-local content duplicate with no browsed twin is now importable, so it can be ticked by hand. Intended (issue #1401). checked_by_default leaves it unticked for Check All, the file-type toggles and set_trashed. A Shift-click range does not tick it but does untick it (on main it was never ticked). Trashed files and the copy twin are ticked by a range as on main. Path duplicates and browsed (Local) content duplicates are unchanged. Copy mode with a browsed file is unchanged.
- type_checked / selected_paths / restored_count / example_under: they now see hand-ticked content duplicates. Only selected_paths and type_checked change, and that is intended.
- Engine by_hash / library_hashes / commit index: keyed by base digest, ranked live > trashed, then original > :dup copy. On main the key was the exact stored hash (a :dup record never matched; the last or first record won). A file whose only match is a Duplicate's :dup record is now a content duplicate. That is intended (a copy imported anyway must make a re-import a duplicate).
- by_hash insert -> or_insert for Ready files (job.rs:869, 920): this differs only when the key exists (import anyway, Local import). The library's id is kept instead of None. Intended.
- promote_browsed and the scan skip a browsed record's own :dup hash. On main such a hash never matched anything. No visible change.
- Fresh: purges every trashed record with the base content (Vec) instead of one per exact hash. Intended and documented (specs, types, MCP).
- commit new_hash: first wins instead of last, and Restore items are added. Only differs with import anyway. Intended.
- content_facts_op keeps a :dup suffix through Reload/Sync. On main a Reload of a Duplicate replaced "h:dupN" with "h" and collapsed it into the original. That fixes a latent bug, and lib.rs:1243 then sees the same hash as "not replaced", which is right.
- reload.rs metadata targets, file_changed, merge reuse: they now match on the base digest, so a :dup record is the same content. Intended.
- Lightroom catalog duplicate records get "<base>:dup<own id>" instead of the matched photo's exact hash. Intended (own identity).
- revalidate_add skips the content check for importAnyway files. It is not reached with importAnyway (LR import only).
- finish_moves: a source with a record that still uses it under another spelling now stays (reported in kept). On main it was removed. Intended.
- MCP import helper: importAnyway passed through as absolute paths. New, intended.
No unintended difference found other than finding 1.

## Nits
1. crates/engine/src/import/commit.rs:769-786 (source_user) runs on the UI thread in the desktop app (task.rs commit_batch -> commit_prepared -> finish_moves). Through FileKeys it lists the whole source folder and each record's folder (read_dir) just to compare two paths. This runs only for sources in in_use (rare), and finish_moves already does disk work there on main. Still, plain compare_key (two canonicalize calls) would do less on a slow share than listing a card folder.
2. Commit d603 says "one filter for all the content duplicate lookups", but Prepared::revalidate_add (job.rs:229-240) still indexes Local records (as main does; LR import only).
3. body.rs match_line: "Same file as {path} earlier in this import" names the content as the same file. It is a file with the same content (finding 1 is the case where it really is the same file). "Same content as {path} earlier in this import" would be accurate.

## Out-of-scope follow-ups
- Undo of a Move with "Import as new" restores a purged trashed record whose file the Move removed (commit.rs finish_moves; main does the same for the exact-path case). This is already the author's follow-up 1.

## Checks
Run at bf98161: cargo fmt --all --check (pass). Engine lib tests filtered tests::import tests::merge reload convert, RUST_TEST_THREADS=2: 354 passed (the run included my probe), 1 ignored. ui-egui lib tests dialogs::import, RUST_TEST_THREADS=2: 43 passed. Probe test for finding 1 (unix): it confirmed 2 records for one file, link and ./ forms, and was then removed.
cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -- -D warnings: pass (only cargo patch notes).
Not run: ui-egui clippy, mcp tests, cargo xtask ci / wasm, the full engine and ui-egui suites, Windows/macOS. No revert of bf98161 (does not compile against its tests; the author's half-right runs were not repeated).
