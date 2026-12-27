# PR #7012, round d6

Branch: claude/7012-d6
Head: 9f29387d1 (one commit on claude/7012-d5 at bcf1d14fd, no merge of main; upstream merge base ed55d2f8d)

## Root cause
d5 let a match by file identity decide on its own. But an identity does not always belong to one file. On macOS, every empty file on a FAT volume gets the number 999999999 and every empty file on exFAT gets 1, and catalog.lock is always empty. A sector-by-sector copy of a drive keeps the volume serial and the file IDs. So when another program held a library, the refusal could still blame this process.
The deeper cause: a held lock kept no record of which notes its folder could hold. So the refusal couldn't tell "our lock's folder, with a note we couldn't overwrite" from "another file that shares our number".

## What changed (crates/catalog/src/lock.rs)
- `Held` gains `beside: Beside`, set under HELD when the lock is taken:
  - `Nothing`: the lock wrote its own note.
  - `Stale(token)`: it couldn't write its own note, and the note already there has this token (empty if there was no note or it had no token).
  - `Unknown`: it couldn't write its own note and couldn't read what was there, or the path already led to another folder.
- `own_lock` returns every held lock with the same identity (`same`) and every lock of unknown identity (`unknown`).
- `refusal`: a lock in `same` decides when the note is missing, unreadable or has no token, when it carries the lock's own token or the stale token recorded at take time, or when the lock's `beside` is `Unknown`. Otherwise the token check for locks of unknown identity runs, then the d5 rules: a note naming another process gives that note; a note naming this pid and host gives "no one".
- How the stale case is told from the shared-number case: LightCraft writes a note only while it holds the lock. So while this process holds a file's lock, nothing else writes a note into that folder. A note whose token is neither the lock's own nor the one recorded at take time must have been written later, so it belongs to another file's folder. That is certain. Where the note there at take time couldn't be read, nothing is certain, so the answer names this process.
- Logging: a warning without a backtrace, because close_library and a trash lease keep the lock by design. The backtrace is logged only when debug logging is on.
- Message: "This library is already open in this {program} (or was, and a task on it hasn't finished), so it can't be opened a second time."
- Module doc: the sentence "a held file keeps its number, so no other file has it" was false and is gone. It now says that distinct files can share one number (empty files on FAT and exFAT volumes on macOS), that two volumes can carry the same numbers (a sector copy of a drive), and describes the rule above.
- CLI nit: no change. library_error only wraps the first open of a fresh session (main.rs:467, :737, :1012). This process holds no lock then, so InThisProcess can't reach it.

## Identity x note
Same identity (a lock L of this process is on a file with that number):
- L's own note: this process. The note agrees.
- Another process's note: names that process (InUse(note)), as main does. Exception: if L couldn't write its note or read what was there, this process, because it isn't certain the note belongs to another.
- Stale note:
  - L couldn't write its note and this stale note is the one that was there: this process.
  - L wrote its own note: names the note's program, as main does. This folder is certainly not L's.
  - L's `beside` is Unknown: this process.
- Copied note of another of this process's locks (this pid, another token): "a program that can't be identified", by d5's no-match rule. If L is Unknown: this process. A copy of L's own note: this process, since nothing says otherwise.
- Missing, unreadable or tokenless note: this process. The identity decides.

Other known identity (no match):
- Copy of one of this process's notes: "can't be identified".
- Another process's note: names that process.
- Stale note: names its program.
- Copied note: "can't be identified".
- Missing note: "can't be identified".
- A note with the token of one of this process's locks of unknown identity: this process (d5).

Unknown identity: as other identity.

The test an_identity_match_decides_only_when_the_note_agrees_or_tells_nothing checks each pair for all four `beside` values. It also checks two of this process's locks that share one identity.

## Neighbour list
- Callers of refusal and own_lock: only acquire's WouldBlock arm, under HELD. Changed.
- Where Held is built: acquire's Ok arm. Changed: beside is set after the note write, still under HELD. Drop removes the entry by token: not affected.
- engine lock_in (library.rs:677), the check_library probe (library.rs:1020) and the reopen that reuses the lock (1068): not affected, they pass the message on as text.
- close_library and TrashLease (trash_job.rs:54/69), which keep the lock: covered by the new message and log wording. The engine test release_library_lock_removes_the_owner_note still expects InThisProcess and passes.
- CLI library_error, MCP and UI show the text only. The engine test a_library_open_elsewhere_is_refused checks for "already open in", which the message keeps.
- Note writing and removal (write_note, remove_own_note, vouch): not affected. write_note gains a test-only hook, NOTE_UNWRITABLE.
- Windows file IDs and Unix device and inode: covered by the same rule. The web has no identity and no OS lock: not affected.
- Old notes without a token: treated as tokenless, so the identity decides. Covered.
- Threads: beside is computed inside the HELD section, together with the push. The churn tests still pass.
- whats-new: its sentences stay true. No change.

