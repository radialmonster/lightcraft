# PR 6934, round d2 (maintainer round 12-27)

Branch claude/6934-d2, head f962a20a46c5f95614ac8494c47ddccf6748eb9d. Base d69c1c69259a47ec48379b16e3933d880025a758 (the PR head), no merge of main. Two commits, not one: the second (the probe's first name) came after the first push and the rules forbid a force-push; squash them when landing if one commit is wanted.

## Root cause
Symptom (PRRT_kwDOU1ac_M7JQY_G): recovery renames a complete preview set aside over a readable file at the preview's name that is not a preview.
- Why: recover() (smart.rs at d69c1c692, line 969-975) replaces the name whenever is_complete(name) is false. "Not a complete preview" included "not a preview at all".
- Why: each step had its own idea of what it may touch. The aside file was checked by starts_as_preview (MAGIC). The name in recovery and the Move destination were checked by is_complete/destination (complete or not). The Discard source by nothing. The rename-aside proof by the file name only (named_as_preview). The write probe removed whatever had its name. No step asked "is this file ours" of the file it was about to replace or delete.
- That is the decision: there was no single ownership rule. Each review round (r1, c2, c3, d1) found one more step with a missing or different check (unreadable destination, read error after open, non-preview root name, unreadable name in recovery) and patched that step.
Other symptoms of the same cause, all present at d69c1c692 and fixed here:
- Move replaced a readable non-preview file under the destination name (d1 listed this as a follow-up).
- Move replaced a symlink at the destination when its target was a damaged preview.
- Delete removed any file under a preview name in the old folder, whatever it held (empty, other data). Move moved it.
- A root `notes.lcsp` was counted as a smart preview and moved/deleted by Move/Delete.
- The no-hard-link fallback of the put-back left an empty placeholder under the name after a crash. Recovery could only treat "empty file" as ours by replacing any incomplete file.
- check_writable removed any file named `.lightcraft-write-test-<pid>` before probing.

## The rule and where it applies
One function, held(path) in smart.rs: a file at a name is ours only when it is a regular file of its own (symlink_metadata, so never a link, folder, FIFO or socket), has a preview's name (`<32 lowercase hex>.lcsp`, or that plus `.aside`, preview_name()) and starts with MAGIC (`LCSP1\n`, which the reader requires and every build wrote). It answers Free, Complete or Damaged. Anything else is an AlreadyExists error, "not a smart preview of LightCraft, so it is kept"; read errors stay errors. scan() uses the same name rule for the legacy root layout.

NEIGHBOUR LIST (every place in move and recovery that renames over, writes over or deletes a name):
1. migrate recovery loop, the aside file: held(aside). Changed (was starts_as_preview; a foreign aside was skipped silently, now reported).
2. recover: rename(aside, name): only when held(name) is Damaged and the aside is Complete. Changed (the reported bug).
3. recover: remove the spare aside: when name is the same file, or held(name) is Complete. Aside is ours by 1. Changed.
4. restore (put-back and recovery): publish without replace. Without hard links it now claims the name with a reservation holding MAGIC (new safe_file::publish_new_reserved), so a crash leaves a file held() calls Damaged, and a failed rename leaves the reservation instead of removing whatever then has the name. Changed. Remove of the aside name after the hard link: ours (covered).
5. publish_new_reserved: removes the name only when it could not finish writing the reservation it just created exclusively. Changed (new).
6. migrate Move: rename(src, dst) and the cross-drive write_atomic(dst): only when held(dst) is Free or Damaged. Changed.
7. migrate Move/Delete, the source: held(src) before anything; a foreign source stays and is reported. Changed (main deleted it on Delete).
8. remove_if_second_copy: plain remove_file(src), rename(src, aside), remove_file(aside): src is ours by 7; aside name must be free (unchanged, never over). The old named_as_preview check is removed (7 and scan cover it).
9. put_back: through restore (4). Covered.
10. check_writable: never removes a name it did not create; a taken probe name is skipped (up to 16 names, the first is the name earlier builds used). Changed.
11. write_atomic temp files: unique names created exclusively, removed only by the call that made them. Not affected.
12. create_dir of the shard on Move: creates only. Not affected.
13. Other ways in: Settings > Performance, CLI, control channel and MCP all go through library.smartPreviewsLocation -> migrate. Covered. The same-folder-by-identity branch in cmd/previews.rs touches no file. Not affected. Web: no file system. Not affected.

## What changed
- crates/engine/src/smart.rs: held(), Held, preview_name(), missing(). destination(), is_complete() and starts_as_preview() removed (replaced by held). recover takes aside_complete and matches on held(name). migrate checks sources and destinations with held. scan uses preview_name for the root. check_writable probes free names only.
- crates/catalog/src/safe_file.rs: publish_new_reserved.
- cmd/previews.rs command text and docs/whats-new.md: a file that is not a smart preview stays and is listed in failed.
- Test fixtures that stood for previews but held arbitrary bytes or names ("1.lcsp" with "one") now hold MAGIC and preview names. Their intent is unchanged; under the rule the old fixtures are foreign files. A few failure counts went up because a foreign or both-damaged pair is now reported where it was skipped silently (only_our_set_aside..., only_owned_flat...).

## Tests (crates/engine/src/smart/tests.rs, catalog safe_file)
New: recovery_never_replaces_a_file_that_is_not_ours (readable data, empty file, link to a preview of ours, folder at the name; Leave, Move and Delete), move_never_replaces_a_file_that_is_not_ours (same four at the destination, complete and damaged source), move_and_delete_never_touch_a_file_that_is_not_ours (foreign source under a preview name; foreign file under the aside name), writable_probe_never_removes_a_file_it_did_not_create, a_reserved_publish_never_replaces_a_name_and_leaves_its_reservation_on_failure (catalog). Changed: writable_probe_never_writes_through_a_planted_link now also requires the link to stay; a_file_not_named_as_a_preview_is_never_set_aside now requires notes.lcsp to be uncounted and untouched; recovery_interrupted... uses the MAGIC reservation.
Reverted runs: with smart.rs from d69c1c692 (only the test hook signature adapted), 6 fail: recovery_never_replaces..., move_never_replaces..., move_and_delete_never_touch..., only_owned_flat..., a_file_not_named..., sharded_and_legacy... With the old check_writable only: both probe tests fail.
Half-right versions tried: held without the MAGIC check (name only): 4 fail. held without the regular-file check (links pass): 2 fail (the link cases). The rule in recovery only: the Move/Delete tests fail by construction.

## Checks
- Ran, RUST_TEST_THREADS=2: cargo test -p lightcraft-engine --lib smart (145 passed), --lib previews (58 passed), cargo test -p lightcraft-catalog --lib safe_file (26 passed, incl. the new test). cargo fmt --check for both crates: clean. cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D warnings: clean.
- Not run: the wasm check (no wasm32 target installed here; the change uses std::fs only, already used in both files), cargo xtask ci, the full engine suite, Windows/macOS. The unix permission tests skip here because the container runs as root.

## Regression pass (inputs whose result now differs from the PR head and main)
- A root `.lcsp` file without a preview name: no longer counted in count/bytes, never moved or deleted (main moved or deleted it). Intended.
- A file under a preview name that does not start with MAGIC (empty, cut below 6 bytes, other data) in the old folder: Move/Delete keep it and list it in failed (main moved or deleted it). Intended; such a file is reported at each change of folder until removed by hand.
- Move onto a destination that is not ours (data, empty, link, folder): kept, source kept, reported (PR head replaced data/empty/link-to-damaged). Intended.
- Recovery with a foreign file at the name, or a foreign file under an aside name: reported, both kept (PR head replaced, or skipped silently). Intended.
- An empty file at a preview's name is no longer taken for the put-back placeholder; the placeholder is now MAGIC. No released build wrote the old placeholder (recovery is new in this PR).
- check_writable with `.lightcraft-write-test-<pid>` taken: kept, next name used (main removed it). After 16 taken names it reports the folder not writable.
- Cost: Delete now opens each preview and reads up to 4 KiB plus 2 bytes before removing it; Move reads its source too. Unchanged for Leave.

## Outside reader's pass
- migrate runs on the window's thread via app.run in Settings > Performance (crates/ui-egui/src/dialogs/settings/performance.rs:308). That was so on main; this change adds one small read per preview to Delete and Move. Follow-up below.
- No success is reported after partial work: every kept file is in failed. No delayed clean-up, no second job on the folder, no fixed waits in the tests.

## Thread replies
PRRT_kwDOU1ac_M7JQY_G: Fixed at the cause: every step of Move, Delete and recovery now uses one rule for "ours" (a regular file with a preview's name that starts as a preview does). Recovery replaces only an incomplete preview of ours or its own reservation; any other file at the name stays and the collision is reported. Tests: recovery_never_replaces_a_file_that_is_not_ours and the Move and Delete counterparts.
REVIEW: The same rule now covers every rename, overwrite and delete in the folder change: the Move destination and source, Delete, recovery, the put-back reservation without hard links, and the write probe. Unknown files stay and are reported.

## PR body draft (full, final state)
Smart Previews: choosing the folder in use again never deletes its previews

Fixes #6896

Choosing a Smart Previews folder that is the one in use under another name (a link to it or to the library, a `..` spelling, another letter case, a network share under another server name or a second mount) deleted its smart previews with Move them or Delete them: the old and new folders were the same, so every preview was its own "copy" at the destination.

What changes
- A folder the system recognises as the one in use (same file identity) only saves the new name; nothing moves.
- Any other folder goes through Move or Delete, which now remove a preview only once a second copy is proved: the preview is renamed aside inside its own folder, and if the file at the destination can no longer be opened, the destination was the preview itself and it is put back. Only a missing file proves that; any other open error keeps the preview and is reported. Putting back never replaces a newer file of that name.
- Move never replaces a destination it cannot read to the end. A file that opens but fails while read is reported, and both files are kept. Only a preview of ours read to the end and found damaged is replaced.
- One rule decides what Move, Delete and recovery may rename over, write over or delete: a regular file (not a link, folder or device) with a smart preview's name that starts as a smart preview does. Any other file, in either folder, is never moved, replaced or deleted; it stays and is listed as not handled. A `.lcsp` file without a preview's name is not counted as a smart preview.
- A preview left set aside by a crash goes back under its name at the next change of folder when the name is free. If the name holds the same file or a complete preview, the copy set aside is removed. If it holds an incomplete preview and the copy set aside is complete, that copy replaces it. Otherwise, or when the name holds a file that is not a smart preview or can't be read, both files stay and the failure is reported. On a volume without hard links the name is first claimed by a small file recovery recognises, so a crash there is finished by the next change of folder. The name is checked right before a replacement, so only a short window remains in which a preview published by another session at that moment could be replaced; that window exists on every volume.
- The write check of the new folder never removes a file it did not create.

Tests
- Engine smart tests: the same folder by another name (Move and Delete, both layouts, valid and damaged previews), links to the folder, nested folders, unreadable destinations (no permission, FIFO, socket, link loop), a read error after open, crash recovery (free name, same file, complete, damaged, reservation, published meanwhile, unreadable), and a file that is not ours at every place a name is replaced or deleted.
- Catalog: publishing with a reservation never replaces a name and leaves the reservation on failure.

## Follow-ups
- migrate (and so every Move/Delete of smart previews) runs on the window's thread: crates/ui-egui/src/dialogs/settings/performance.rs:308 calls library.smartPreviewsLocation through app.run. A Move across drives of thousands of previews freezes the window; this change adds one small read per preview. Main behaves the same; a background job would fix it.
- Between held() and the rename in recover and Move, another process can still put a file at the name (no lock spans processes). On Linux renameat2(RENAME_NOREPLACE) would close it for the free-name case; not done here.
