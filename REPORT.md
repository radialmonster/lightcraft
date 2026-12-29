# 6988-w5: Edit In / Open Original take a photo moved to Recently Deleted during the editor lookup as gone

Head: f4db4fc0afb699b9031768da63226f3eec9607f2 (branch claude/6988-w5)
Base: 35dcce4b1bffa73aeef8697a1c69fee78c9c31c8 (PR #6988 head), one commit, no merge of main.

## Finding confirmed
New test an_editor_lookup_takes_a_photo_deleted_meanwhile_as_gone (crates/ui-egui/src/tests/masking.rs) failed on the base:
"Edit In named=true Live: refused, x is gone: {"ok":true,"result":{"copies":[{"original":1,...x-Edit.tif"...}]}}"
- a photo trashed while the lookup waited still got a copy (and Open Original still opened it).

## Root cause
Symptom: a photo moved to Recently Deleted during the lookup is still copied/opened.
Why: on resume both commands decided "gone" by `catalog.photo(id).is_none()` only (files.rs:366 still_there for Edit In; files.rs originals() `None` arm for Open Original). A soft-deleted photo keeps its row (catalog model.rs:427 `deleted: bool`), so it read as present.
Why two places: the two commands each kept their own pinned-photo record (`Pinned { there }` and `PinnedPhotos { ids, named }`) and each their own "is it still there" check, and neither recorded whether a photo was already in Recently Deleted when asked for - so neither could tell "trashed meanwhile" (gone) from "chosen in Recently Deleted" (valid).
Fix: one struct `PinnedPhotos { ids, there: Vec<(PhotoId, deleted_at_start)>, named }` for both commands, and one rule `PinnedPhotos::gone`: a photo present at the start is gone when it is now absent, or now in Recently Deleted and wasn't then. still_there and originals() both use it; the duplicate `Pinned` struct is removed. All gone: Edit In refuses with the engine's existing "no photo selected"; Open Original with its existing "no such photo" skip / "nothing to open" (named) or "no photo selected" (selection). One control answer each (look_up_then answers once; tested).
Other symptoms of this cause: none left that I can name; the same rule now covers removal and soft delete in both commands.

## Neighbour list
- Edit In, lookup path (files.rs edit_in_inner -> pin_targets/still_there): changed.
- Open Original, lookup path (open_original_inner -> pin_originals/originals): changed.
- Edit In / Open Original without a lookup (Found / None): not affected, gone() is empty when computed at once (photos pinned and checked in the same frame).
- Photo removed for good meanwhile (undo of import, deletePermanently): covered, same result as before (existing tests pass).
- Photo in Recently Deleted at start then removed for good: gone, as before. Trashed then restored meanwhile: not gone, as before.
- Engine photo.editExternal, CLI, MCP headless: not affected - they have no slow lookup (only the desktop app's Flatpak lookup, apps/lightcraft/src/editors.rs, returns EditorCheck::Lookup).
- Another library opened meanwhile: not affected (look_up_then's generation check).
- cfg(windows/macos/wasm32) uses: grep of PinnedPhotos/Pinned/still_there/pin_targets/originals finds only menus/files.rs, no cfg-gated callers.
- Undo/redo: nothing recorded by the check itself.

## Tests
an_editor_lookup_takes_a_photo_deleted_meanwhile_as_gone: both commands x named/selected x {live photo trashed meanwhile; photo already in Recently Deleted; mix of live-trashed, live, already deleted}. Fails without the fix (above).
Half-right versions tried, each fails the test:
- treat any deleted photo as gone (ignore deleted-at-start): fails "Edit In named=true Deleted" (refused "no photo selected").
- fix only Edit In (originals() ignores gone): fails "Open Original named=true Live" (x.png opened).

## Checks
Ran: cargo fmt -p lightcraft-ui-egui; clippy -p lightcraft-ui-egui --all-targets -D warnings on rustc 1.101.0 stable (clean); ui-egui lib tests filtered "an_editor_lookup open_original_takes edit_in" (11 passed).
Not run: full ui-egui suite (runs out of memory here), desktop app clippy (app not changed), wasm check (only ui-egui menu code changed, no shared engine code), cargo xtask ci.

## Reply for thread PRRT_kwDOU1ac_M7J6VKH (files.rs:366)
Fixed: Edit In and Open Original now share one check of what was asked for, taken when the person asked. A photo that was live then and is in Recently Deleted (or removed) when the editor is found is treated as gone: no copy, its original isn't opened, and with none left the command is refused with the existing message. Photos chosen from Recently Deleted still go ahead. Covered by a delayed-lookup test for both commands with a trashed-meanwhile photo, an already-deleted one and a mix.

## Pull request text
Only this sentence changes (or is added where the body describes photos that leave the library during the lookup):
"A photo removed from the library, or moved to Recently Deleted, while the editor is being found gets no copy and is not opened; a photo chosen from Recently Deleted still is."

## New issues
- Wording only: when a named photo is skipped because it was moved to Recently Deleted during the lookup, Edit In's notMade reason says "the photo left the library while the editor was looked for" and Open Original's says "no such photo"; both are slightly off for a photo still in Recently Deleted. files.rs edit_in_with (notMade text) and NO_SUCH_PHOTO. Not on main (the lookup is from this PR).
