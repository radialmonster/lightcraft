# PR 6934, round d3

Branch claude/6934-d3, head febbe1fcb83b8620ee4f85656837adec79d1090c. Base claude/6934-d2 f962a20a46c5f95614ac8494c47ddccf6748eb9d plus one commit. No merge of main (merge base with main stays cc863a3bb).
Task: finding 1 of claude/report-6934-d2-review, its Root cause section and its nits. The one rule held() is kept; only the rule changed.

## Root cause
Symptom (review finding 1): a smart preview that v0.1.x/v0.2.0 left empty or shorter than 6 bytes is counted by stats, so Settings asks Move/Leave/Delete at every change of folder, and Move and Delete keep it and report "is not a smart preview of LightCraft". Main moved or deleted it.
- Why reported: migrate checks held(src) first and puts the error in failed (smart.rs, migrate, "a file that isn't ours is never moved or deleted").
- Why held() errs: at d2 it read up to 6 bytes and returned not_ours() whenever head != MAGIC (smart.rs:853 at f962a20a4).
- Why that is wrong for this file: held() decides ownership by content, and a write cut short before its 6th byte has had no chance to carry MAGIC. v0.1.1 and v0.2.0 wrote previews with a plain std::fs::write (v0.2.0 cmd/previews.rs:133, v0.1.1 cmd/previews.rs:128) and v0.2.0 Move copied across drives with std::fs::copy (v0.2.0 smart.rs migrate), both create-then-write. The decision: "starts with MAGIC" was taken as the only form our bytes can have at a preview name, when "is a part of MAGIC up to the end of the file" is our bytes too. Stops there: the next why is the file system.
Other symptoms of the same cause, found by going through what can be at the name (table below):
- Recovery stuck for ever on a volume without hard links: publish_new_reserved (catalog safe_file.rs:919-920) creates the name exclusively and then writes MAGIC. A crash between the two leaves an empty or partly written reservation. d2's held() called that "not ours", so recovery never replaced it with the complete preview set aside, and both files were reported at every change of folder. Fixed by the same change (the reservation is now Damaged at every length).
- The same file at a Move destination (an earlier cross-drive copy cut short there) blocked the move of a complete preview: fixed.
- A short preview set aside by a crash in remove_if_second_copy: held(aside) erred, it was reported for ever. Now it goes back under its free name: fixed.
Earlier rounds: r1, c2, c3, d1 patched one step at a time; d2 put the decision in one place (held). This round is the first finding against the rule itself, and it is fixed in that one place; no caller changed. No new state, flag or check was added: one condition in held() widens from "head == MAGIC" to "head == MAGIC, or head is MAGIC's beginning and the file ends there". (take(6).read_to_end returns fewer than 6 bytes only at the end of the file, so head != MAGIC && MAGIC.starts_with(head) already means "a proper prefix and the whole file".)

## What every build and crash point leaves under these names, and what held() says now
- Complete preview, any build, flat or sharded: Complete.
- v0.1.x/v0.2.0 plain write, or v0.2.0 cross-drive fs::copy, cut after 6 bytes (starts with MAGIC): Damaged (as at d2).
- The same cut inside the first 6 bytes, empty included: Damaged (was not ours at d2; this fix).
- v0.2.1 and later writer and cross-drive Move: write_atomic, temp `.lightcraft-<pid>-<n>.tmp` synced, then renamed. The preview name only ever holds a complete file. The temp leftover is no preview name: never counted, never passed to held, never touched.
- Write probe `.lightcraft-write-test-<pid>[-n]`: no preview name, never counted or touched by migrate (check_writable never removes a name it did not create).
- Aside `<name>.aside` (this PR, rename of a source held() accepted): whatever the source was, so Complete or Damaged; a short one is now Damaged and goes back under a free name.
- Reservation of publish_new_reserved without hard links: crash after create, before or during the write: empty or part of MAGIC: Damaged (this fix). Full MAGIC: Damaged. After the rename: the complete preview.
- Same-file case after the hard link and before the aside removal: same_file_identity in recover, spare removed (unchanged).
- Anything else: other data (also shorter than MAGIC, like "LCX"), a link, folder, FIFO, socket: not ours, kept and reported. Unreadable: error, kept and reported.
Remaining case I can name, not changed (the brief says any other content stays not ours): after a power cut a file system can leave a plain-written file at its size but filled with zero bytes. A v0.1.x/v0.2.0 preview written in place and caught that way is reported at each change of folder until removed by hand. No build since v0.2.1 can leave it (write_atomic syncs before the rename). See follow-ups.

