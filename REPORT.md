# 5593-d5

Branch claude/5593-d5, head 731c0abe26, base 365ded319a (fork fix/issue-4252, PR head). One commit, no merge of main.

## PRRT_kwDOU1ac_M7JK9Vk (P2, folder identity) - valid
Root cause: is_edit_copy_name (crates/engine/src/cmd/convert.rs:1078) accepted a copy's folder when `lexical(parent) == lexical(dir)`, collapsing `..` by spelling. With `edit/via -> archive/child`, `edit/via/../beach-Edit.tif` is in `archive`, yet read as `edit`. The same function gates both reuse (prove_match, Proof::Copy, handed to the editor) and the automatic Reload from Disk of a stale record (edit_copy_inner, line 774), so both were reachable.
Fix: the folder counts only when its path equals `dir` as written or is the same folder on disk (is_same_file: file identity, else resolved paths). An ordinary `sub/..` still matches because the OS resolves it; a folder whose identity can't be read is not this one (no reuse, no reload: a `changed` warning instead).
Rest of the PR checked for the same mistake: `lexical` is still used only by same_place (convert.rs:1011), which decides which paths the new render must avoid. A false match there only gives the render another free name, never reuses or changes a record, so it was left as is.

## PRRT_kwDOU1ac_M7JK9XD (P3, `changed` message) - valid
Root cause: edit_in_inner (crates/ui-egui/src/menus/files.rs:340) kept only "trashed or not", so a `changed` warning showed "could not be read again".
Fix: the reason string is kept through the toast; `changed` reads "<name> changed on disk; it was left as it was". Warnings are deduplicated by path (one note per file). The command's result schema in photo.editExternal's spec now lists `reason: unreadable | trashed | changed` and says what each means. No other doc lists the reasons.

## Tests (each run with its fix reverted)
- engine tests::xmp::external_edit_compares_a_folder_reached_through_a_link_on_disk (unix): linked folder with the render's bytes (never reused, record and file untouched, Edit In fails as for any unrelated photo), linked folder with a stale hash (render added, record untouched, `changed` warning), ordinary folder `via/..` (copy still reused). Fix reverted: fails at the linked case, the archive copy is reused and handed to the editor.
- ui-egui tests::masking::edit_in_says_an_unrelated_photo_that_changed_on_disk_was_left_as_it_was. Fix reverted: fails, the toast says "...changed on disk and could not be read again...".

## Checks
Run: cargo fmt --check (ok); engine lib tests filtered external_edit / edit_copy / edit_in / same_place / relocate / an_edit_copy_is_told / commands_that_move_files_or_undo_wait_for_a_trash_job (all pass, RUST_TEST_THREADS=2); ui-egui lib tests filtered edit_in_ (10 pass); clippy -D warnings --lib --tests for lightcraft-engine and lightcraft-ui-egui (engine clean; ui-egui only the 20 known drop_non_drop errors in test files from main); cargo xtask wasm (ok).
Not run: full engine and ui-egui suites, cargo xtask ci.

## Replies
PRRT_kwDOU1ac_M7JK9Vk: Fixed: a copy's folder now counts as the original's only when it is the same folder on disk (or the same path as written), so `edit/via/..` through a linked folder is no longer `edit`, for reuse and for the automatic reload alike. A new test covers a linked folder (reuse and stale cases) beside an ordinary `..`, which still works.
PRRT_kwDOU1ac_M7JK9XD: Fixed: the toast keeps each warning's reason, and `changed` now reads "<name> changed on disk; it was left as it was"; the command's result schema lists `unreadable | trashed | changed` with what each means. A UI test covers it.
REVIEW: Both findings fixed in one commit with a test each that fails without its fix; the only other spelling-based folder comparison (choosing a free name for the render) can only pick another name, so it stays.

## PR body
Add: "A copy's folder written with `..` counts as the original's folder only when it is that folder on disk, so a copy reached through a linked folder elsewhere is never reused or reloaded."
Add: "A photo in another folder that changed on disk is left as it was with a `changed` warning, which the app shows as \"<name> changed on disk; it was left as it was\"."
If the body lists the warning reasons as `unreadable` and `trashed`, change that to `unreadable`, `trashed` and `changed`.

## Follow-ups
None found.
