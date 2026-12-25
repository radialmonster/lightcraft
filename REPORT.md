Independent review: claude/903-r3 (f5a1bc21a, one commit on cc9751147), "Choose the thumbnail cache folder per library (#903)"

Verdict: NOT CLEAN (two findings; the rest of the change is sound)

Findings, most severe first

1. A chosen folder's own files of the cache's old shape are deleted, moved or pruned (medium)
   crates/preview/src/disk.rs:809 (is_cache_file accepts OLD_EXT "jpg"), used by prune :509, clear :553,
   remove_all, move_all (thumbnails_until) and any().
   Scenario: someone chooses a folder that already holds files in the common content-addressed layout
   <2 hex>/<32 hex>.jpg, for example 01/0123456789abcdef0123456789abcdef.jpg. Discard Preview Cache (clear),
   pruning to the size limit, "Delete them" and "Move them" from that folder all treat that file as a
   thumbnail. Move renames it to .lcthumb in the new folder. On main this shape is only recognised in
   <library>/thumbs, which LightCraft made. Probe: DiskCache::chosen(dir).clear() deleted such a file
   (temporary test, not committed).
   Fix: the old name only exists in a library's own thumbs folder, which is tidied when the library opens.
   A chosen cache never needs_tidying and never writes OLD_EXT, so make a chosen DiskCache (make_dir == false)
   and move_all/remove_all/any on a chosen folder recognise only EXT and their own tmp files. Keep OLD_EXT
   only for the library's default folder.

2. Use Library Folder is refused after choosing a folder that contains the library (medium)
   crates/engine/src/cmd/previews.rs:2178 (the "inside the folder in use" check) together with :2162
   (the library check looks only upward from the new folder).
   Scenario: the library is ~/Pictures/Lib and the person chooses ~/Pictures as the thumbnail folder. That
   is accepted. Use Library Folder then fails with "~/Pictures/Lib/thumbs is inside the thumbnail cache
   folder in use". Choosing any other folder under ~/Pictures fails the same way. The only way back is to
   choose a folder on another branch of the tree first. Probe: open Lib in root/Lib, choose root
   (existing: leave), then reset: Err(BadParams "... is inside the thumbnail cache folder in use").
   Fix: the within() check guards against the new folder being listed as part of the old one. Only shard
   folders (two hex characters) are listed, so a reset to <library>/thumbs can never be listed that way.
   Skip the check for the library default (reset, or same_folder(new, default)). Also refuse choosing a
   folder that contains a library (the reverse of inside_a_library), so this state can't be chosen. The
   reset must still work for prefs.json files edited by hand.

Nits
- crates/ui-egui/src/dialogs/settings/performance.rs:470: a move or delete stopped while the old folder is
  still being listed has total 0. The hint then says "0 thumbnail(s) were left in X" while every thumbnail
  was left. Show the hint without a count when total is 0, or count before listing ends.
- crates/engine/src/cmd/previews.rs:2145: a relative thumbsDir edited into prefs.json by hand is "reported,
  unused" at open. thumbs_location still resolves current.is_dir(), disk::any(current) and a Move/Delete
  `from` against the process's working directory. Treat a relative current as not there.
- crates/preview/src/folder.rs:40: same_folder is only an alias of same_file. inside_a_library
  (previews.rs:2016) repeats folder::resolved. Both can be folded.
- "(library default)" is not passed through tr. This copies the smart previews row, so it is not new
  behaviour.
- The Settings row runs disk::any on the UI thread every 2 s while Settings is open. For a default folder
  on the slow or network drive this issue is about, an empty cache lists up to 256 shard folders there.
  The smart previews row has the same pattern.

What could be dropped without losing what #903 asks for
- docs/faces.md edit, the LR-CLOUD-SMARTPREVIEW tracker note and part of the whats-new text (they repeat
  the LR-PREF-LOCALSTORAGE row).
- folder::same_folder (use same_file).
- `wait` is needed by the tests and automation. Move/Leave/Delete, the background job and the missing-folder
  handling are the core of the issue and should stay.

Checked and fine
- Only cache-shaped files are moved or deleted in the default folder. Copies across drives go through a
  .tmpmove file that the cache recognises as its own.
- A render under way: the old cache is retired before the job starts, so late writes are refused.
- Library switch: thumbs_job is cleared and the old cache retired, which stops the worker. Quit: the row is
  Cancel::Flag, so running_cancellable asks first. A second change is refused while the job runs, and
  the UI disables the buttons.
- Same folder by two names: both guards are tested. Removing the same_folder / same_file guards in
  move_all/move_one makes a_cache_folder_named_another_way_is_never_emptied fail.
- Use Library Folder with the chosen folder missing works (in the branch's test).
- Draft PR text matches the diff. The commit message credits the co-author. No CRLF, no scratch files, no
  other vendors' names in new prose. The LibraryWarningKind and activity kind additions don't clash.

Out of scope (already filed in the draft): smartPreviewsLocation with the folder in use under another name
(#6896).

Merge with current upstream main (64758ee2a, 22 commits ahead of the base): git merge-tree finds no
conflicts. The only overlapping file, crates/engine/src/library.rs, changed in a different function
(prepare_additions). The merged tree was not built.

Checks run: cargo fmt --check (ok); clippy -D warnings, preview + engine --all-targets (ok); clippy -D
warnings, ui-egui --lib (ok); cargo test -p lightcraft-preview (47 ok); engine lib tests (4077 ok, 12
ignored), with the thumbnail filter also at RUST_TEST_THREADS=2 (50 ok); ui-egui lib tests filtered to
settings_dialog, notices, performance, clear_cache (all ok); revert check of the same-folder guards (test
fails as it should); two temporary probe tests for findings 1 and 2 (both failed as described, then
removed); cargo xtask wasm (ok, after adding the wasm32 target here; no warnings from the changed files).
Not run: full cargo xtask ci, the full ui-egui suite, layers/assets/parity/roots, the Windows leg, and a
build of the branch merged with current main.