## Neighbour list (callers of held and the data it judges)
1. migrate recovery, the aside file: held(aside). Covered: a short aside is Damaged, recover(aside, name, false): free name, restore; complete name, spare removed; damaged name, both kept and reported (unchanged rule for two damaged copies).
2. recover, the name: Damaged short name is replaced by a complete aside. Covered (test).
3. migrate Move/Delete, the source: a short source passes, then Move renames it (or copies with write_atomic), Delete goes through remove_if_second_copy, which never reads src content. Covered (tests).
4. migrate Move, the destination: a short destination is replaced by the source. Covered (test).
5. restore / publish_new_reserved: unchanged code; its crash states are now all Damaged. Covered.
6. stats/scan/files: count by name, unchanged; a short preview was already counted and now goes away with Move/Delete. Covered.
7. is_valid/complete_header/load (the readers): require a full header, unchanged; a short file is still "not built" and rebuilt by Build Smart Previews. Not affected.
8. Settings > Performance, CLI, control channel, MCP: all through library.smartPreviewsLocation -> migrate. Covered. The command help text says a file "that is not a smart preview (another name, other contents, a link or a folder)" stays: still true. Web: no file system, not affected.
9. Catalog safe_file: unchanged. Not affected.

## What changed
- crates/engine/src/smart.rs: held() takes a file whose bytes are a proper prefix of MAGIC (empty included) as Held::Damaged; doc reworded (review nit 1): it no longer says every build wrote MAGIC, it says which writes leave the short form and why such a file holds only our bytes.
- crates/engine/src/smart/tests.rs: foreign kind 1 is now "LCX" (shorter than MAGIC, begins like it, no prefix of it) instead of the empty file, which is ours now. New test our_previews_cut_short_inside_the_magic_are_ours.
- docs/whats-new.md: one sentence: a preview an earlier version left cut short, even empty, is still moved or deleted. The rest of the entry was checked against the code and is true.

## Tests
- New our_previews_cut_short_inside_the_magic_are_ours, for lengths 0, 3 and 5: source under Move (moved, bytes kept) and Delete (removed), not in failed, stats 0 after; at the Move destination (complete preview replaces it); under the name recovery wants (replaced by the complete aside, nothing left aside); as the aside file itself (back under its free name, then moved).
- Changed foreign kind 1 ("LCX"): move_and_delete_never_touch_a_file_that_is_not_ours, move_never_replaces_a_file_that_is_not_ours, recovery_never_replaces_a_file_that_is_not_ours keep and report it.
- Reverted run (held as at d2): the new test fails (tests.rs:1523, Move of the empty file reported). Half-right versions, each run over the smart tests: only the empty file ours: the new test fails (length 3). Any file shorter than MAGIC ours: the three foreign tests fail ("LCX" moved/deleted/replaced). A short file ours when its first two bytes match MAGIC: the same three fail. Fix at one caller only: not built; by construction the test covers source, destination, name and aside.

## Checks
Ran, RUST_TEST_THREADS=2, at febbe1fcb: cargo test -p lightcraft-engine --lib -- smart (146 passed), -- previews (59 passed); cargo test -p lightcraft-catalog --lib -- safe_file (26 passed); cargo fmt --all --check clean; cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D warnings clean.
Not run: wasm check (std::fs code, native only, no shared code changed), cargo xtask ci, the full engine suite, Windows/macOS, a real volume without hard links (fault injection only).

## Regression pass (inputs whose result differs from d2)
- Regular file at a preview name (or aside name) of 0-5 bytes that is the beginning of "LCSP1\n": now moved, deleted, replaced or restored as a damaged preview of ours (d2: kept and reported). Same as main for Move/Delete. Intended.
- Any other content, also shorter than 6 bytes: unchanged (not ours).
- A file of exactly 6 bytes, "LCSP1\n": Damaged as before.
- Cost: none added (the same 6 bytes are read).

