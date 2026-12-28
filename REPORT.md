Reviewed: 3487a7b9d2f4bf0c2548217d14c089ae9bf0a07c
Verdict: NOT CLEAN

Review of #1425 at claude/1425-w1. This covers the one commit 3487a7b9d on top of 9aa84dc3d (judged CLEAN by the d10 review), against the threads of 2026-12-28: PRRT_kwDOU1ac_M7Jf9Ag (browser originals) and PRRT_kwDOU1ac_M7Jf9Cx (Move source with an unreadable catalog alias).

Neighbour list (made before reading the author's report): KnownFiles::find thorough, called for every Move transfer (job.rs:1397 note_sources_in_use) and for each ticked file (job.rs:1412 tell_anyway); find label lookups (review, content-known files); one_file (Move after the save); RestorePaths::contains (job.rs:214); the wasm build (std::fs returns Unsupported); the Windows not(unix) read (open + canonicalize); and other callers of FileIdentity::of. The author's list matches this one.

## Finding 1 (blocking): one unreadable library photo turns every Move into a Copy and refuses every tick
known.rs:315 sets `unreadable` for ANY library record (browsed ones included) whose identity read fails with anything other than NotFound/NotADirectory. known.rs:334 then returns CantTell for every thorough lookup that found no match. Every Move source is asked thoroughly (job.rs:1397), so every source is kept, and every Import Anyway tick is refused. This holds even when the imported file has nothing to do with that photo.
Probe (a test added locally and not pushed): a library photo no-identity/DSC_9999.nef with different name and bytes, and a source card/IMG_0001.jpg. find(source, true) == Err(CantTell). It passes on this head, so the probe confirms the behaviour.
How a person gets there in normal steps. Errors map to Unread::Unreadable through std's ErrorKind (anything not NotFound/NotADirectory/Unsupported):
- Windows: a card-reader drive letter with no card in it (error 21 ERROR_NOT_READY, Uncategorized); a share dropped mid-session (64 ERROR_NETNAME_DELETED, Uncategorized); network down (1231, NetworkUnreachable; 1222 ERROR_NO_NETWORK, Uncategorized). Errors 53 ERROR_BAD_NETPATH and 67 ERROR_BAD_NET_NAME map to NotFound, which is Missing and harmless.
- Linux: an sshfs/FUSE mount whose connection dropped (ENOTCONN, NotConnected); a stale NFS handle (ESTALE); a CIFS/NFS server that is down (EHOSTDOWN/ETIMEDOUT/EIO).
- macOS: EPERM on a privacy-protected folder (PermissionDenied); EIO from a failing disk.
- An unplugged USB drive whose mount point is gone gives NotFound, so it is harmless.
So a user who has browsed one folder on a NAS share and then Moves a card while the NAS is off gets every source kept (Move acts as Copy, with the reason "could not be told"). They also cannot tick Import Anyway for any file. At 9aa84dc3d both worked. No file is lost, but ordinary imports are worse than at 9aa84dc3d, which the brief makes NOT CLEAN.
Smallest rule that keeps the maintainer's case: record only the unreadable records (indices), and answer CantTell only when one of them could be the asked file. Use the catalog's Photo::file_size: the record's file_size equals the asked file's size (one metadata call on the asked file, which can be read), or the record's file_size is 0 (unknown). The same file has the same byte count, so the maintainer's symlink-alias case (same file, real path) still gives CantTell and the source is kept. An unrelated offline photo almost never has the exact size of a card file. Do not match by file name: a file-level link can have another name. A content-key rule would need the job's hash passed into find. Size needs no new API. Test: the probe above must answer Ok(empty), and the existing a_record_whose_file_cant_be_looked_at test (same bytes) must still answer CantTell.

## Root cause
The commit finds the right cause for both threads: FileIdentity::read folded "nothing there", "can't look" and "no file system" into one None. It splits them into Unread instead of adding a per-case flag, and one rule (resolve) covers both threads. For thread 2, however, it turns "a record can't be looked at" into a library-wide flag rather than "this record can't be ruled out as the asked file". That widens the answer past the question asked, so the fix overshoots rather than hiding a symptom. The fix belongs at the point where the flag is set (known.rs:315): keep which records were unreadable, and let the check at known.rs:334 count only those that could be the asked file.

## Notes (not blocking)
- known.rs:44 maps every io::ErrorKind::Unsupported to NoFileSystem, which resolve() turns into a Logical identity (identity = path string), on desktop too. On native, stat or canonicalize returning ENOSYS/EOPNOTSUPP or ERROR_CALL_NOT_IMPLEMENTED would make two spellings of one file "different files" where the answer used to be CantTell. That is rare, but it is the direction that can remove a file a photo uses. The maintainer asked to "reserve native file-identity checks for disk paths". Map Unsupported to NoFileSystem only under cfg(target_arch = "wasm32"), and to Unreadable elsewhere.
- known.rs:315: the arm `Err(Unread::NoFileSystem) if record` is dead, because read_identity goes through resolve(), which turns NoFileSystem into Ok(Logical).
- The author's "New issues" already lists finding 1 as a follow-up. REVIEW.md says code this PR adds is a finding, not a follow-up.

## Reply texts in the author's report
- PRRT_kwDOU1ac_M7Jf9Ag: true of the code. On wasm, std::fs gives Unsupported, resolve() gives Logical, and the tick is followed. Tested by a_browser_stored_original_* (pass).
- PRRT_kwDOU1ac_M7Jf9Cx: true for the maintainer's case. It leaves out that any unrelated unreadable record now has the same effect on every Move (finding 1).

## Checks
Ran with rustc 1.101.0 stable on Linux:
- cargo fmt --check -p lightcraft-engine: clean.
- cargo test -p lightcraft-engine --lib import::known: 11 passed, the probe included. RUST_TEST_THREADS=2.
- import::tests_known and clippy -D warnings --all-targets for lightcraft-engine: tests_known 8 passed; clippy clean (on the unmodified head).
Not run: the wasm check, the desktop app and ui-egui (no file there changed), the full engine suite, and a reverted run of the author's tests (the d10 review and the author covered that).