## Tests (crates/catalog/src/tests_lock.rs)
New:
- an_identity_match_decides_only_when_the_note_agrees_or_tells_nothing: unit test of every identity and note pair.
- a_library_another_process_holds_under_a_shared_identity_is_told_by_its_note: end to end. A child process holds B, and a test-only SHARED_IDENTITY gives both lock files one identity.
- a_stale_note_beside_a_lock_that_could_not_write_its_own_is_still_this_process_s: uses the test-only NOTE_UNWRITABLE.
- a_lock_that_could_not_write_its_note_records_the_note_already_there.

Extended: a_lock_of_unknown_identity_is_told_by_its_note_s_token now checks that a note with this pid from another host names that host.

The d5 rule and six half-right versions, each run against the lock tests:
- d5 rule (the first lock with the same identity decides alone): the 3 new end-to-end and matrix tests fail.
- Stale token ignored: the matrix and stale tests fail.
- Unknown treated as Nothing: the matrix test fails.
- Host check dropped: the unknown-identity test fails.
- Only the first lock with the same identity tried: the matrix test fails on two locks sharing an identity.
- A note without a token treated as disagreeing: the matrix test fails.
- A note that couldn't be read at take time recorded as "none": every test passed at first. a_lock_that_could_not_write_its_note_records_the_note_already_there was added and now fails on it.

## Answers that differ from main (open, switch, close, probe)
Every open, switch, close and probe is allowed or refused exactly as on main. Only messages differ:
1. This process holds the library (by any path, same identity), and the note is its own, missing, tokenless or the stale one it couldn't overwrite. New: "already open in this {program} (or was ...)". Main named this process from its note, a crashed program from a stale note, or "another LightCraft program".
2. A reopen or probe while close_library or a trash lease keeps the lock: the same message, and a warning in the log.
3. The holder wrote no note. New: "a program that can't be identified". Main: "another LightCraft program".
4. The note names this pid and host, but no lock of this process agrees (pid reuse, a copied folder). New: "can't be identified". Main named this process.
5. Unknown identity, and the note carries the token of one of this process's locks (a copied note too). New: this process.
6. One file reached under two identities in one process. New: "can't be identified". Main named this process. The module doc accepts this.
Files that share a number (FAT and exFAT on macOS, cloned drives) answer as on main again.

## Checks
Ran, with RUST_TEST_THREADS=2:
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-catalog --lib: 609 passed, 0 failed, 3 ignored.
- cargo clippy -p lightcraft-catalog --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean. It ran before the final wording change, but no engine code changed.
- cargo test -p lightcraft-engine --lib library: 257 passed, 0 failed, 1 ignored, run after the final wording change. An earlier wording broke a_library_open_elsewhere_is_refused; the message now keeps "already open in".
- cargo test -p lightcraft-ui-egui --lib tests::launch_library tests::switch_library tests::library_problem: 77 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-catalog -p lightcraft-engine: builds, with 5 warnings, the same 5 as at bcf1d14fd and none in catalog.

Not run:
- clippy of ui-egui: no ui-egui code changed, and the d5 review found pre-existing failures there under this toolchain.
- The full ui-egui suite (runs out of memory here).
- The full wasm set and cargo xtask ci.
- Windows, macOS, and real FAT, exFAT or network volumes.

## Follow-ups
- From the d5 review: where flock is emulated (some NFS mounts), an Ok try_lock can be on a file whose identity HELD already lists. Pre-existing.

## Replies
Regression review finding 1 (identity match trusted over the note): Fixed in 9f29387d1. A match by file identity now decides only when the note in the refused folder is missing, unreadable, has no token, is the lock's own, or is the stale note that lock found and couldn't overwrite. Any other note was written after this process took its lock and names its program, as on main. The module doc no longer claims a held file's number belongs to no other file.
Regression review nit (error log with backtrace): Fixed in 9f29387d1. It is now a warning, with the backtrace only at debug level, and the message also covers a library whose lock is kept while a task on it finishes.
d5 review nit 2 (CLI advice): no change. library_error only wraps the first open of a fresh session, where this process holds no lock.
d5 review nit 3 (host condition untested): Fixed in 9f29387d1. A test now checks that a note with this pid from another host names that host.
REVIEW: An identity match no longer overrides a readable owner note written after the lock was taken, so libraries whose lock files share a number (FAT and exFAT on macOS, cloned drives) are named as on main again. Catalog, engine library and ui-egui library tests, fmt, clippy and the wasm check pass.

## PR body
Replace the sentence about telling this process's lock by the locked file with:
"A refused open is matched against the locks this process holds by the lock file's identity. Some systems give distinct files one number (empty files on FAT and exFAT volumes on macOS, or a sector copy of a drive), so a match counts only when the owner note in that folder agrees with the lock or tells nothing. A note written after the lock was taken names who has the library open, as before."
Add: "When this process refuses its own library (for example while a task on a library it just left is finishing), it logs a warning rather than an error."
