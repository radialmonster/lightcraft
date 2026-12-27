Reviewed: 731c0abe26aa80de59a8a7a6574ab1d259d5eb6b
Verdict: CLEAN

Review of PR #5593 at claude/5593-d5 against merge base ee3ec8a06 (upstream main). Newest commits read most closely: 365ded319 (reload only its own edit copy) and 731c0abe2 (folder compared on disk; `changed` toast).

Neighbour list (mine, made before reading the author's report): reuse of a copy handed to the editor (prove_match / Proof::Copy); automatic Reload from Disk of a stale match (to_reload); restore and relink of a trashed copy whose file is gone; render placement (held/taken/same_place, export collision numbering, create-new publish); import staleContent / onDeleted skip (scan, commit, fresh replacement); virtual-copy families and file_owner; undo merge and failure paths (left_changed, with_warnings); warnings in result vs error text for multi-photo runs; toast text and dedup in ui-egui files.rs; command spec text (MCP/CLI); demo photo `dir` param (relative paths); Windows path forms (slashes, case, `..` resolved by Win32 before the file system), macOS/Linux links, folders whose identity can't be read, offline volumes; wasm build. The author's list covers the same paths except the folder-gone and Windows notes below, which turn out safe.

Overwrite check (the brief's main question): no path found where a person's edit or original is overwritten. The render is placed only at a free name (create-new publish, held paths and existing files avoided), so an editor-changed edit copy keeps its bytes and the render goes to `-Edit-2`. Only a Proof::Copy is handed to the editor, and that requires same bytes as the render plus name and folder proof; 731c0abe2 makes the folder proof stricter, never looser. Reload from Disk only rereads a file into the record. On Windows Win32 collapses `..` by spelling before the file system sees it, so the on-disk compare agrees with what the OS opens there too.

Findings: none that block.

Nits
1. crates/engine/src/cmd/convert.rs:217 — no test pins the name half of the new reload rule. I replaced `!is_edit_copy_name(&name, &dir, &file)` with a folder-only check and all 29 `external_edit` tests still pass: the unrelated test (tests/xmp.rs, external_edit_never_reloads_an_unrelated_photo_behind_a_stale_hash) only covers another folder. Scenario a test would catch: `beach-final.tif` in the original's folder once held the render's bytes and was then changed; a folder-only rule would reload it and fold that into Edit In's undo step. Fix: add a same-folder, other-name case to that test.
2. crates/engine/src/cmd/convert.rs:1084 — a trashed copy whose file is gone and whose record spells its folder through a `..` segment of a folder that no longer exists (`edit/gone/../x-Edit.tif`) is no longer recognized (identity unreadable), so Edit In fails with the "Recently Deleted has a photo with the same content" error instead of restoring it. This fails safely and says what to do; rare.
3. crates/ui-egui/src/menus/files.rs:343 — dedup is now by path alone, so when one Edit In run warns about one file with two reasons, only the first shows. Both texts say it was left as it was.

Reply lines: both are true as written (folder compared as written or on disk, for reuse and reload alike; schema lists unreadable | trashed | changed). PR body additions match the diff.

Out-of-scope follow-ups: none new.

Checks run (RUST_TEST_THREADS=2): cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); engine lib tests filtered external_edit / edit_copy / edit_in (30 pass); ui-egui lib tests filtered edit_in_ (10 pass, includes the new toast test). Revert runs: the 731c0abe2 folder rule set back to `lexical` fails external_edit_compares_a_folder_reached_through_a_link_on_disk; disabling the 365ded319 branch fails external_edit_never_reloads_an_unrelated_photo_behind_a_stale_hash. Diff has no CRLF, no scratch files, no other vendors' names.
Not run: the UI toast test with its fix reverted (the author's run only), clippy for ui-egui, cargo xtask wasm, full engine and ui-egui suites, cargo xtask ci, Windows and macOS.
