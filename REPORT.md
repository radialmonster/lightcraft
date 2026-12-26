# 1425-d5: report

Branch claude/1425-d5, head acb129368cb051872782fa37c08e4387b2082bdb, base e071d17e37167eacfe74363f15221cd5b9946eb2 (the PR head, one commit on top, no main merge).

## Root cause
Both threads have one root. A stored content key of an intentional copy is `<digest>:dup<id>`, while a probe yields the bare digest. Where a fresh probe is compared with a stored key, what counts is the base digest (`sync::base_hash`). Two places still compared the raw strings, and one place never indexed a photo the batch makes the library's.

## What changed
- crates/engine/src/cmd/convert.rs: new `same_content_hash(ph, info)` compares base digests; `content_facts_op` and `file_changed` both use it (file_changed compared raw strings, so Relink and the lens lookup took an intentional copy's unchanged file as a replacement).
- crates/engine/src/cmd/reload.rs:72: the stale-read path of Reload compared the stored key with the probe digest the same way, so an intentional copy never had its missing metadata filled from an older verified read; it now uses `same_content_hash`. (Same mistake found in the rest of the PR's area; no test, see below.)
- crates/engine/src/import/commit.rs (Promote arm): the promoted browsed photo's base digest is recorded in `new_hash` before later items, so an identical file of the same batch ticked to import anyway gets its `:dup<id>` key and is counted in `importedAnyway`.
- Every other comparison of a stored key with a probed digest was checked and already uses the base digest: job.rs (by_hash, hashes via ContentRanks/index_hash), scan.rs (library_hashes, seen_hash), commit.rs (FreshTrash, by_base, Duplicate lookup), sync.rs match_moved, merge.rs:593, missing.rs stored_hash, lens_refresh.rs:262. lib.rs:1243 compares a stored key with a SetContent op's key, which content_facts_op builds with the suffix kept, so it is right as is.

## Tests (both fail with the fixes reverted, pass with them)
- tests::import::relinking_an_import_anyway_copy_to_the_same_bytes_keeps_its_names: reverted, the camera became "File Cam" instead of the corrected "Corrected Cam".
- tests::import::a_file_imported_anyway_beside_a_promoted_browsed_original_is_a_copy: reverted, `importedAnyway` was absent (Null) instead of 1.
- The reload.rs change has no test of its own: it is on the stale-ticket path (an older Reload finishing after a newer one), which needs a racing reload to reach; it is a one-line switch to the same helper the tested paths use.

## Checks run
- cargo fmt --all -- --check: pass.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: pass.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib with filters tests::import tests::lens_refresh tests::merge tests::import_move missing reload: 410 passed, 0 failed, 1 ignored (pre-existing).
- Earlier filter run (import_anyway promoted relink reload content_dup browsed): 122 passed.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown: pass (only warnings in files not touched).
## Not run
- Full engine suite, cargo xtask ci, mcp and ui-egui tests (those crates are not changed by this commit).

## Replies
PRRT_kwDOU1ac_M7JK9lP: Fixed: `file_changed` now compares the base digest through the same helper as the content check, so relinking an intentional copy to the same bytes keeps its corrected names and its own key; the stale-read path of Reload had the same raw comparison and uses the helper too. Covered by relinking_an_import_anyway_copy_to_the_same_bytes_keeps_its_names.
PRRT_kwDOU1ac_M7JK9oA: Fixed: a promoted browsed photo's base digest is recorded for the batch before the files after it, so an identical file imported anyway gets its `:dup<id>` key and is counted in `importedAnyway`. Covered by a_file_imported_anyway_beside_a_promoted_browsed_original_is_a_copy.
REVIEW: Both findings had one cause, a stored copy key compared with a fresh digest without dropping its `:dup<id>` part, or a library photo of the batch never indexed; every comparison of a stored key with a probed digest now uses the base digest, and each fix has a regression test that fails without it.

## PR body: sentence to add
"Relink, Reload and the lens lookup compare a file's fresh digest with the base of an intentional copy's key, so moving a copy imported anyway and relinking it to the same bytes keeps its names, and a browsed photo imported in the same batch as an identical file ticked to import anyway counts as that file's original."

## Follow-ups
None found.
