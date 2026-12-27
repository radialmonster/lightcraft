Reviewed: f962a20a46c5f95614ac8494c47ddccf6748eb9d
Verdict: NOT CLEAN

Review of pull request #6934 at claude/6934-d2 (9 commits on merge base cc863a3bb), whole diff, newest two commits (d3ec8c768, f962a20a4) read closely.

My neighbour list (made before the author's report)
- smart::files/scan: stats (count/bytes in Settings and location_json), the held==0 default to Leave in smart_location.
- migrate: Move (rename, cross-drive write_atomic), Discard, Leave; recovery of .aside files; remove_if_second_copy and put_back; restore without hard links (publish_new_reserved).
- Files in the old folder written by every released build: v0.2.0 wrote previews with a plain std::fs::write (not atomic), v0.2.1 onward with write_atomic; flat layout and sharded layout; damaged and cut-short ones; reservation files; the write probe of earlier builds.
- Callers: library.smartPreviewsLocation from Settings > Performance, CLI, control channel, MCP; the same-file branch in cmd/previews.rs. Web: no file system.
- Two sessions on one folder (recovery vs. publish), crash between rename aside and put-back, volume without hard links, network share by another host name, Windows rename semantics.
Compared with the author's list: theirs covers every rename/write/delete site. It is missing the "files older builds wrote" row, and that row is where the finding below comes from.

Findings

1. P2, a person's own cut-short smart previews are now reported at every change of folder and never moved or deleted. crates/engine/src/smart.rs:851-855 (held: head != MAGIC -> not ours).
Scenario: a library used with v0.2.0 (tag of 2026-10-05). Its build step was `std::fs::write(&path, b)` (v0.2.0 crates/engine/src/cmd/previews.rs:133). A full drive, a crash or a pulled drive leaves `<32 hex>.lcsp` empty or shorter than 6 bytes, and v0.2.0 counted it as built (`path.exists()`). Today: files()/scan still lists it (preview name), so stats counts it and the folder never reads 0. Settings therefore always asks Move/Leave/Delete. Move and Delete then keep it and put "... is not a smart preview of LightCraft, so it is kept" in failed. Main moved or deleted it. Nothing else removes it (the builder writes the sharded name), so it is reported for ever. The author's report lists exactly this ("cut below 6 bytes ... reported at each change of folder until removed by hand") as intended, and the test move_and_delete_never_touch_a_file_that_is_not_ours (foreign kind 1, the empty file) pins it. The claim in held's doc that MAGIC is something "every build has written" is true only of complete files.
Probe (added locally, not pushed): a flat `a1...a1.lcsp` of 0 and of 3 bytes (MAGIC[..3]), stats == 1, then migrate(Discard). It fails at this head: `len 0: 0 ["...a1.lcsp is not a smart preview of LightCraft, so it is kept"]`. By reading main, main removes it (plain remove_file).
Fix at the cause: in held(), a regular file with a preview's name whose bytes are a proper prefix of MAGIC (len < MAGIC.len(), MAGIC.starts_with(head), empty included) is Held::Damaged. It is our name and has no content that could be someone else's. Data of any other kind stays "not ours". This also lets recovery replace such a file with a complete preview set aside, which is right. Change foreign kind 1 to non-prefix bytes (or keep the empty file as an "ours, damaged" case), and add a test for an empty and a 3-byte preview under Move and Delete (moved/removed, not in failed), plus recovery over one.

Root cause
- Reported fault (PRRT_kwDOU1ac_M7JQY_G): recovery renamed a preview set aside over a readable file that was not a preview. My own reading of d69c1c692 matches the author's: each step judged the file it replaced by its own test (is_complete, destination, starts_as_preview, the name only, or nothing), and "not complete" was taken to mean "ours and damaged". The new held() is one rule, used by every rename/overwrite/delete site: the aside file, the name in recover, the Move source and destination, the Discard source, and the put-back through restore. I checked each call site. Recovery, Move and Delete can no longer reach the reported fault by another path or order. Apart from the one gap below, this removes the cause and does not just stop the reported symptom.
- That gap is in the rule itself. It decides ownership by content (MAGIC). A file of ours cut short before its first 6 bytes can't carry that content, so the rule refuses it (finding 1). This is the same mistake turned the other way: "not complete" used to mean "ours", now "too short to show MAGIC" means "not ours". The fix belongs in held(), not at the callers.
- Reservation without hard links (publish_new_reserved writes MAGIC only): held() calls it Damaged, and recover replaces it only with a complete aside copy. A crash at each point leaves either the aside copy or the reservation that recovery recognises. Sound.
- check_writable (f962a20a4): it never opens or removes a name it did not create, and the first name is the one earlier builds used. A leftover probe from a crash is kept, as on main for other pids. After 16 taken names it reports "not writable". That only happens with 16 leftovers for one pid, so it is fine.

Regression pass (inputs whose result differs from main)
- Folder chosen again by a recognised other name (same_file): only the name is saved, handled 0 (main deleted every preview with Move/Delete). Intended (#6896).
- Folder reached by an unrecognised other name: a preview is removed only after the rename-aside proof; on an unreadable destination it is kept and reported. Intended.
- Flat `.lcsp` without a 32-lowercase-hex name: no longer counted, moved or deleted. No released build wrote such a name (all wrote {:032x}). Intended.
- Preview name, regular file, starts with MAGIC, damaged: moved or deleted as on main. Same.
- Preview name, 6 bytes or more, not MAGIC (foreign data): kept and reported (main moved/deleted). Intended.
- Preview name, empty or a prefix of MAGIC (our cut-short file): kept and reported for ever (main moved/deleted). Finding 1.
- Preview name, regular file we can't open or read (permission, I/O): kept and reported (main deleted it on Delete). Acceptable, because the error is reported and is not permanent.
- Move onto a destination that is foreign, a link, a folder or unreadable: both kept, reported (main replaced a damaged-looking one). Intended.
- Move onto a complete copy: src removed only after the proof (main removed it at once). Intended.
- Leave: now also runs recovery of .aside files and can return failed entries (main returned (0, [])). Intended, new files only.
- Invalid `existing` with the same folder by another name: now an error (main accepted any name when new_dir == current string-equal; the string-equal early return is unchanged). Intended.
- Cost: Move and Delete read the header plus 2 bytes of each preview (main read none on Delete). This is on the window's thread as on main. Small; noted.

Nits
- smart.rs:836-843 doc of held: "starts as every smart preview does ... which every build has written". Reword with finding 1.
- A preview a crash left aside is only recovered at the next change of folder. Until then stats doesn't count it, and its bytes stay in the folder while the photo's preview is rebuilt. Nothing is lost and the next change of folder removes the spare. Worth a line in the docs or a recovery at library open later.

Outside reader's pass
- migrate on the UI thread: as on main (performance.rs), now with small reads. No success after partial work: every kept file is in failed and done counts only real moves/removals. Nothing else found: no value saved by one path and used unchecked by another, no reply built from the current state, no delayed clean-up, no second job on one folder, no fixed waits in tests.

Hygiene: no CRLF, no scratch files, no other vendors' names in new prose or commits, docs/whats-new.md text matches the code apart from finding 1 (it promises our own previews are moved/deleted; the cut-short ones are not).

Checks run (RUST_TEST_THREADS=2, at f962a20a4)
- cargo test -p lightcraft-engine --lib (catalog fault-injection on) -- smart previews: 175 passed.
- cargo test -p lightcraft-catalog --lib -- safe_file: 26 passed.
- Local probe test for finding 1: fails as described (removed afterwards, nothing pushed to the PR branch).
- cargo clippy -p lightcraft-engine -p lightcraft-catalog --lib --tests -- -D warnings: clean.
- cargo fmt --all --check: clean.
Not run: wasm check (std::fs only, smart.rs migrate code is native), cargo xtask ci, the full engine suite, Windows/macOS, a real network share, reverting the new tests (the author reports the reverted runs; not repeated here), and the probe on main (main's Discard is a plain remove_file, by reading).
