# 7030-w1: Move checks the copy's own entry, not what a link leads to

Branch claude/7030-w1, head 81dcfba11595060ebdf146031568b6c98305e85d, base d6ee3ecd607e21129b8d635907d20bc2f897265c (PR #7030 head), one commit. No merge of main.

## Finding confirmed
New test a_copy_that_is_a_link_back_to_the_original_keeps_it, run with the fix reverted: fails at
crates/engine/src/tests/import_move.rs:2850 (finish() removed the original although the placed copy was a
symlink back to it). The backup and sidecar forms fail the same way (see half-right runs below).

## Root cause
Symptom: a Move without backup whose placed copy is now a symlink to the original removes the original; the catalog
is left with a dangling link.
- Why does the copy pass? verify_copy (import_move.rs:829 on the base) compared through `fs::metadata(dst)` and
  `same_bytes(src, dst)`, both of which follow the link, so it compared the original with itself.
- Why does the stamp check not catch it? Compared::around / Stamp::of read the entry with no-follow (OnDisk::at(path,
  false), import_move.rs:149), and the unchanged link has the same entry stamp before and after.
- The one decision: "is there a surviving copy?" was decided by the bytes reached through the path, while the
  identity checks were decided by the entry. Two different views of "the destination". Same decision, same mistake,
  in same_backup (backup and each sidecar backup, now import_move.rs:644) and finish_sidecars (now import_move.rs:878).
Other symptoms of that cause: a backup that is a symlink to the original passes backup_compared (NoLink/copy case,
where same_file_identity of copy and backup differs); a sidecar copy that is a symlink to the source sidecar lets the
source sidecar be removed; a copy that is a symlink to another file with the same bytes elsewhere (later deleted) is
accepted. All closed by the one fix.
Fix (one rule, one place): new `surviving_copy(original, copy)` (import_move.rs:1072): the copy's entry read without
following links (Stamp::read, which now records `regular`) must be a regular file, the bytes must match, and the
entry stamp must be the same after the comparison. verify_copy, same_backup (backup and sidecar backups) and
finish_sidecars use it instead of same_bytes. Hard links are one regular file and still count. If the entry can't be
read or isn't regular, it's an Err, and every caller keeps the source. No new flag or second mechanism: the photo's
existing Compared before/after stamps also carry `regular` now.

## Neighbour list
- verify_copy (photo copy): changed.
- backup_compared -> backup_intact -> same_backup (photo backup): changed.
- sidecar_backup_intact -> same_backup (sidecar backups): changed.
- finish_sidecars (sidecar copy before a source sidecar is removed): changed (same mistake).
- Compared::changed_since re-check before remove_file: covered (no-follow stamps; a swap to a link changes the entry).
- place() accepting an existing identical sidecar at dst (import_move.rs:525) and backup_copy() accepting an existing
  identical backup (import_move.rs:610): covered, since nothing is removed until finish_sidecars / backup_compared
  apply the new rule.
- Symlinked sources: not affected, Move already skips them (import/job.rs:1702).
- rollback / remove_written / remove_orphan: not affected, they remove what the import wrote, checked by FileId of the
  entry, never the source.
- Callers commit.rs:1879, 1942, 1949: signatures unchanged.
- Windows: OnDisk::at(no-follow) opens with FILE_FLAG_OPEN_REPARSE_POINT, so a symlink's metadata is not is_file:
  covered by the same code. macOS/other unix: symlink_metadata. wasm32: no platform-specific code added.
- CLI / control / MCP imports: same worker functions, covered.

## Inputs whose result differs from the base
Only: a copy, sidecar copy or backup whose own entry is not a regular file (symlink, junction, other) now keeps the
original; a sidecar copy whose entry is replaced during its comparison now keeps the sidecar. Regular files and hard
links behave as before.

## Tests
- a_copy_that_is_a_link_back_to_the_original_keeps_it (unix): photo copy as symlink -> original kept; sidecar copy as
  symlink -> source sidecar kept; backup as symlink to the original -> backup_compared Err; a real backup and a
  hard-linked copy still let the original go.
- Fails with the fix reverted (line 2850). Half-right versions tried, each fails at its own assertion: old check left in
  verify_copy (2850), in finish_sidecars (2859), in same_backup (2873).

## Checks
- cargo fmt -p lightcraft-engine: clean.
- cargo +stable clippy -p lightcraft-engine --all-targets -D warnings, rustc 1.101.0: clean.
- cargo +stable test -p lightcraft-engine --lib tests::import_move, RUST_TEST_THREADS=2: 77 passed, 1 ignored.
- cargo +stable check --target wasm32-unknown-unknown -p lightcraft-engine: clean (exit 0).
- Not run: full engine suite, desktop app clippy (engine-only change, no signature changed), cargo xtask ci.

## Reply
PRRT_kwDOU1ac_M7Jf9Nd: Done. The copy, sidecar copies and the backup are now judged by their own entry: read without following links, it must be a regular file and the same entry before and after the byte comparison, otherwise the original stays; hard links still count. Test: a_copy_that_is_a_link_back_to_the_original_keeps_it.

## Changed What's New sentence (docs/whats-new.md, Import with Move section)
Added after "...since it was compared, the original stays.":
"A copy, sidecar copy or backup that is only a symbolic link to another file (the original itself, say) doesn't count as a copy either: the original stays."
PR body: add the same sentence where it describes the checks before an original is removed.

## New issues
None found.
