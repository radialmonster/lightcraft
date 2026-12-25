Review of claude/6896-r3 (2fe2c81ac, one commit on upstream main 9f3f66198), Fixes #6896

Verdict: NOT CLEAN (one low-severity finding with a one-line fix; the fix itself is sound and no
order of steps or failure I tried loses a preview)

Root cause: the old code treated "a valid file exists at the destination" as "a second copy
exists". The branch replaces that with a proof that does not depend on folder identity (rename
aside, reopen destination), which is the deepest layer: the identity test in smart_location is
now only a shortcut. Good.

Findings

1. Low. crates/engine/src/smart.rs:900 (remove_if_second_copy): any open error on the
   destination is taken as "it was src itself", so src is renamed back, not counted and not
   reported. Scenario (reproduced with real permissions as an unprivileged user): Delete them into
   a separate folder that holds a same-named preview the user cannot read (another account's file,
   or on Windows a copy held open without read sharing by a backup or scanner): main deletes it and
   reports it; the branch keeps it silently, handled is one lower and failed is empty, so the toast
   says "deleted N-1" with no failure and the old file stays on disk. That contradicts "Delete when
   the folders are separate behaves and counts as on main" and rule 15. Fix: treat only NotFound
   (and NotADirectory) as proof of the same file; for any other open error rename back and return
   that error so it lands in failed. Safety is unchanged.

Nits
- smart.rs:870, Move with a damaged preview reached through a link or `..` (not via the same_file
  shortcut, e.g. a symlinked shard): rename(src, dst) to the same directory entry succeeds as a
  no-op and counts as moved (reproduced: done=1, file kept). Nothing is lost, but the toast says
  "moved 1" and the draft says such previews are "not counted". A stat of src after a successful
  rename (still there means same file, Ok(false)) fixes it.
- A preview left aside by a crash or a failed rename-back (reproduced with injected SIGKILL and
  EACCES) is invisible until the next folder change *through migrate*: the same_file shortcut never
  recovers it, nor does opening the library, and once Build Smart Previews recreates the name the
  aside file is never recovered or removed and is not counted in bytes. Small leak, no data loss.
  Recovering asides when stats() or the library open scans the folder would close it.
- Draft PR body: "the extra step runs only where a file exists at the destination" omits that
  Delete also checks the mirror path (the commit message says it). "Merges with #6895 without
  conflicts" is unverified by the author's own note.

Requested weighing
- Each rename, open and delete failing (strace fault injection on a faithful copy of migrate):
  aside rename fails -> kept, reported; reopen fails EIO -> kept (see finding 1); rename-back fails
  -> left aside, reported, recovered by the next migrate; unlink of aside fails -> renamed back,
  reported; SIGKILL before aside, after aside, before unlink -> preview either in place or aside,
  never gone. Read-only old folder: kept and reported, as on main.
- Alias by bind mount (rename across it gives EXDEV, so the copy fallback runs), by symlink and by
  `..`, Move and Delete, valid and damaged previews: all kept, nothing left aside.
- Same name in both layouts: alias Move removes only the legacy duplicate (the sharded copy is a
  real second file) and keeps the sharded one; alias Delete keeps both; separate folders give the
  same results and counts as main.
- Windows file open elsewhere: std opens with delete sharing, so the app's own readers don't block
  the rename; a process without delete sharing makes the rename fail -> reported, as main's delete
  would. Not run on Windows.
- Second instance or a build at the same time: in-process writers are held by SMART_WRITE; a second
  process can see a preview missing for the instant it is aside, and a concurrent recovery or
  rebuild of the name only leaves an extra copy. No loss path found. The same_file shortcut skips
  the epoch bump and lock, which is fine since the folder is the same.
- Copy fallback across drives (ext4 -> tmpfs): moved, counted as main; adds one rename + open per
  file.
- Cost, 5000 sharded previews on local disk: move same drive 44 ms, across drives 263 ms, Delete
  with copies present 118 ms, alias Delete/Move 95/116 ms. On a network share it adds about two
  round trips per file only where a destination file exists (and on every cross-drive copy).

Could be dropped without losing safety
- The same_file shortcut in cmd/previews.rs:1972 is not needed for safety (migrate alone keeps
  every preview, tested), but it avoids the "pass existing" refusal and per-file work: keep it.
- The proof after the cross-drive copy (smart.rs:873) only protects a preview whose destination
  read as invalid while being the same file (a damaged preview, or a transient read error /
  stale cache). It could be dropped to save a rename + open per file on cross-drive moves; I
  would keep it, it is cheap.
- Nothing else: the mirror path is needed for legacy previews under Delete, the present check is
  what keeps the plain path cheap, and the aside recovery is needed after a crash.

Merge: conflicts with current upstream main (d58fb4dc9) only in docs/whats-new.md (another
Unreleased entry added at the same spot); the code merges cleanly. Plain conflict, not a finding.

Rules: one issue, no unrelated changes, English only, no vendor names in new prose, no CRLF, no
scratch files, no panics or unsafe added, tests assert relations except handled == 0 which is the
behaviour under test. Tests use per-test temp dirs, no shared globals.

Checks run
- cargo fmt --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo test -p lightcraft-engine --lib smart (RUST_TEST_THREADS=2): 128 passed.
- Revert check (proof disabled in remove_if_second_copy, tests kept):
  migrate_to_the_same_folder_by_another_name_keeps_every_preview and
  smart_previews_reached_through_a_link_are_never_removed fail; the `..` command test and nested
  test pass either way (they guard the shortcut and nesting, not migrate).
- Fault injection with strace and real permissions (as nobody), bind mounts, ext4 -> tmpfs, on a
  faithful standalone copy of the new migrate (the engine was not instrumented).
Not run: full engine lib suite, ui-egui/mcp/cli tests, wasm check, xtask layers, Windows and macOS,
a real network share.
