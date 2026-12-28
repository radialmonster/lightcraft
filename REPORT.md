Reviewed: f7e20a97f84541278ccd1ef91d2fa3a0abce1222
Verdict: CLEAN

Review of #1425 at claude/1425-w2: w1 (3487a7b9d) + w2 (f7e20a97f), judged together against 9aa84dc3d (CLEAN) and the w1 review's finding 1.

Neighbour list (mine, before the author's): KnownFiles::find thorough for every Move source (job.rs:1397) and every ticked file (job.rs:1412); label lookups (non-thorough, never reach the check); one_file / RestorePaths::contains (no use of the list); KnownFile built only in note and list_library; FileIdentity::of/identity callers (Unsupported now Unreadable on native = CantTell, as at 9aa84dc3d); wasm (Unsupported -> Logical, no record ever Unreadable, so may_be_unreadable never reads the disk); Windows not(unix) read via From<io::Error>. Same as the author's.

Regression pass (inputs whose answer differs from w1): a thorough lookup with an unreadable record whose recorded size and name both differ from the asked file now answers Ok (w1: CantTell) - intended, it is the w1 finding. On native, an Unsupported error is now CantTell instead of a Logical identity - intended (w1 note 1), equal to 9aa84dc3d. Everything else (missing records, names_only, readable records) answers as in w1.

Brief question: do records normally have a file size? Yes. Imports and browsing (browse.rs:48 goes through the same import with local: true) set Photo::file_size from the probe of the whole file (commit.rs:1242, files/fs.rs:91, probe.rs bytes.len()); the app's own metadata writes update it (lib.rs:294) and sync re-reads a changed size (sync.rs:796). 0 is left only on records made from another catalog's rows while their file was offline (lightroom_catalog.rs:1947), plus demo/test data. So 0 is not common and the w1 finding does not come back through it.

## Findings
None blocking.

## Root cause
The w1 fault came from storing "a record can't be looked at" as one library-wide bool, which lost which record it was. w2 keeps the indices and asks, in one place (known.rs may_be_unreadable), whether that record could be the asked file, by recorded size or name; that removes the cause rather than adding a per-caller exception. The remaining miss (another name AND rewritten outside the app AND unreadable) is the accepted rare case, and the size check is one metadata call per thorough lookup only when unreadable records exist.

## New issues (not blocking, PR-only code)
- Repeated camera file names keep Move sources while a library share is unreachable. A person whose library has photos on a share that answers with an error (sshfs ENOTCONN, CIFS server down, EPERM) and that holds many camera-named files (counter wrapped past 9999, or two bodies of one make) Moves a card kept under its camera names: every card file whose name matches any unreadable record (case aside) is kept, with the "could not be told" reason, though its size differs. Should: keep only files that could really be that photo. known.rs may_be_unreadable (the name arm). Main has no such check. Safe direction (nothing removed or lost), per file, and only while the share fails; dropping the name arm would lose the maintainer's folder-link case when the file was rewritten outside the app, so it is a trade-off to decide, not a defect.
- Offline records from another catalog's rows have file_size 0 and count against every asked file while their folder answers with an error other than "not found" (lightroom_catalog.rs:1947, known.rs may_be_unreadable). Rare; safe direction.
- From w1, still open: names_only leaves out Local records while unreadable counts them (known.rs:313).

## Notes
- docs/whats-new.md and types.rs:103: the changed lines are longer than their neighbours' wrap width.
- Reply texts are true of the code: PRRT_kwDOU1ac_M7Jf9Ag (wasm: Unsupported -> Logical; native: Unreadable) and PRRT_kwDOU1ac_M7Jf9Cx (unrelated = other name and size changes nothing; missing changes nothing; same size, unknown size or same name -> CantTell, the Move keeps the source).

## Checks
Ran (rustc 1.101.0 stable, after rustup update): cargo fmt --check -p lightcraft-engine clean; cargo clippy -p lightcraft-engine --all-targets -D warnings clean; engine lib tests filtered import::known and tests::import_move, RUST_TEST_THREADS=2: 54 passed, 1 ignored. Reverted known.rs to w1 with the new tests kept: both new tests fail.
Not run: wasm check, desktop app / ui-egui clippy (no file there changed), full engine suite, cargo xtask ci.
