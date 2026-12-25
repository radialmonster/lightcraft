# PR #6934 (Fixes #6896): review findings

Branch: claude/6934-r1, head 7de094187, one commit on the PR head 4824afb28 (not rebased).
Files: crates/engine/src/smart.rs, crates/engine/src/smart/tests.rs, docs/whats-new.md.

What changed
- New helper `occupied(status)`: Ok(true) when a path has something there, Ok(false) only for
  NotFound/NotADirectory, any other error returned. Used wherever the code asked "is anything there".
- remove_if_second_copy: destinations are checked with `occupied(metadata(..))` (follows links, like
  try_exists, but NotADirectory also counts as missing, matching the open rule); an error keeps the
  preview and is reported. If `<preview>.aside` is already taken, the preview stays and an
  AlreadyExists error is reported; nothing is renamed over it. The proof open is
  `read_file::open_regular` (non-blocking, regular files only): a FIFO, socket or folder there is an
  error, renamed back and reported; still only NotFound/NotADirectory proves "same file".
- scan: in a shard folder, `*.lcsp.aside` counts as set aside only with the same 32-hex name that
  starts with the shard, as ordinary previews there. The top level keeps any `*.lcsp.aside`, matching
  legacy previews, which are any `*.lcsp` there.
- Recovery in migrate: a rename back that fails, or a name that can't be checked, goes into `failed`;
  a name taken again keeps the file aside (not renamed over either file).
- Move: after a successful rename the preview counts as moved only when its old path is reported
  missing (an error checking it is reported, not counted).
- docs/whats-new.md: no longer says a preview is removed only once a separate copy is proved.

Tests (smart/tests.rs) and revert checks (each fix reverted alone, RUST_TEST_THREADS=2)
- only_our_set_aside_previews_are_recovered_and_none_is_overwritten: a non-hex and a wrong-shard
  `.aside` file are left alone; a preview whose aside name is taken is kept and reported, and the
  earlier aside file keeps its bytes. Finding 1 reverted: fails (done 2: the strangers were renamed
  back and deleted). Finding 4 reverted: fails (done 1, no failure: the earlier aside file was
  overwritten and the preview deleted).
- a_failed_recovery_is_reported (unix): an aside file in a read-only shard can't be renamed back;
  migrate reports it. It checks nothing as root (root renames anyway), so it was run as `nobody`:
  passes with the fix, fails reverted (left (0, 0), right (0, 1)).
- an_unreadable_destination_is_reported_not_taken_for_the_same_file, extended with a self-looping link
  (checkable as root) and a FIFO from `mkfifo`, with migrate run on a thread under a 60 s guard.
  Finding 3 reverted: fails (done 1: the preview behind the looping link was deleted). Finding 5
  reverted: fails at the guard (migrate blocked opening the FIFO).
- With the fix all three pass as root and as nobody.

Checks run (RUST_TEST_THREADS=2): cargo fmt --all --check; cargo clippy -p lightcraft-engine
--all-targets -D warnings; cargo test -p lightcraft-engine --lib (4124 passed, 12 ignored);
cargo xtask layers; cargo xtask wasm (after rustup target add wasm32-unknown-unknown; exit 0,
warnings only in files not touched).
Not run: xtask ci --quick, roots, assets, parity; ui-egui, mcp and cli tests; Windows and macOS;
a real network share.

Replies to the findings
1. Agreed. A shard folder now takes only `<32 hex starting with the shard>.lcsp.aside` for a set-aside
   preview, the same check as previews there.
2. Agreed. A failed rename back, or a name that can't be checked, is now in `failed`.
3. Agreed. Destinations are checked with a status call that tells missing from unreadable; an error
   keeps the preview and is reported. A not-a-directory error counts as missing, as in the open check.
4. Agreed. If the aside name is taken the preview is not renamed and the case is reported. (The check
   and the rename are two steps, so only another process working on the same folder at the same moment
   could still race it.)
5. Agreed. The proof uses read_file::open_regular, which does not wait on a FIFO and refuses
   non-regular files; only NotFound/NotADirectory still proves the same file. On unix targets where
   read_file has no O_NONBLOCK value (e.g. Linux on mips/sparc, illumos), a FIFO open can still wait.
6. Agreed. The line now says a preview is never removed while the new folder shows it under another
   name, and one that can't be checked is kept and reported.

Other places where an error read as "not there" was checked: the rename-back step on recovery and
the move-counting check were both changed (above). Left as they are, since no preview can be lost:
`scan` treats an unreadable old folder or shard as empty (nothing done, nothing reported:
smart.rs scan, follow-up: report it); `is_valid(dst)` false on a read error leads to a rename over
the destination, which only replaces a same-named copy; `parent.is_dir()` false on error leads to a
create_dir that fails and is reported.

PR text (report-6896-r4 draft) lines that must change
- "removes a preview from the old folder only once it has shown that the new folder holds a separate
  copy" -> "removes a preview from the old folder only when the new folder has no file in its place or
  has been shown to hold a separate copy".
- "Any other error opening the destination also puts the preview back and is reported." -> "A
  destination that can't be checked or opened, or is not a regular file (never waited on), keeps the
  preview, and the error is reported."
- "the next folder change puts it back under its name if that is still free." -> add: "If that fails
  it is reported; if the name is taken it stays aside and is never overwritten (that preview is then
  kept and reported)."
- "Tested:" add: "a destination that loops or is a FIFO; set-aside names checked like preview names;
  an aside file never overwritten; a failed recovery reported."
