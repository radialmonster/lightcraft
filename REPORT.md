# Report 6934-d4 (pull request #6934, fix lane, short last step)

Branch: claude/6934-d4
Head: 1a6652dd1499d814ee261835a54d95820410f7f2 (fix), on 6ed07689f (merge of upstream main fe6ee4a86 into claude/6934-d3 febbe1fcb)
Base: upstream/main fe6ee4a86

## Thread and review lines
- PRRT_kwDOU1ac_M7JQY_G (recovery could overwrite an unrelated file at a preview's name): still answered and still true after this round. Recovery replaces a file at the name only when it is a smart preview of ours (held()). New this round: a complete preview set aside whose name is held by someone else's file is no longer left in the old folder for ever; with Move it goes to the new folder under its name, with Delete it is removed, and the other file is never touched and is reported, in every mode (tests recovery_never_replaces_a_file_that_is_not_ours and smart_previews_left_aside_are_counted_and_follow_the_choice).
- REVIEW (claude/report-6934-d3-review): finding 1 fixed at its cause; nit 1 falls out of that fix for Move and Delete, kept for Leave (see below); nits 2 and 3 fixed (doc comment, PR body).

## Root cause
Symptom (review finding 1, scenarios A and B): a preview of ours set aside by a crash stays in the old folder for ever (A: its name holds a file that isn't ours; B: it is the only preview, the folder changes with Leave without asking).
Why chain:
- Why does it stay? Recovery runs only in migrate, for the folder being left, and a refused recovery only reports (smart.rs, migrate's recovery loop at d3: "the preview stays aside, and the next change of folder tries again"). After that change the folder is no longer current, so nothing ever reads it again.
- Why is the user never asked in B? stats() counted only files(), which left asides out (smart.rs at d3: `files(dir)` = `scan(dir).0`), so held == 0 and smart_location defaulted to Leave (cmd/previews.rs `existing.or((held == 0).then_some(Leave))`); the Settings panel likewise skips the question at count 0 (performance.rs:293).
- Why does Move/Delete not take it in A? migrate treated an aside as something that can only be "returned", never as one of the folder's previews, although held() already says it is ours and remove_if_second_copy already proves a second copy for any of ours.
- The one decision: "a preview set aside is not one of the folder's previews" (scan split it out; stats and Move/Delete followed that split). Next why leaves this code (crash timing).
Other symptoms of the same cause: the Settings count and size understated the folder; nit 1 (both damaged, kept and reported at every change of folder) is the same decision for Move and Delete. Both are removed by the change.
Earlier rounds: d1-d3 each moved one more check into held(); this round is not another check. It removes the split: one count (stats over everything scan finds), one rule (held) and one removal path (remove_if_second_copy) for every preview of the folder, set aside or not.
Simpler design considered: run recovery in smart_location before the count, as the brief suggested. It would still leave a refused aside uncounted and untouched by Move/Delete, so it needs the same two changes anyway, plus a second recovery pass and its own error list. Counting asides gets "the user is asked" with no new step; recovery still runs before anything is moved or deleted, under the choice the user made for that count.
No new state: one local list (asides that couldn't go back) so they go first, which is needed because such an aside occupies the name.aside the proof of its own name would use.

## Neighbour list
- stats(): Settings > Performance count/size and the question (performance.rs:269-293), location_json count, smart_location's held default. Changed (count asides); UI covered through stats.
- scan(): only caller now stats and migrate; files() removed (no other user). Changed.
- preview_name()/scan shard branch/migrate name: changed to strip every ASIDE (a stuck aside proved by remove_if_second_copy is set aside once more as name.aside.aside; a crash there must stay recognisable). Covered by a_preview_set_aside_twice_is_ours_and_goes_back.
- held(): not changed; it already accepted aside names.
- recover(): not changed (both damaged still kept on Leave; nit 1).
- remove_if_second_copy / put_back / restore: not changed; now also called with an aside as src.
- Move to a destination that is the old folder by an unrecognised name: a stuck aside's dst is the old name (foreign: kept and reported; damaged ours: replaced by the other damaged copy, nothing lost); Delete: mirror is the aside itself, the proof puts it back. Covered by reading; the existing share tests still pass.
- same_file branch (recognised same folder): no migrate, no recovery, unchanged.
- Build/discard_smart/write_smart, look and source markers: never touch asides. Not affected.
- CLI/MCP/control: all go through library.smartPreviewsLocation (same function). Covered by the engine command test.
- wasm: smart.rs migrate and smart_location are native only. Not affected.
- Library format, caches, undo: not involved (files only).

## Merge of upstream main (own commit 6ed07689f)
Conflicts: cmd/previews.rs smart_location (main added the publication gate and folder retirement; the PR added the same-folder branch) and docs/whats-new.md. Resolution: parse `existing` first, take the gate, then the same-folder branch, which now also retires the old folder epoch under the gate before saving the new name, like a move; whats-new keeps both sides. No catalog format, look version or render cache numbers are involved.

## What changed (1a6652dd1)
- smart.rs: stats counts previews set aside; migrate gives an aside that can't go back to Move/Delete as one more preview, first; with Leave it stays and is reported (comment says nothing retries it); without_aside() strips every ".aside"; files() removed.
- safe_file.rs: publish_new_reserved doc (nit 2) says why removing an unfinished reservation is fine.
- docs/whats-new.md: one line.
- Nit 1: with Move and Delete both copies are handled (Delete removes both; Move leaves one damaged copy at the destination). With Leave both stay and are reported, as recover() does not decide between two damaged copies; I left it, as a change there is a special case not needed by finding 1.

## Tests (RUST_TEST_THREADS=2)
New/changed: tests::import::smart_previews_left_aside_are_counted_and_follow_the_choice (scenario B through the command: lone aside -> the user is asked; scenario A: foreign file at the name; Move and Delete leave nothing aside, foreign file kept and reported); smart::tests::a_preview_set_aside_twice_is_ours_and_goes_back (new); recovery_never_replaces_a_file_that_is_not_ours (every mode, fresh folder each, foreign kinds incl. link and folder); only_our_set_aside_previews_are_recovered_and_none_is_overwritten (Leave keeps both; Move/Delete leave nothing); a_preview_left_aside_is_recovered_and_second_copies_still_go (aside counted).
Reverted (smart.rs at d3, tests kept): those 5 fail.
Half-right versions tried, each fails at least one test: count only (4 fail), Move/Delete only without the count (3 fail), stuck asides after the others (only_our_... fails), one ".aside" stripped only (a_preview_set_aside_twice fails).

## Checks
Run: cargo test -p lightcraft-engine --lib -- smart (162 passed), -- previews (72 passed); cargo test -p lightcraft-catalog --lib -- safe_file (27 passed); cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -D warnings (clean, after removing the now unused files()); cargo fmt --all --check (clean); cargo check of the engine after the merge.
cargo xtask wasm (passed). cargo test -p lightcraft-ui-egui --lib -- dialog_settings (54 passed).
Not run: cargo xtask ci, the full engine suite, the full ui-egui suite (memory), Windows/macOS, a real share or a volume without hard links.

## Regression pass (inputs whose result differs from d3 / main)
- Folder with only asides: now asked (count > 0) instead of a silent Leave. Intended.
- Settings count/size: include asides. Intended.
- Move/Delete with an aside whose name is foreign, unreadable or a damaged copy: the aside is moved/removed instead of kept and reported; the foreign file is kept and reported as before. Intended.
- Leave: unchanged, except a name.aside.aside is now recognised and put back.
- A foreign file named <hex>.lcsp.aside.aside: was ignored, now reported (never touched). Acceptable; no one else makes such names.
- Same folder by a recognised other name: now takes the library gate (busy -> error, as any change of folder on main) and retires the folder epoch, so a running build re-checks; nothing moves. Intended by the merge.
Outside reader's pass: nothing reports success for work not done (handled counts only moves/removals); no fixed waits in tests; temp names unique per test and mode.

## Follow-ups
- migrate runs on the window's thread (performance.rs via app.run): a cross-drive Move of thousands of previews freezes the window. As on main.
- With Leave, an aside that can't go back stays in the old folder (counted, so Leave was chosen for it). Recovery at library open would settle it; not needed for this issue.
- Zero-filled v0.1.x/v0.2.0 previews are reported at every change of folder (maintainer's choice, from d3).

## Pull request title
Smart Previews: choosing the folder in use again never deletes its previews

## Pull request body
Fixes #6896

Choosing a Smart Previews folder that is the one in use under another name (a link to it or to the library, a `..` spelling, another letter case, a network share under another server name or a second mount) deleted its smart previews with Move them or Delete them: the old and new folders were the same, so every preview was its own "copy" at the destination.

What changes
- A folder the system recognises as the one in use (same file identity) only saves the new name; nothing moves.
- Any other folder goes through Move or Delete, which now remove a preview only once a second copy is proved: the preview is renamed aside inside its own folder, and if the file at the destination can no longer be opened, the destination was the preview itself and it is put back. Only a missing file proves that; any other open error keeps the preview and is reported. Putting back never replaces a newer file of that name.
- Move never replaces a destination it cannot read to the end. A file that opens but fails while read is reported, and both files are kept. Only a preview of ours read to the end and found damaged is replaced.
- One rule decides what Move, Delete and recovery may rename over, write over or delete: a regular file (not a link, folder or device) with a smart preview's name whose bytes start as a smart preview does, or are the start of it up to the end of the file (a preview cut short by a full drive or a crash, empty included, as earlier versions that wrote previews in place could leave). Any other file, in either folder, is never moved, replaced or deleted; it stays and is listed as not handled. A `.lcsp` file without a preview's name is not counted as a smart preview.
- A preview left set aside by a crash is counted with the folder's previews, so changing the folder asks what to do with it even when it is the only one. When the folder changes, it goes back under its name if the name is free. If the name holds the same file or a complete preview, the copy set aside is removed. If it holds an incomplete preview and the copy set aside is complete, that copy replaces it. Otherwise (the name holds a file that is not a smart preview, one that can't be read, or both copies are incomplete) Move and Delete take the copy set aside like any other preview of the folder, by the same rule and the same proof, and the other file stays and is reported; with Leave both stay in the old folder, which is no longer used, and the failure is reported. On a volume without hard links the name is first claimed by a small file recovery recognises, even when a crash cuts that file short. The name is checked right before a replacement, so only a short window remains in which a preview published by another session at that moment could be replaced; that window exists on every volume.
- The write check of the new folder never removes a file it did not create.

Tests
- Engine smart tests: the same folder by another name (Move and Delete, both layouts, valid and damaged previews), links to the folder, nested folders, unreadable destinations (no permission, FIFO, socket, link loop), a read error after open, crash recovery (free name, same file, complete, damaged, reservation, published meanwhile, unreadable, set aside twice), a file that is not ours at every place a name is replaced or deleted in every mode, and previews cut short inside their first bytes as source, destination, recovered name and the copy set aside.
- Engine command test: a folder holding only a preview set aside asks before it changes, and Move or Delete leave nothing of ours behind, also when a file that is not ours has its name.
- Catalog: publishing with a reservation never replaces a name and leaves the reservation on failure.
