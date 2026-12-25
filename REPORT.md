# #6896: Smart Previews folder chosen again by another name

Branch: claude/6896-smart-folder, head 8fd61a26b2bb695eb0ab3a881f591017aa5f5942
Base: upstream/main cc97511474b2742570d03a103ac6f4d0ab9737e9
Recheck: still on main. Open PR #6895 (write lock busy, #6816) touches the same command but not this question.

## Root cause
library.smartPreviewsLocation (crates/engine/src/cmd/previews.rs, smart_location) decided "same folder" with
`new_dir == current` and "default folder" with `d != default`: plain path comparisons. The folder in use under
another name (link, letter case, `..`, junction, bind or second mount) went to smart::migrate, which treats a complete
preview at the destination as "already moved" and removes the source. That preview was the source. With Move every
complete preview was deleted and counted as moved. With Discard the folder that stays in use was emptied. The deeper
cause is that migrate itself never asked whether a destination file is the source file. That is also why a new folder
whose shard is a link to a shard in use lost its previews even when the two folders differ.
Reached from Settings > Performance > Smart previews (Choose Folder…, Use Library Folder), automation/MCP and the CLI
command runner. Not on web: the command is not built for wasm32.

## What changed
- New crates/preview/src/folder.rs, `lightcraft_preview::folder`:
  - same_file: device and inode on Unix, else the resolved path.
  - same_folder: same_file, then for two existing folders a probe file made in one and looked for in the other.
    That catches a second mount of the same share.
  - within: each resolved ancestor compared by same_file, at most 256 levels.
- smart_location:
  - A folder that is the library's own folder by identity counts as the default (custom off).
  - The folder in use by any name only saves the setting (the new name). Nothing moves; it returns handled 0.
  - A new folder inside the one in use is refused before anything is created.
  - Reverse case: the folder in use inside the new one is allowed. Moved previews land at other paths, and the
    old folder is then an ordinary subfolder that files() does not read unless its name is a two-hex shard name.
    A preview that is then its own destination is covered by the next point.
- smart::migrate, the safety net whatever the caller checked:
  - it does nothing between a folder and itself;
  - it never removes a preview that is its own destination: Move counts it as moved, Discard keeps it, because it
    is the new folder's too.
- Command help text and a docs/whats-new.md entry.

## How it fits with claude/903-r2
903-r2 has private copies of the same three functions in crates/preview/src/disk.rs (same_node, same_folder, within)
for the thumbnail cache. They have the same semantics as these, and same_node is called same_file here. This branch
puts them in a separate public module of the same crate. lightcraft-preview is the lowest crate that both users
already depend on, because engine depends on preview. catalog would need a sideways L3 dependency.
When both are merged, 903-r2's disk.rs can drop its copies and `use crate::folder::{same_folder, within}`. The one
conflict to expect is the `pub mod` line in crates/preview/src/lib.rs.

crate::library::same_dir (library.rs:666) is not enough on its own. It compares the results of canonicalize, so:
- it misses bind mounts and second mounts;
- it can miss letter case on macOS, where realpath keeps the case as typed;
- it falls back to a plain path comparison when canonicalize fails;
- it can't answer "inside".

## Tests (crates/engine/src/tests/import.rs; preview unit tests in folder.rs)
Each test checks that every preview survives byte for byte, nothing is counted as handled, and the saved setting
(custom/path, reopened from disk in one case) is right.
- smart_previews_folder_chosen_again_by_another_name_keeps_its_previews, all platforms: a `..` spelling of the
  library folder and of a chosen folder, each with Move, Discard and Leave.
- smart_previews_reached_through_a_link_are_never_removed, Unix:
  - a link to the library and a link to a chosen folder, each with Move, Discard and Leave;
  - a new folder whose shards link to the shards in use, with Discard and Move.
- smart_previews_folder_inside_the_one_in_use_is_refused: the inside case is refused and nothing is created; the
  reverse case moves both previews up intact.
