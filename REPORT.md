# PR #6885, round c2

Branch claude/6885-c2, head d09524f2b, base 682f8b75c (claude/6885-c1; one commit on top, not rebased).

## Review of c1 settled
Finding 1 (a decode's white balance read stops every later change saving on a library whose upgrade was put off):
real. Root cause: the read's file_fact op made needs_snapshot_for ask for the format 34 upgrade; with the snapshot
unwritable the whole queue stayed unsaved. Fix, following omit_deferred_recipes: new Journal::omit_deferred_file_facts
(crates/catalog/src/journal.rs) clears file_fact on queued SetAsShotWb/SetSourceWb ops (recursing into Batch) while the
library is behind format 34, after letting an in-flight upgrade snapshot finish; persist_changes
(crates/engine/src/library.rs) calls it next to omit_deferred_recipes. The live catalog keeps the moved baseline for
the next snapshot; a reopen before the upgrade replays the read as an older build's write (record counted changed,
the safe side). The needs_snapshot_for arm stays as a guard for any other append path. The optional "set file_fact
only for Local records at baseline" was not done (not needed for the fix).
Nits: the needs_snapshot_for doc list and the append error text now name the white balance read; the
"(33 is another change's, on main.)" comment is removed. docs/catalog-persistence.md no longer says the read stays
queued; it says the read is saved as a plain write until the library is at format 34.

## Tests (each fails with omit_deferred_file_facts made a no-op; run, then restored)
- catalog a_white_balance_read_saves_as_a_plain_write_while_the_upgrade_is_deferred: format 32 library, snapshot
  refused; [Batch[SetAsShotWb file_fact], SetRating] appends and reopens with both. Without the fix: needs_snapshot_for
  is true, so append would fail.
- engine tests::persist::a_white_balance_read_does_not_hold_back_saves_while_the_upgrade_is_deferred: session on a
  format 32 library with snapshots failing; a decode-style read then a rating persist and reach disk; the live record
  stays untouched after the read. Without the fix: persist returns NotSaved.

## Checks
Ran: cargo fmt --all --check; cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings (pass);
catalog lib tests, RUST_TEST_THREADS=2 (600 pass, 3 ignored); engine lib tests filtered persist, lightroom, media::,
recheck, journal, local, RUST_TEST_THREADS=2 (486 pass).
Not run: full engine suite, cargo xtask ci / --quick, wasm check, MCP/CLI e2e, ui-egui, Windows/macOS.

## Follow-ups
Unchanged from c1: the pre-format-32 country-code upgrade between the import's two steps; renumber format 34 at
merge if main takes it (main has 33).

## Replies (one per thread of threads/6885.md; still true after this round)
PRRT_kwDOU1ac_M7JDg8M: Fixed. When a photo's settings came only from its file (added by this import, or browsed and untouched), a cached packet that carries develop settings now starts from the photo's import look, so the file's other sliders are dropped. New test with disjoint file and packet sliders, no develop text, for a new import and a browsed record.
PRRT_kwDOU1ac_M7JDg8P: Fixed. The file step and the catalogue step now go to the library's log as one record, so a cut-short save keeps both or neither. New test cuts the last log record, reopens and retries: the catalogue's settings win, nothing reported preserved. Remaining gap: a pre-format-32 library upgrading for a country code mid-import; noted as a follow-up.
PRRT_kwDOU1ac_M7JDg8S: Fixed as suggested. The WB ops now carry an explicit file_fact flag (catalog format 34); only flagged ops move the baseline, and older records replay as before, matching their snapshots. Decode and Reload write the flag. While a library's upgrade to format 34 is put off, the read is saved as a plain write, so every change still saves. New tests compare old and new log and snapshot states, and a library whose upgrade is deferred.

## PR body changes
In the c1 body's third bullet, after "...the same whether its log or its snapshot holds the change." add:
"While a library's upgrade to that format is put off (no room for a copy of its files), the read is saved as a plain
write, so every change still saves; until the upgrade, a reopen counts the photo as changed."
In the Tests paragraph add: "a white balance read on a library whose upgrade is deferred, followed by another change."
Checks run paragraph: fmt, clippy -D warnings (catalog, engine), catalog lib tests, filtered engine lib tests; the wasm
check was not rerun this round.
