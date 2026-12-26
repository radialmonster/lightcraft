# 5593-d1

Branch claude/5593-d1, head 365ded319a31e58ba034d4ee1b850ae464ad3cd0 = PR head 8c62e630e1 + one commit.

## Finding (P2): Edit In reloads an unrelated catalog entry with a stale hash
Valid. prove_match (crates/engine/src/cmd/convert.rs) returns Proof::Stale for any match whose file differs, before the name/folder test, and the Edit In loop queued every readable, untrashed stale match for photo.reload.
Fix (convert.rs, the `failure` match in the stale loop): a readable stale match is queued for Reload from Disk only when `is_edit_copy_name(&name, &dir, &file)` holds (in the original's folder, named as Edit In names its copy). Any other stale match is still added to staleContent (so the render is added), but its record is left exactly as it was and a warning names it (reason "changed", which the app already shows like the other non-trashed reasons). Doc comments on the loop, push_failure and prove_match updated.
Looked again next to it: the unreadable, trashed and gone branches never reload, so no change there.

Test: tests::xmp::external_edit_never_reloads_an_unrelated_photo_behind_a_stale_hash. A delivery photo in another folder (named beach-Edit.tif) is reloaded to hold the render's hash, then its file is replaced with a different valid 30x6 TIFF while the real edit copy is overwritten at 20x10. Edit In succeeds as one undo step, adds a new copy, leaves the unrelated record (serialized) and file intact, warns about it by id and path, still reloads the real edit copy (20x10), and undo leaves the unrelated record intact. With the convert.rs change reverted it fails: "the unrelated photo is not reloaded".

## Checks
- cargo test -p lightcraft-engine --lib external_edit (RUST_TEST_THREADS=2): 28 passed.
- New test with the fix reverted: fails as above.
- cargo fmt -p lightcraft-engine --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -D warnings: ok.
- cargo xtask wasm: ok.
- Not run: full engine suite, cargo xtask ci, ui-egui tests (ui-egui not changed).

## Threads
PRRT_kwDOU1ac_M7JDhXk: Already handled in 8809a4a: reloads wait until the render is in the library, and external_edit_failing_on_a_later_match_never_reloads_the_stale_copy checks the two-match failure leaves catalog and undo history unchanged; this round also limits reloads to this photo's own edit copy.
PRRT_kwDOU1ac_M7JDhXo: Already handled in 8809a4a: vacant paths are reserved by file name (case and Unicode form ignored) and folder by any spelling, covered for live and Recently Deleted records by external_edit_never_places_a_changed_render_at_a_path_a_record_spells_another_way.
REVIEW: Fixed: Edit In now runs Reload from Disk only on a stale match that passes the edit-copy name and folder test; any other stale match still has its hash excluded so the render is added, but its record stays intact and a warning names it. New test external_edit_never_reloads_an_unrelated_photo_behind_a_stale_hash covers the readable unrelated stale match, including undo.

## PR text
Title and body not available here; if the body says every changed match is reloaded, change it to: "Only this photo's own edit copy (in its folder, with its edit-copy name) is reloaded; another photo whose stored hash went stale is left as it was, with a warning."

## Follow-ups
None found.
