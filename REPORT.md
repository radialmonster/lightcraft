# PR 6934, round d1

Branch claude/6934-d1, head d69c1c69259a47ec48379b16e3933d880025a758. Base is the PR head d6424d21119ffaa3fb7f49f19c269d17277f15b7 plus one commit (no merge with main).

## What changed per finding
1. Medium (maintainer P2 and PRRT_kwDOU1ac_M7JHkAY), a destination that opens but fails while read: `destination` (crates/engine/src/smart.rs) now returns `is_complete(dst).map(Some)`. The check uses one handle and passes open, metadata and read errors on, so Move reports the error and keeps both files. A file read to the end and found damaged is still replaced. Fault test `move_never_replaces_a_destination_that_fails_while_read`: a test-only hook in `framed_header` makes the read fail after a successful open. Both files must stay, nothing is left aside, and the error must be reported. The same Move with the hook off still replaces the damaged file.
2. Low, outdated sentence in the description (PRRT_kwDOU1ac_M7JHkAg): there is no code change. The corrected bullet is below.
3. Low, broken doc link (PRRT_kwDOU1ac_M7JIHNV): the link now points to `remove_if_second_copy`.
4. Low, a root `.lcsp` file without a preview name is set aside under a name recovery never finds (PRRT_kwDOU1ac_M7JIHNZ): `remove_if_second_copy` now refuses to run the rename-aside proof for a source whose stem is not a preview name. It keeps the file and reports it. A plain delete with nothing at the destination is unchanged. Test: `a_file_not_named_as_a_preview_is_never_set_aside` (Delete with any file there, Move with a complete preview there).
5. Low, a failed put-back drops errors (PRRT_kwDOU1ac_M7JIHNc): the new helper `put_back` restores the preview. If the restore fails, the error carries the earlier error (an unreadable name, or the failed removal of the aside copy) and names the aside path where the preview is kept. All three put-back sites in `remove_if_second_copy` use it. Test: `a_failed_put_back_is_reported_with_the_earlier_error` uses a socket destination, and another file is published at the name during the put-back.

## Checks
- Ran: cargo test -p lightcraft-engine --lib smart:: with RUST_TEST_THREADS=2: 46 passed. All three new tests FAIL with the old smart.rs restored (only the test hook kept): 43 passed, 3 failed.
- Ran: cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: clean. cargo fmt -p lightcraft-engine --check: clean.
- Not run: the wasm check (no wasm32 target installed here; the change uses only std file APIs already used in this file), cargo xtask ci, the full engine suite.

## Thread replies
PRRT_kwDOU1ac_M7JHkAY: Fixed. Move now checks the destination with is_complete through one handle, so a read error is reported and both files stay. A fault test opens the file, fails the read, and checks that both files are kept.
PRRT_kwDOU1ac_M7JHkAg: Updated the crash-recovery bullet in the description. It now says when the copy set aside is removed, when it replaces an incomplete file, and that the short window before that replacement exists on every volume.
PRRT_kwDOU1ac_M7JIHNV: Fixed. The doc comment now links to remove_if_second_copy.
PRRT_kwDOU1ac_M7JIHNZ: Fixed with the first option. The rename-aside proof runs only for a file named as a preview. Any other .lcsp file that would need it is kept and reported. Test: a_file_not_named_as_a_preview_is_never_set_aside.
PRRT_kwDOU1ac_M7JIHNc: Fixed. A failed put-back is reported together with the earlier error and names the aside path where the preview is kept. Test: a_failed_put_back_is_reported_with_the_earlier_error.
REVIEW: The P2 about a destination that opens but fails while read is fixed as in the first thread (is_complete, with a fault test where the open succeeds and the read fails). Both files are kept and the command reports the failure.

## Corrected description text
I could not read the current body from here. Replace the crash-recovery sentence "If the name is taken, it stays aside and is never overwritten." and the claim that the remaining race exists only on volumes without hard links with:

"A preview left set aside by a crash goes back under its name at the next change of folder when the name is free. If the name holds the same file or a complete preview, the copy set aside is removed. If the name holds an incomplete file and the copy set aside is complete, that copy replaces it. Otherwise, or when the name can't be read or is not a regular file, both files stay and the failure is reported. The name is checked right before that replacement, so only a short window remains in which a preview published by another session at the same moment could be replaced. That window exists on every volume."

Also add: "Move never replaces a destination it cannot read to the end. A file that opens but fails while being read is reported, and both files are kept."

## Follow-ups
- Not changed here: Move still replaces any readable destination file that is not a complete preview, including a foreign file under a non-hex root name (smart.rs, the `there != Some(true)` branch of migrate). Example: b/notes.lcsp holding other data is overwritten by a/notes.lcsp. Main behaves the same way.
- On a cross-device Move of a root `.lcsp` file without a preview name, the copy is written to the destination before the proof refuses. The source is kept and reported, so both files remain.
