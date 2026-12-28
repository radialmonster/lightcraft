# 1425-w2 report

Branch claude/1425-w2 = claude/1425-w1 (3487a7b9d2f4bf0c2548217d14c089ae9bf0a07c) + one commit.
Head: f7e20a97f84541278ccd1ef91d2fa3a0abce1222. Base: 3487a7b9d. No merge of main.

## Root cause
Symptom (review finding 1): one library photo whose file can't be looked at (share down, ENOTCONN, EPERM) turns every Move into a Copy and refuses every Import Anyway tick, even for unrelated files.
- Why: thorough find returned CantTell whenever nothing matched and `self.unreadable` was true (w1 known.rs:334).
- Why: `unreadable` was one library-wide bool, set by ANY record whose identity read failed (w1 known.rs:315).
- The decision: "a record can't be looked at" was stored as "any file may be that one", dropping WHICH record it was, so the lookup could not ask whether that record could be the asked file.
Other symptoms of the same cause, closed by the same change: the tick refusal (tell_anyway, job.rs:1412) and the Move keep (note_sources_in_use, job.rs:1397) are the same lookup.
Fix: keep the indices of unreadable records (with the catalog's Photo::file_size carried on KnownFile) and count them in one place, may_be_unreadable: a record could be the asked file when its recorded size equals the asked file's size, the size is unknown (0, or the asked size can't be read), or the file names are equal ignoring case. Ruled out only when size and name both differ. The asked file's size is read once per lookup, only when unreadable records exist; no reads for library records.
An ordinary way the same file is ruled out by both: the photo was reached through a link of another name AND its bytes were rewritten by another program since the library recorded its size (the app's own metadata writes update file_size, lib.rs:294). Rare; noted, not handled.
Note 1 of the review: io::ErrorKind::Unsupported maps to NoFileSystem only under cfg(target_arch = "wasm32"); elsewhere it is Unreadable. The variant stays (the test stand-in uses it on native), with an expect(dead_code) outside test/wasm. The dead arm `Unread::NoFileSystem if record` (resolve() already turns it into Logical) is removed.
Earlier rounds: w1 removed the Option that hid the reason; this round removes the bool that hid which record. Both are one rule in one place.

## Neighbour list
- KnownFiles::find thorough: Move sources (job.rs:1397), ticked files (job.rs:1412): changed.
- find label lookups (review): not affected, they never reach the check (thorough only).
- one_file, RestorePaths::contains: not affected (no use of the unreadable list).
- names_only check: unchanged, same condition order.
- KnownFile construction: only known.rs (note, list_library); grep of the whole repo for KnownFile {, Unread::, NoFileSystem, .unreadable found no other users, cfg(windows)/macos/wasm included.
- wasm32: Unsupported still NoFileSystem -> Logical; no record is Unreadable there; wasm check run.
- Windows not(unix) read: errors go through From<io::Error>; Unsupported there now Unreadable (the review's ask).

## Tests
- import::known::tests::an_unreadable_record_counts_only_when_it_could_be_the_asked_file: other name + size +1/-1 -> Ok(empty); same size other name -> CantTell; unknown size -> CantTell; same name (other case) other size -> CantTell; 50 unrelated -> Ok(empty).
- tests::import_move::an_unrelated_unreadable_library_photo_leaves_a_move_and_a_tick_as_they_are: through library.import, the source is removed (no keep) and a ticked copy is imported anyway, with an unrelated no-identity record in the library.
- w1 tests unchanged and passing.
Without the fix (w1 known.rs): both new tests fail. Half-right versions tried, each fails the unit test: no name rule; no size rule; no unknown-size rule.

## Checks
Ran: cargo fmt --check (engine); cargo +stable clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); engine lib tests filtered `import`: 662 passed, 1 ignored, RUST_TEST_THREADS=2; cargo check --target wasm32-unknown-unknown -p lightcraft-engine: passes, 19 warning lines, same count as the base.
Not run: desktop app/ui-egui clippy (no file there changed), full engine suite, cargo xtask ci.

## Thread replies
- PRRT_kwDOU1ac_M7Jf9Ag: Fixed. A failed identity read now says why, and on a host without a file system (the web build) the path is its own identity, so web/<digest>/b.png is told apart from web/<digest>/a.png by its logical path and the tick is followed. On desktop an "unsupported" answer from the disk is treated as a file that can't be looked at, not as a logical path. Tests: a_browser_stored_original_ticked_to_import_anyway_is_imported, a_browser_stored_original_is_told_by_its_logical_path.
- PRRT_kwDOU1ac_M7Jf9Cx: Fixed. A catalog record whose file is there but can't be looked at (Local ones included) now makes the thorough lookup "can't tell" when it could be the asked file: its recorded size is that file's (or unknown), or the file names match. The Move then keeps the source with the existing reason. An unrelated unreadable record (another name and size) changes nothing, and a record whose file is simply missing changes nothing. Tests: a_record_whose_file_cant_be_looked_at_makes_a_thorough_lookup_cant_tell, an_unreadable_record_counts_only_when_it_could_be_the_asked_file, an_unrelated_unreadable_library_photo_leaves_a_move_and_a_tick_as_they_are.

## Changed sentences
What's New: "When that can't be told (the drive gives no file identity, or the folder of a library photo of that size or name can't be looked at), a Move keeps the original and a ticked file is not imported anyway."
types.rs doc: "One whose file identity can't be read, or that of a library photo of its size or name, can't be told apart, so it is not imported anyway."
PR text, replace the w1 sentence with: "A file identity that can't be read says why: nothing there (not the file), can't be looked at (can't tell when that library photo could be the file, by size or name, so a Move keeps its source and a tick is not followed), or no file system (the web build only: a stored original is told by its logical path)."

## New issues
- A link of another name to a library photo rewritten outside the app since its size was recorded, under an unreadable folder, is ruled out (known.rs may_be_unreadable). PR-only code; main has no such check.
- From w1, still open: names_only leaves out Local records while unreadable counts them (known.rs:313). PR-only.
