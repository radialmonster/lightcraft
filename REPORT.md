# Review of claude/6885-c1 at 682f8b75c (one commit on PR #6885's head 36808beab)

Verdict: NOT CLEAN (one finding).

## Findings

1. A white balance read by a decode stops every later change from saving on a library whose upgrade was put off.
   crates/engine/src/media/session.rs:942 (also cmd/convert.rs:997-999) now writes every as-shot read with
   file_fact: true, and crates/catalog/src/journal.rs:1422 makes any such op need a format-34 snapshot first.
   When a library opened at an older format can't be upgraded at open (no room for the copy of its files, a snapshot
   it can't write), it goes on log-only (journal.rs:1108-1120). Then the first Kelvin raw whose as-shot read differs
   from the record (a decode, done automatically) makes persist_changes (engine library.rs:1534-1556) try the upgrade,
   fail, and keep the whole queue unsaved with backoff: ratings and edits made after it never reach disk until room is
   found; quitting loses them. On main the plain op appends.
   Proof (probe test, not committed): a Journal opened at format 32 with the snapshot write refused appends
   [SetRating] fine; [SetAsShotWb{file_fact: true}, SetRating] returns Err("save a format v34 snapshot before
   journaling ..."). docs/catalog-persistence.md (new lines) describes exactly this ("the read stays queued with the
   other unsaved changes").
   Fix: follow the omit_deferred_recipes precedent (journal.rs:1362): while behind < 34, clear file_fact on queued
   ops before appending (the record then replays as an older build's write: counted changed, the safe side), or
   refuse only the fact as country codes are. Optionally set file_fact only when the record is Local and at its
   baseline, the only case it changes anything, so ordinary library photos never ask for the upgrade.

## Nits
- journal.rs:1396-1400 (needs_snapshot_for doc list) and the append error text at journal.rs:1448 don't name the
  white balance read, so the user-visible "not saved" reason lists unrelated kinds.
- journal.rs:201-202 comment "(33 is another change's, on main.)" is process prose that goes stale at merge.

## Checked, no finding
- Format 34 vs main: main has VERSION 33 (MASK_EFFECTS_FORMAT_VERSION). The branch is 297 commits behind main; at
  merge VERSION/NEWEST_FIELDS must be the max and the table keep both rows. Note only. An older build refuses a
  format-34 library untouched (journal.rs:884), as for every bump; an open by this build upgrades the library anyway.
- Replay of old logs: records without file_fact replay as main applies them (serde default false); the new catalog
  test fails with the flag ignored (ran it reverted: panics at tests_format_version.rs:2220).
- Undo/inverse: the inverse of a file_fact op keeps the flag, so undoing a Reload moves the baseline back with it.
- Folded record (lightroom_job.rs:442-445, 483-486): one Op::Batch in one append, so a torn tail drops both steps;
  Catalog::apply rolls a failing batch back whole; needs_snapshot_for, omit_deferred_recipes and op_photos (sidecar
  auto-write) recurse into Batch; run_command's log_start/produced still hold (fold starts at log0 >= log_start);
  the take_back Err path runs before any fold. Residual pre-32 country-code save between steps is the author's
  listed follow-up.
- Cached-XMP fix: file_only excludes promoted edited Local photos, stored edits, keep_develop and rows already staged
  by an earlier row, so user edits are kept.

## Checks run
cargo fmt --all --check (pass); cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings
(pass); catalog lib tests, RUST_TEST_THREADS=2 (599 pass); engine lib tests filtered "lightroom local recheck"
(345 pass); new catalog test reverted (fails, as claimed); probe test for finding 1 (fails as described, removed).
Not run: the engine tests for the other two fixes reverted, full engine suite, cargo xtask ci, wasm check, MCP/CLI
e2e, ui-egui, Windows/macOS. No CRLF; no scratch files in the diff.