## Outside reader's pass
Nothing new: one condition in one function; migrate still runs on the window's thread as on main (follow-up from d2).

## Thread replies
PRRT_kwDOU1ac_M7JQY_G: Fixed at the cause in d2 (one rule, held(), for every rename, overwrite and delete); this round closes the rule's one gap: a preview of ours cut short inside its first bytes (empty included) is ours and damaged, so it is moved or deleted like any damaged preview and recovery may replace it. Test: our_previews_cut_short_inside_the_magic_are_ours.
REVIEW: Finding 1 fixed in held() itself, not at the callers; the doc nit is reworded; the second nit (recovery only at the next change of folder) is left as a follow-up.

## PR body draft (full, final state)
Smart Previews: choosing the folder in use again never deletes its previews

Fixes #6896

Choosing a Smart Previews folder that is the one in use under another name (a link to it or to the library, a `..` spelling, another letter case, a network share under another server name or a second mount) deleted its smart previews with Move them or Delete them: the old and new folders were the same, so every preview was its own "copy" at the destination.

What changes
- A folder the system recognises as the one in use (same file identity) only saves the new name; nothing moves.
- Any other folder goes through Move or Delete, which now remove a preview only once a second copy is proved: the preview is renamed aside inside its own folder, and if the file at the destination can no longer be opened, the destination was the preview itself and it is put back. Only a missing file proves that; any other open error keeps the preview and is reported. Putting back never replaces a newer file of that name.
- Move never replaces a destination it cannot read to the end. A file that opens but fails while read is reported, and both files are kept. Only a preview of ours read to the end and found damaged is replaced.
- One rule decides what Move, Delete and recovery may rename over, write over or delete: a regular file (not a link, folder or device) with a smart preview's name whose bytes start as a smart preview does, or are the start of it up to the end of the file (a preview cut short by a full drive or a crash, empty included, as earlier versions that wrote previews in place could leave). Any other file, in either folder, is never moved, replaced or deleted; it stays and is listed as not handled. A `.lcsp` file without a preview's name is not counted as a smart preview.
- A preview left set aside by a crash goes back under its name at the next change of folder when the name is free. If the name holds the same file or a complete preview, the copy set aside is removed. If it holds an incomplete preview and the copy set aside is complete, that copy replaces it. Otherwise, or when the name holds a file that is not a smart preview or can't be read, both files stay and the failure is reported. On a volume without hard links the name is first claimed by a small file recovery recognises, even when a crash cuts that file short, so a crash there is finished by the next change of folder. The name is checked right before a replacement, so only a short window remains in which a preview published by another session at that moment could be replaced; that window exists on every volume.
- The write check of the new folder never removes a file it did not create.

Tests
- Engine smart tests: the same folder by another name (Move and Delete, both layouts, valid and damaged previews), links to the folder, nested folders, unreadable destinations (no permission, FIFO, socket, link loop), a read error after open, crash recovery (free name, same file, complete, damaged, reservation, published meanwhile, unreadable), a file that is not ours at every place a name is replaced or deleted, and previews cut short inside their first bytes as source, destination, recovered name and the copy set aside.
- Catalog: publishing with a reservation never replaces a name and leaves the reservation on failure.

## Follow-ups
- migrate runs on the window's thread (crates/ui-egui/src/dialogs/settings/performance.rs:308 via app.run): a cross-drive Move of thousands of previews freezes the window. As on main.
- A preview a crash left aside is recovered only at the next change of folder; until then stats doesn't count it and its bytes stay in the folder (review nit 2). Recovery at library open would settle it.
- Zero-filled previews: a v0.1.x/v0.2.0 preview written in place and caught by a power cut can be left at its size full of zero bytes (crates/engine/src/smart.rs held, head of NULs). It is reported at every change of folder until removed by hand. Whether a file of only NUL bytes under our name may count as ours is a maintainer's choice; no build since v0.2.1 can leave one.
- Between held() and the rename in recover and Move another process can still put a file at the name (no lock spans processes).
