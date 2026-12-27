Reviewed: febbe1fcb83b8620ee4f85656837adec79d1090c
Verdict: NOT CLEAN

Review of pull request #6934 at claude/6934-d3 (10 commits on merge base cc863a3bb), whole diff against main, newest commit febbe1fcb read closely.

My neighbour list (made before reading the author's report)
- smart::scan/files -> stats: count in Settings > Performance and location_json, and the held==0 default to Leave in smart_location (cmd/previews.rs:1984-1985).
- migrate: Move (rename, cross-drive read + write_atomic), Discard, Leave; aside recovery (recover, restore, publish_new_reserved without hard links); remove_if_second_copy and put_back.
- What can sit at a preview name: complete previews of every build, flat and sharded; plain in-place writes of v0.1.x/v0.2.0 cut short (empty, inside MAGIC, after MAGIC, zero-filled after a power cut); the restore reservation; asides; foreign files, links, folders, FIFOs; write_atomic temps and write probes (no preview name).
- Where an aside can end up: the folder being left (from), which stops being current once smart_location saves the new folder even when failed is not empty (cmd/previews.rs:1996-1998).
- Other writers and removers of the folder: write_smart (write_atomic), discard_smart, the look/source markers. None knows about asides; only smart_location runs recovery.
- Two sessions on one folder (SMART_WRITE is per process), Windows rename replaces, FAT/exFAT without hard links, a share under another host name, the same-file branch.
Compared with the author's list: it has every rename/overwrite/delete site and every writer. It is missing the "folder is left after a failed recovery" row, which is where the finding comes from.

Findings

1. Low: a preview of ours set aside stays for ever in the folder that is left, and the code says it is retried. smart.rs:928-930 (comment "the preview stays aside, and the next change of folder tries again") with cmd/previews.rs:1984 and 1996-1998.
Scenario A: a crash inside remove_if_second_copy leaves a1/<name>.lcsp.aside in folder A. Later something not ours (or an unreadable file, or a second damaged preview) is at <name>.lcsp. The user changes A -> B with Move: recover() refuses, both files are listed in failed, and smart_location still saves B as the folder. At the next change B -> C, migrate scans only B. The aside in A is never looked at again. It is not counted anywhere, and nothing else in the app removes or reads it.
Scenario B: a crash leaves only an aside in A (the last preview of a Move or Delete). stats(A) ignores asides, so it is 0. Settings and the command then default to Leave without asking. migrate(Leave) restores the preview in A and the library moves to B. A complete preview stays in the old folder for ever, and the user was never asked to move or delete it.
Probe (added locally, not pushed): both scenarios run as described. Output: "probe1 next change: 0 [] aside still there: true"; "probe2 stats(old) = (0, 0)", "leave: (0, []); preview in old: true, in new: false".
Impact: no one's file is lost. In every path that creates an aside, either the destination holds a second copy, Delete was asked for, or the new folder is the same folder under another name. What is left behind is spare preview bytes, and a promise in the code and in the PR body that recovery tries again. The author's report lists "recovered only at the next change of folder" as a follow-up. That follow-up is about behaviour this pull request adds, so by the review rules it is a finding. The brief asked whether a preview of ours stays for ever anywhere: here it does.
Fix at the cause: recovery is tied to "the folder being left" and runs after the decision. (a) Recover the current folder's asides before stats in smart_location, so held counts them and the user is asked, and preferably also when a library is opened. (b) In migrate with Move/Discard, treat an aside whose recovery is refused as one more preview of the folder being left: it is ours by held(). Move carries it to the destination with the same held(dst) rule, and Delete removes it through remove_if_second_copy. With Leave it may stay, but the comment must say it is not retried. Test: both scenarios above, asserting that nothing of ours is left aside in the old folder after Move/Delete, and that stats counts a lone aside.

Root cause
- Newest commit (febbe1fcb), the fault answered: our own preview cut short inside its first 6 bytes was "not ours". My own cause, found before reading the author's: held() decides ownership by content (MAGIC). A create-then-write cut before the 6th byte cannot carry MAGIC, and three writers can leave that: v0.1.x/v0.2.0 in-place writes, v0.2.0's cross-drive copy, and publish_new_reserved's create_new + write_all (safe_file.rs:919-920). The author names the same cause. The fix widens the one rule in held() to "a proper prefix of MAGIC that is the whole file". take(6).read_to_end returns fewer than 6 bytes only at end of file, so the condition is exact. This removes the cause, not a symptom: no caller changed, and no flag or special case was added.
- Same fault by another path: I tried the source (Move, Delete), the destination, the name in recover, the aside itself and the reservation. All go through held() and all now give Damaged. None reaches the old fault.
- What the new rule does to ordinary cases just inside and outside it: 0-5 bytes that are MAGIC's beginning become ours. "LCX", "LCSP2", any other short data, and any 6+ bytes not starting with MAGIC stay not ours. "LCSP1\n" alone is Damaged as before. Cost is unchanged (the same 6 bytes are read).
- The earlier rounds' fix (held() as the one rule, d3ec8c768) still holds. Every rename-over, write-over and delete in migrate, recover, restore and remove_if_second_copy checks held() or proves a second copy first. Finding 1 is not a symptom fix; it is a gap in where recovery runs.

What happens to someone else's file that looks like a cut preview (asked by the brief)
- Empty file named <32 lowercase hex>.lcsp (flat or in its shard): taken as ours and damaged. Move moves it and Delete removes it, and at a Move destination or a recovered name it is replaced. It holds no bytes, so nothing is lost. Any other name (uppercase hex, other length, other extension) is never counted or touched.
- Very short file with a preview name: ours only if its whole content is "L", "LC", "LCS", "LCSP" or "LCSP1". Anything else (for example "LCX", "hi") is kept and listed in failed.
- Text file with our name: kept and reported unless it starts with "LCSP1\n". A file that does start so is ours by any test.
- A file another LightCraft is writing right now: since v0.2.1 writers use write_atomic. The bytes are written under a temp name that is not a preview name, so nothing judges or touches them, and the name only ever holds a complete file. The restore reservation of another session (MAGIC, then a rename) is Damaged. A concurrent recovery may finish it, and the loser reports an error, but no file is lost. A v0.2.0 session writing in place: Move renames the inode (the writer finishes it at the new place) and Delete unlinks it (it is rebuilt), as on main.
- Links, folders, FIFOs, sockets at a preview name: never followed, moved or removed (symlink_metadata, then open_regular).

Does a cut preview of ours stay for ever anywhere
- Set aside in a folder that was left: yes, finding 1.
- An aside and the name both damaged: both are kept and reported at every change of folder until removed by hand (smart.rs:1032-1035). Nit 1.
- A v0.1.x/v0.2.0 preview filled with zero bytes after a power cut: not ours, so it is reported at every change of folder. Build Smart Previews replaces it while its photo is in the library (is_valid fails, write_atomic replaces it). The author lists it for the maintainer; I agree it is a choice, not a defect.
- The reservation left by a crash in restore: Damaged. Recovery or the next Build replaces it.
- Leave: previews stay in the old folder by design, as on main.

Regression pass (inputs whose result differs from main, whole diff)
- Folder chosen again by a recognised other name (same_file): only the name is saved, handled 0, no recovery runs (main deleted every preview with Move/Delete). Intended (#6896).
- Folder reached by an unrecognised other name: a preview is removed only after the rename-aside proof. If the destination is unreadable, the preview is kept and reported. Intended.
- Flat .lcsp without a 32-lowercase-hex name: no longer counted, moved or deleted. No build ever wrote one (all used {:032x}, checked back to 78f627228). Intended.
- Preview name, foreign content, link, folder: kept and reported (main moved or deleted it). Intended.
- Preview name, empty or a prefix of MAGIC: moved or deleted as on main (this round). Intended.
- Preview name, can't be opened or read: kept and reported (main deleted it on Delete). Acceptable: the error is reported and is not permanent.
- Zero-filled old preview: kept and reported (main moved or deleted it). See above.
- Move onto a destination that is complete: src is removed after the proof (main removed it at once). Onto a damaged one of ours: replaced as on main. Onto one that is foreign or unreadable: both kept (main replaced it). Intended.
- A rename onto the same file reached through a link: not counted (main counted it). Intended.
- Leave: now runs recovery and can return failed entries (main returned (0, [])). Intended; see finding 1 for its default.
- Invalid `existing` with the same folder by another name: an error, as on main, and checked before same_file.
- check_writable: a taken probe name is no longer removed (main removed a leftover of its own pid, or anything planted there), and the next of 16 names is tried. Intended. A crash leaves a 1-byte probe for ever, as main did for other pids.
- Cost: Move and Delete read 6 bytes plus the header and the JPEG end of each preview (main read none on Delete). On the window's thread, as on main.

Nits
1. smart.rs:1032-1035: when the aside and the name are both damaged previews of ours, recovery keeps both and reports them at every change of folder. Both are ours and incomplete, so removing the aside loses nothing a rebuild can't make.
2. safe_file.rs:908-913 (publish_new_reserved doc): "Only a reservation this call could not finish writing is removed at once, as it is not recognisable." Since febbe1fcb a partial reservation is recognisable (held: a prefix of MAGIC). Removing it is still fine, but the reason given is now wrong.
3. PR body, "A preview left set aside by a crash goes back under its name at the next change of folder": true only while that folder is still the current one (finding 1).

Outside reader's pass
- migrate runs on the window's thread, as on main. Nothing reports success after partial or no work: every kept file is in failed and done counts only real moves and removals. No value saved by one path is used unchecked by another, no reply is built from the current state, there is no delayed clean-up, and the tests use no fixed waits. Two jobs on one folder: SMART_WRITE covers one process; two processes are discussed above and lose no file.

Thread and reply lines
- PRRT_kwDOU1ac_M7JQY_G (recovery overwrote an unrelated regular file): the reply is true. Every replace in recovery goes through held(), and the test recovery_never_replaces_a_file_that_is_not_ours covers it.
- The REVIEW line ("second nit left as a follow-up") is the point that finding 1 turns into a finding.

Hygiene: no CRLF, no scratch files, no unrelated changes, and no other vendors' names in new prose or commit messages. docs/whats-new.md matches the code. Test temp names are unique and the hooks are thread-local, so nothing races at RUST_TEST_THREADS=2.

Out-of-scope follow-ups
- migrate runs on the window's thread (crates/ui-egui/src/dialogs/settings/performance.rs via app.run): a Move of thousands of previews across drives freezes the window. As on main.

Checks run (RUST_TEST_THREADS=2, at febbe1fcb)
- cargo test -p lightcraft-engine --lib -- smart: 147 passed (146 plus my probe). -- previews: 59 passed. -- smart_previews_ (the import.rs tests): 17 passed.
- cargo test -p lightcraft-catalog --lib -- safe_file: 26 passed.
- Reverted run: held() at the d2 rule (head != MAGIC -> not ours) makes our_previews_cut_short_inside_the_magic_are_ours fail at tests.rs:1523. Restored afterwards.
- Probe for finding 1 (local, removed, not pushed): it behaves as described.
- cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D warnings: clean. cargo fmt --all --check: clean.
Not run: wasm check (the changed code is std::fs only and native), cargo xtask ci, the full engine suite, Windows/macOS, a real volume without hard links or a real network share. I did not re-run the author's half-right variants myself; by reading, the test's lengths (0, 3, 5) and foreign kind "LCX" catch the two the author names.