- Without the fix: I reverted smart.rs and previews.rs and kept the tests. All three new engine tests failed, and
  previews were deleted. Restoring only the command fix and removing migrate's per-file guard, the linked-shard test
  still failed, so the safety net is tested on its own.

## Checks
Ran and passed:
- cargo fmt
- cargo clippy -p lightcraft-preview -p lightcraft-engine --all-targets -D warnings
- full lib tests of lightcraft-engine (4076 passed) and lightcraft-preview (44 passed)
- xtask layers, roots, assets, parity
- xtask wasm, after installing the wasm32 target

Did not pass or did not run:
- cargo xtask ci --quick stopped at clippy, in ui-egui test files this branch does not touch: point_color_controls_tests.rs:271,
  history_sdk_action_tests.rs:375, date_picker/interaction_tests.rs:524, icon_button_tests.rs:191 (`drop(draw)` of a closure).
  So the quick run's own test step did not run. ui-egui, mcp and cli tests were not run, and neither were the Windows
  and macOS legs (letter case and junctions are covered there only by reasoning).

## Follow-ups (not changed)
- crates/engine/src/import/job.rs:681 and import/commit.rs:262 (import backup folder):
  - Both compare with compare_key, which resolves the path but has no inode check, so a bind mount or second mount
    of the destination passes as a separate backup folder.
  - Scenario: a Move import with the backup set to a bind mount of the destination. backup_copy finds the placed
    file itself "identical", the backup is reported as made, and finish (import_move.rs:456) removes the original.
  - The main copy survives, but the promised second copy does not exist.
  - Fix: same_file / within from the new module.
- crates/engine/src/cmd/browse.rs:352 (rename_folder_on_disk):
  - case_only is a string test, so on a case-sensitive volume, renaming Foo to an existing empty foo skips the
    "already exists" refusal and replaces it.
  - Only an empty folder can be lost.
- crates/engine/src/cmd/browse.rs:772 (move_folder):
  - the library guard compares canonical paths and misses a bind-mount alias of the library.
  - The move is a plain rename with no copy-and-delete, so the worst case is a wrong relink, not data loss.
- Looked at and found safe:
  - export (identity checks in export/originals.rs);
  - photo move and rename (no-replace renames);
  - import move (exclusive create);
  - relocate (catalog-only);
  - thumbnail and map cache clear (own file names only).
  - Library location: same_dir is only used for the lock hand-over, and nothing is deleted there.

## Draft PR
Title: Smart Previews folder: the folder in use chosen by another name keeps its previews

Body:
Fixes #6896

Choosing the Smart Previews folder that is already in use, by another name (a link to it or to the library, another
letter case, a `..` spelling, a junction, a second mount), deleted its previews. With Move them every complete preview
was deleted and counted as moved, and with Delete them the folder that stays in use was emptied. The command compared
the two folders as paths, and the move step took each preview it found at the destination, which was the preview
itself, as already moved.

- New `lightcraft_preview::folder` (`same_file`, `same_folder`, `within`). It decides by the folder itself: device
  and inode, plus a probe file for a second mount. It lives in the preview crate so the thumbnail cache folder can
  share it.
- `library.smartPreviewsLocation`:
  - the library's own folder by another name is the default;
  - the folder in use by another name only saves the new name, and nothing moves;
  - a folder inside the one in use is refused;
  - choosing a folder that holds the one in use moves the previews up.
- `smart::migrate` does nothing between a folder and itself. It never removes a preview that is its own destination,
  for example a shard of the new folder linked to one in use.

Tests cover a link to the folder, a link to the library, a `..` spelling, Move, Discard and Leave, a linked shard,
and the inside case. Each checks that the previews survive byte for byte and that the saved setting is right. All
fail on main.

Checks:
- Ran: fmt, clippy -D warnings --all-targets for preview and engine, full lib tests of both crates, and xtask layers,
  roots, assets, parity and wasm.
- `cargo xtask ci --quick` stops at clippy in ui-egui test files this change doesn't touch (`drop(draw)` on a
  closure), so its test step did not run.
- Not run: ui-egui, mcp and cli tests, and the Windows and macOS legs.
