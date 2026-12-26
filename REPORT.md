# Review of claude/6209-r2 (c711098a2) for #6209

Verdict: NOT CLEAN (one medium, one low; both come from the relaxed stale-result guard)

The two r1 findings are settled. Unrelated commits (ratings, edits of other photos) now let the paste land. Undo and
redo bump Session::rewinds on every path that pops a step: undo_step_with, redo_checked_step and the checked DNG redo,
which ends in redo_checked_step. A failed undo or redo bumps it too. "nothing to undo" and refuse_while_trashing return
before the bump, and that is correct. take_back (crates/engine/src/lib.rs:2109) does not bump it, but that is a
command taking back its own step, not a user undo, so it is fine. A library switch or reopen moves library_generation.
A second paste or sync is refused while one measures. Auto Sync and live edits of a target change its settings, so
they are refused. The journal is now in order and forget_call matches the entry unambiguously.

The guard now compares only develop settings per target. Two kinds of commit change a target in ways that matter but
leave its settings alone. On main the commit count refused both.

## Findings

1. Medium: a target removed to Recently Deleted while the paste measures still gets the paste.
   crates/engine/src/cmd/negative.rs:668 (Unchanged::check). The plan drops deleted photos on purpose
   (crates/engine/src/cmd/paste.rs:73, for the previous photo). But photo.delete is a soft
   delete (Op::SetDeleted, "moves to Recently Deleted"), and Synchronize Folder's "Remove Missing Photos"
   (crates/engine/src/sync.rs:1105) is one too. In both cases catalog.photo(id) stays Some, with the same develop
   settings.
   Confirmed with a throwaway headless test (paste_ready, then photo.delete of the last target, then finish_job), for
   all three commands.
   Scenario: Cmd+V of a conversion onto B and C. While it measures, Delete C, or run Synchronize Folder after C's file
   was removed. The job ends and C, which is in Recently Deleted, is written, with a sidecar write for a file that may
   be gone. The "Paste Settings" undo step now includes a photo that is not in the library.
   Root-cause fix: store each target's deleted flag (or a per-photo stamp: deleted, file/source) in Unchanged next to
   its settings, and refuse with its own words ("one of its photos was removed"). The same applies to Convert Negative
   of a selection and Measure Selection as a Roll, which share the guard.

2. Low/medium: a target relinked while the paste measures gets a measurement of the old file.
   crates/engine/src/cmd/negative.rs:668. Relink Photo (crates/engine/src/cmd/missing.rs:402, Op::Relink) and Relink
   Moved Photos (sync.rs:1096) commit without touching develop. So the measurement read from the old path (film base,
   border, balance) and the settings paste_items built for the old camera (profile carried via `source`) land on a
   photo that now points at another scan.
   Scenario: two scans; the user notices B points at the wrong frame and relinks it during the read. B gets the
   measurement of the wrong frame. This is silent, and Undo of the paste is the only way back.
   Fix: include the target's source identity (path and content hash/size, or a per-photo content generation) in
   Unchanged. A relink of the same file moved elsewhere would then also refuse, and that is acceptable.
   Note: when the old path is missing, the frame read fails, the photo is left unmeasured and listed, so that case is
   safe.

## Nits
- negative.rs:673: a target that is gone (develop_of None, permanently deleted) is reported as "one of its photos was
  edited". "removed" is more accurate, and it would come for free with finding 1's fix.
- Sync lands the source's settings as they were when it was asked, even if the active photo is edited meanwhile. That
  is defensible (the PR says so), but the PR text could say it.

## Out of scope follow-ups
- Unchanged ignores camera profile changes during the read. This is already listed (read_batches has no re-read, unlike
  Session::sources_with).

## Checks
Run (fmt clean): code reading of every undo/redo/commit path for rewinds, a throwaway headless test for finding 1 (confirmed: for develop.paste, pastePrevious and sync the photo deleted mid-read ends converted and measured, toast "Settings pasted"),
cargo fmt --all --check.
Not run: clippy, the engine lib tests, the wasm check, a revert run of the branch's tests (the fix lane reports them),
full suites (by brief). Finding 2 is from code reading only.
