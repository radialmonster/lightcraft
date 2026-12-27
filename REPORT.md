Reviewed: 1a6652dd1499d814ee261835a54d95820410f7f2
Verdict: CLEAN

Review of pull request #6934 at claude/6934-d4: the whole diff against merge base fe6ee4a86 (upstream main), with the newest commit 1a6652dd1 and the merge 6ed07689f read first.

The point that held the merge: a spare preview left behind after a crash
It is settled at its cause. A preview set aside is now one of the folder's previews. stats counts it, so a folder that holds only an aside asks before it changes instead of defaulting to Leave. migrate tries to put it back first. If that is refused (the name holds a file that is not ours, a file that can't be read, or both copies are damaged), Move and Delete take it like any other preview: the same held() check, the same remove_if_second_copy proof, the same held(dst) rule. With Leave it stays in the old folder together with every other preview, which is what Leave means, and it is reported.
Can any path delete the only copy, or one another library uses? I found none:
- Move removes a source only through remove_if_second_copy, after a complete copy at the destination is proved to be a different file. A damaged-over-damaged rename loses nothing a rebuild can't make.
- Delete removes only what the user asked to delete. When the new folder is the old one under a name no identity test recognises, the mirror path (to + the aside's own relative path) is the aside itself, so the proof keeps it.
- recover() removes the aside only when the name is the same file, or a complete preview with the same name. Names are content keys (smart.rs:31-38), so that preview has the same content.
- Another library sharing the folder, or a second process: an aside that another session is using for its own proof has a free name, so it goes back and is not stuck. The loser of that race reports an error and the file stays at the name. Removing everything with Delete in a shared folder is main's behaviour, in code this change does not touch.
Probe (local, not pushed): a stuck aside (foreign name, short foreign name, both damaged) × flat or sharded × Move or Delete, into from/sub/.. (the same folder by a name nothing recognises). The aside's bytes were kept in every case but one. In that case (flat, both damaged, Move) the aside was filed into its shard and the damaged flat copy was then renamed over it: one incomplete copy replaced another, nothing complete was lost.

My neighbour list (made before reading the author's)
- stats -> location_json count/bytes (Settings > Performance, control, MCP, CLI), smart_location's held==0 default to Leave, and the UI that skips the question at count 0.
- scan, preview_name, without_aside: flat and sharded names, aside and aside.aside, foreign names with a .aside suffix.
- migrate: recovery loop (restore, recover, spare removal, publish_new_reserved without hard links), the stuck list, the order of stuck before previews, Move (rename, cross-device read + write_atomic), Delete (mirror + dst proof), Leave.
- The new folder is the old one: recognised (same_file branch, after the merge under the publication gate with a folder epoch bump) or not (a share by another host name, a second mount, sub/..).
- Other writers and removers of the folder: write_smart, discard_smart, look/source markers, readers (PreviewPath candidates). None of them knows about asides.
- Two sessions or two libraries on one folder; a crash at each step (aside, aside.aside, the reservation); volumes without hard links; Windows rename semantics.
- Pending white-balance updates (apply_smart_whites), skipped by the same-folder branch.
Compared with the author's list: it has every item above except the readers (an aside in the folder in use is not visible to them, nit 2) and apply_smart_whites. Updates queued there carry a file name and are applied on a later tick of the same folder, so skipping them in the same-folder branch loses nothing.

Findings
None.

Nits
1. smart.rs:913-921, stats: an aside and its name that are the same file (a crash between the hard link and the removal in restore) are counted twice, with their size twice. Settings shows one preview too many until the next change of folder removes the spare. Counting distinct file identities, or skipping an aside whose name is the same file, fixes it.
2. Previews set aside stay invisible in the folder in use until the next change of folder. A crash inside migrate leaves the preferences on the old folder. A preview set aside there is not among PreviewPath's candidates, so the photo shows no smart preview (and with its original offline, it can't be rebuilt) until the user changes folder again. That is usually the action the crash interrupted. Nothing is lost: the aside is counted, kept and recovered then. Recovering the current folder's asides when a library opens would remove it (the author lists it as a follow-up for Leave; it applies to the folder in use as well).
3. migrate counts as handled a preview that, through an unrecognised alias, was only filed into its own shard of the same folder (damaged copies included). The earlier tests expect this; the count can read "2 handled" when nothing left the folder.

Root cause
- My cause for the previous finding, found before reading the author's: migrate treated an aside only as something to put back, never as one of the folder's previews. stats left asides out, so a lone aside never led to the question. A refused put-back only reported, and the folder was then left for good. The author names the same decision ("a preview set aside is not one of the folder's previews") and removes it: one count over everything scan finds, one rule (held) and one removal path (remove_if_second_copy) for asides as for other previews. This is not a new flag or special case at a caller. The stuck list only orders work: a stuck aside must go before the preview at its name, because it occupies the name.aside that the name's proof would use.
- Same fault by other paths, tried: a lone aside (asked now); a stuck aside with Move and Delete into another folder (tests) and into the same folder by an unrecognised name (my probe: kept by the proof); a crash inside the stuck aside's own proof (aside.aside: recognised by without_aside, test a_preview_set_aside_twice_is_ours_and_goes_back); Leave (stays with the others, reported). The one remaining reach is the folder in use (nit 2): no loss there, and recovery runs at the next change.
- New rules at the edges: without_aside strips every ".aside", so <hex>.lcsp.aside.aside is now a preview set aside. A foreign file with that name is reported, never touched (held checks content). A name with ".aside" in the middle is not recognised, as before. A count that includes asides changes only the Leave default for a folder holding nothing but asides; that is intended.
- Merge (6ed07689f): in smart_location, `existing` is parsed first, the publication gate is taken, then the same-folder branch runs: check_writable, retire the folder epoch under the gate, save. It keeps main's gate and epoch rule and the pull request's branch. Skipping apply_smart_whites there is harmless (see the neighbour list).

Regression pass (whole diff against main; inputs whose result differs)
- The folder in use chosen by a recognised other name: only the name is saved, handled 0 (main deleted every preview with Move/Delete). Intended (#6896). It now also needs the publication gate (busy -> error, as any change on main).
- The folder in use by an unrecognised name: a preview is removed only after the rename-aside proof; an unreadable destination keeps it and reports it. Intended.
- A preview name with foreign content, a link, a folder, FIFO or socket: kept and reported (main moved or deleted it). Intended.
- A preview name that is empty or a prefix of MAGIC: ours and damaged, moved or deleted as on main. Intended.
- A flat .lcsp file without a 32-lowercase-hex name: no longer counted, moved or deleted. No build wrote one. Intended.
- A preview name that can't be opened or read: kept and reported (main deleted it on Delete). Acceptable.
- Move onto a complete copy: the source is removed after the proof (main removed it at once). Onto a damaged one of ours: replaced as on main. Onto a foreign or unreadable one: both kept (main replaced it). Intended.
- A rename onto the same file reached through a link: not counted (main counted it). Intended.
- Leave: runs recovery and can return failed entries (main returned (0, [])). Intended.
- Asides (new in this pull request): counted in Settings and in the question; with Move/Delete they are moved or removed even when their name is taken; with Leave they are put back or reported. Intended (previous review).
- A folder holding only asides: asked instead of a silent Leave. Intended.
- An invalid `existing` with the same folder by another name: an error, checked before same_file, as on main.
- check_writable: a taken probe name is never removed, and up to 16 names are tried (main removed a leftover under its own pid, or anything planted there). Intended.
- Cost: Move and Delete read 6 bytes plus the header and the JPEG end of each preview (main read none on Delete). This runs on the window's thread, as main's migrate does.

Thread and reply lines
- PRRT_kwDOU1ac_M7JQY_G: the reply is true. Recovery replaces a name only when held() says it is ours. A stuck aside goes with Move/Delete, and the file that is not ours is kept and reported in every mode (tests recovery_never_replaces_a_file_that_is_not_ours and smart_previews_left_aside_are_counted_and_follow_the_choice, which I ran).
- REVIEW line: true. Finding 1 is fixed at its cause, nits 2 and 3 are fixed (doc comment, PR body). Nit 1 is gone for Move/Delete and kept for Leave, as stated.
- PR body and whats-new match the code. No other vendors' names in new prose or commit messages, no CRLF, no scratch files.

Outside reader's pass
No new work on the UI thread beyond main's migrate (see follow-ups). handled counts only real renames or removals. No reply is built from a state other than the job's own. No delayed clean-up. The hooks in tests are thread-local and the temp names are unique per test, mode and process, so nothing races at RUST_TEST_THREADS=2. No fixed waits.

Out-of-scope follow-ups
- Moving thousands of previews across drives freezes the window, because migrate runs on the window's thread (crates/ui-egui/src/dialogs/settings/performance.rs via app.run). Main does the same.
- Deleting in a folder shared by two libraries removes the other library's previews (smart.rs migrate Discard). Main does the same.

Checks run (RUST_TEST_THREADS=2, at 1a6652dd1)
- cargo test -p lightcraft-engine --lib -- smart: 162 passed (plus my probe, which fails only on its own strict check in the both-damaged case described above; removed afterwards).
- -- previews: 72 passed. -- smart_previews_: 18 passed.
- cargo test -p lightcraft-catalog --lib -- safe_file: 27 passed.
- Revert check: smart.rs at 6ed07689f with the new tests: all 5 new or changed tests fail (smart_previews_left_aside_are_counted_and_follow_the_choice, a_preview_set_aside_twice_is_ours_and_goes_back, recovery_never_replaces_a_file_that_is_not_ours, only_our_set_aside_previews_are_recovered_and_none_is_overwritten, a_preview_left_aside_is_recovered_and_second_copies_still_go). Restored afterwards.
- cargo fmt --all --check: clean. cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D warnings: clean.
Not run: cargo xtask wasm (no cfg-gated or shared signature changed in the new commit; files() had no other user anywhere, cfg(windows/macos/wasm32) included), the full engine and ui-egui suites, cargo xtask ci, Windows/macOS, a real network share, a volume without hard links. I did not try the author's half-right variants myself; the tests loop over Move and Delete and over a free and a taken name, which covers the halves.
