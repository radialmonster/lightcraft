# #6896 r2: Smart Previews folder chosen again by another name (smaller fix)

Branch: claude/6896-r2, head b63da2d77b9251f905879fffcfd97bf2f5759cd0
Base: upstream/main 64758ee2af89f1620c67b56e183c1f31a7254114
Recheck: no commit on main since cc9751147 touches previews.rs, smart.rs or the import tests; still open.

Root cause
library.smartPreviewsLocation compared folders as paths (`new_dir == current`, `d != default`). The folder in use
under another name went to smart::migrate, which treats a complete preview at the destination as already moved and
removes the source, which was that same file. Deeper cause: migrate never asked whether a destination is its source,
so a new folder whose shard links to one in use lost previews too. Reached from Settings > Performance > Smart
previews, automation/MCP and the CLI command runner; not on web (command not built for wasm32).

What changed (one commit, 4 files)
- cmd/previews.rs: private same_folder next to smart_location: lightcraft_catalog::safe_file::same_file, then a probe
  file only on Unix when both folders exist and their device numbers differ (second mount). The library's own folder
  by identity is the default (custom off). The folder in use by identity runs check_writable, saves the new name and
  returns handled 0; nothing moves. No refusal of nested folders. Help text updated.
- smart.rs migrate: skips a src that same_file says is its dst, for Move and Discard; not counted.
- docs/whats-new.md entry.
- Dropped from the old branch: the lightcraft_preview::folder module, `within`, the nested-folder refusal and its test.

Tests (crates/engine/src/tests/import.rs)
- smart_previews_folder_chosen_again_by_another_name_keeps_its_previews (all platforms): `..` spelling of the library
  folder and of a chosen folder, Move/Discard/Leave each, setting reopened from disk.
- smart_previews_reached_through_a_link_are_never_removed (Unix): link to the library, link to a chosen folder (each
  Move/Discard/Leave), and a new folder whose shards link to the ones in use (Discard, Move; handled 0).
- smart_previews_folder_nested_with_the_one_in_use_keeps_its_previews: choose the library folder itself, then Use
  Library Folder; then subfolders `sub` and `ab` of the folder in use, and back. Every preview byte for byte.
- Revert with previews.rs and smart.rs from main: the first two fail (previews lost, import.rs:3912); the nested test
  passes, as main loses nothing there (it guards against a refusal coming back).
- Command fix kept, migrate guard reverted: the linked-shard test fails (import.rs:3993), so the guard is tested alone.

PR #6895 (b914fff4e, write lock busy)
git merge-tree of this head and #6895 merges with no conflict. The rename-only path returns before the lock is
taken, so it is not refused while the lock is busy; nothing moves there. The merged tree was not compiled or tested.

Checks (RUST_TEST_THREADS=2)
Ran and passed: cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings; cargo test
-p lightcraft-engine --lib (4087 passed, 12 ignored); cargo xtask layers; cargo xtask wasm after adding the wasm32
target (only older ui-egui warnings).
Not run: xtask ci --quick, roots, assets, parity; ui-egui, mcp, cli tests; Windows and macOS legs (Windows file ids
and letter case only by reading); a real second mount or read-only bind mount (needs privileges).

Follow-ups (from the earlier round, unchanged)
- import/job.rs:681, import/commit.rs:262: backup folder compared by compare_key, no inode check; a bind mount of the
  destination passes as a separate backup and the promised second copy does not exist.
- cmd/browse.rs:352: case_only rename is a string test; on a case-sensitive volume an existing empty folder can be
  replaced.

Draft PR
Title: Smart Previews folder: the folder in use chosen by another name keeps its previews

Body:
Fixes #6896

Choosing the Smart Previews folder already in use by another name (a link to it or to the library, a `..` spelling)
deleted its previews: with Move them every preview was deleted and counted as moved, with Delete them the folder that
stays in use was emptied. The command compared the folders as paths, and the move step took each preview it found at
the destination, which was the preview itself, as already moved.

- `library.smartPreviewsLocation` compares folders by identity (`safe_file::same_file`, plus a probe file only for
  two existing folders on different devices, for a second mount). The folder in use by another name is checked for
  writes and only its new name is saved; nothing moves. The library's own folder by another name is the default.
- `smart::migrate` never removes a preview that is its own destination (a shard of the new folder linked to one in
  use), for Move and Delete alike, and does not count it as moved.
- Nested folders are still accepted as before: choosing the library folder itself and then Use Library Folder, or a
  subfolder of the folder in use, keeps every preview.

Tested: a link to the folder, a link to the library, a `..` spelling, each with Move, Delete and Leave; a linked
shard; the library folder then Use Library Folder; subfolders of the folder in use. Each checks that every preview
survives byte for byte. The link, `..` and linked-shard tests fail on main.

Merges cleanly with #6895 (it touches the same command; this change's rename-only path returns before the write
lock is taken).

Checks: fmt, clippy -D warnings --all-targets for lightcraft-engine, engine lib tests, xtask layers and wasm. Not
run: ui-egui, mcp and cli tests, the Windows and macOS legs.
