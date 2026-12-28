# 1425-w1 report

Branch claude/1425-w1 = PR head 9aa84dc3dc13eded357deb3a1e92adbac144a51a + one commit.
Head: 3487a7b9d (LR-IMP-DUPLICATES: tell "missing", "unreadable" and "no file system" apart in a file's identity). Base: 9aa84dc3dc13eded357deb3a1e92adbac144a51a. No merge of main.

## Root cause (one cause for both findings)

Finding 1 (job.rs:1650, Import Anyway of a browser original): web/<digest>/b.png ticked, same bytes as library photo web/<digest>/a.png, is skipped as a content duplicate.
- Why: tell_anyway (job.rs:1412) gets CantTell, so `anyway` is cleared. Evidence: new test a_browser_stored_original_ticked_to_import_anyway_is_imported fails without the fix with `"duplicates":[{"path":"web/abc/b.png","reason":"content"}]`.
- Why: KnownFiles::find (thorough) returned CantTell as soon as the path had no canonical key (old known.rs find(): `let Some(key) = ... else { return if thorough { Err(CantTell) } ... }`), and FileIdentity::of returned None for it. On the web build every fs call fails with ErrorKind::Unsupported.
- Why (the decision): FileIdentity::of returned Option, folding every failure into one "None". "There is no file system here, the path is a logical name" became the same answer as "can't be read".
Finding 2 (known.rs:258, Move source and an unreadable catalog alias): a Local record at a symlinked path whose parent became unreadable; the photo Move-imported through its real path; the source was removed.
- Why: thorough find returned Ok(no match), so note_sources_in_use (job.rs:1395) noted no record and the Move went ahead.
- Why: the loop over known files (old known.rs:258 `if let Some(id) = self.read_identity(&file)`) skipped a record whose identity read failed, the same as if no file were there. Its key also failed (FileKeys::key -> None), so nothing matched.
- Why (the decision): the same Option. "Nothing at that path" (it can't be the asked file) and "something there we can't look at" (it may be) were one answer.
One rule covers both, as the brief asked: a failed identity read now says why (known::Unread: Missing, Unreadable, NoFileSystem; mapped from io::ErrorKind NotFound/NotADirectory, Unsupported, anything else). known::resolve is the one place that turns NoFileSystem into FileIdentity::Logical(normalized path), so a browser original has an exact logical identity. Missing stays "no file at hand". Unreadable on a library record (browsed included) makes a thorough lookup CantTell when nothing else matched, through the same check already used for names-only volumes. A Move then keeps the source (existing keep-source outcome, "whether a library photo uses it could not be told").
Other symptoms of the same cause, closed too: a ticked disk file whose library twin sits under an unreadable folder was imported anyway (a second record of the same file); on the web, Restore's RestorePaths::contains always said "can't tell" for a browser path (now compares logical paths; relink of a trashed photo is not reached on wasm: trashed_file_differs returns false there).
Earlier rounds (d7 to d10 plus the review): each one widened the set of ways to reach one file. This round is about the answer when the question can't be asked, and it removes the Option that hid the reason instead of adding a flag per case.

## Neighbour list
- KnownFiles::find thorough (tick, Move source before the save): changed.
- KnownFiles::find label (review, unticked content-known file): not affected; still returns nothing for a path without a key and reads no identity for a one-link file (test a_record_..._cant_tell checks the label still answers Ok(empty)).
- one_file (Move source after the save, commit.rs source_user): not affected; it starts from file_key, which is None for an unreadable or logical path, so the source is kept as before.
- RestorePaths (job.rs:155-225): add/for_batch/contains use FileIdentity::of / identity(.., read); Logical on wasm, unchanged on disk.
- originals.rs FileIdentity: a different private type, not affected.
- Windows (cfg(not(unix)) branch of FileIdentity::read: canonicalize error mapped through From<io::Error>), macOS (unix branch), wasm32 (Logical): all read against the new form; wasm check run.
- Searched the whole repo for FileIdentity::of, FileIdentity::read, known::identity, without_identities, stand_in: only engine import/known.rs, known/tests.rs, import/job.rs.
- CLI/control/MCP reach this only through library.import; their text already says a file that can't be told apart is not imported anyway (unchanged).

## What changed
- crates/engine/src/import/known.rs: Unread enum and From<io::Error>; FileIdentity::Logical; FileIdentity::read (raw, with reason) and of = identity(.., read).ok(); resolve(); KnownFiles.unreadable; find() proceeds without a key on a thorough lookup and counts an unreadable record's file as can't tell.
- crates/engine/src/import/job.rs: RestorePaths::contains reads through FileIdentity::read (signature).
- crates/engine/src/import/types.rs, docs/whats-new.md: one sentence each.
- tests: known/tests.rs stand_in now gives Unread (`no-identity` = Unreadable, `web/...` = NoFileSystem).

## Tests (one per finding, plus a unit test of the rule)
- import::tests_known::a_browser_stored_original_ticked_to_import_anyway_is_imported (finding 1, through library.import).
- import::known::tests::a_browser_stored_original_is_told_by_its_logical_path (finding 1, rule).
- import::known::tests::a_record_whose_file_cant_be_looked_at_makes_a_thorough_lookup_cant_tell (finding 2; Local and library records; a missing record changes nothing).
Without the fix (Logical mapping and the unreadable check removed): all three fail. Half-right versions tried: keeping the early CantTell for a path without a key (both browser tests fail); counting only non-local records as unreadable (finding 2 test fails on the Local case). Not separately tried: treating Missing as Unreadable (masked by the previous variant in the same run).
Existing suites: engine lib `import` filter, 660 passed, RUST_TEST_THREADS=2.

## Checks
Ran: cargo fmt; cargo +stable clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (passes, 18 dead-code warnings, the same 18 as the PR head); engine lib tests above.
Not run: clippy of the desktop app and ui-egui (no file there changed), full engine suite, cargo xtask ci.

## Thread replies
- PRRT_kwDOU1ac_M7Jf9Ag: Fixed. A failed identity read now says why, and on a host without a file system the path is its own identity, so web/<digest>/b.png is told apart from web/<digest>/a.png by its logical path and the tick is followed. Tests: a_browser_stored_original_ticked_to_import_anyway_is_imported, a_browser_stored_original_is_told_by_its_logical_path.
- PRRT_kwDOU1ac_M7Jf9Cx: Fixed. A catalog record whose file is there but can't be looked at (Local ones included) now makes the thorough lookup "can't tell", and the Move keeps the source with the existing reason; a record whose file is simply missing changes nothing. Test: a_record_whose_file_cant_be_looked_at_makes_a_thorough_lookup_cant_tell.

## Changed sentences (PR text and What's New)
What's New: "When that can't be told (the drive gives no file identity, or a library photo's folder can't be looked at), a Move keeps the original and a ticked file is not imported anyway. In the browser, each stored name is a file of its own, so a second name of a photo's bytes can be ticked and imported."
PR text, add: "A file identity that can't be read says why: nothing there (not the file), can't be looked at (can't tell, so a Move keeps its source and a tick is not followed), or no file system (the web build: a stored original is told by its logical path)."

## New issues
- Any library record under an unreadable folder now makes every Import Anyway tick "can't tell" in that job (skipped as a content duplicate), even when the record is a browsed one, which a tick would ignore anyway. Conservative; main has no tick. known.rs find(): the unreadable flag is library-wide. A narrower rule would need find to know the caller's filter.
- names_only (known.rs, Windows volumes without ids) still leaves out Local records, while this round counts Local records as unreadable; a Move source whose only twin is a names-only Local record is not kept. PR-only code.
