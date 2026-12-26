# Review of PR #6935 round d1 (claude/6935-d1: 1eba64a33, d0a34d47a, 59ed338c7 on cc6acf394)

Verdict: NOT CLEAN

Most of the fixes hold up. The check/apply split is sound: apply re-checks the library generation, the folder in use, the
setting and the running job. The transfer gates are bound at check time, so a folder swapped between check and apply is
not touched. The relative-folder refusal, the early `existing` parse and the drop guard are correct. The control caller
gets exactly one answer on every path: the guard::catch result, the spawn failure and a dropped receiver (which toasts).
The CLI and MCP reply is unchanged (check, apply, then the same probe). The wasm side is all cfg'd out. One main point is
only half settled, and one maintainer thread has no answer.

## Findings

1. (Medium, the main P2 is not fully settled) The window can still freeze on a sleeping share through the DiskCache
   `total` lock.
   crates/preview/src/disk.rs:617-629: `size()` holds `self.total` for its whole scan (`get_or_insert_with(|| self.scan())`),
   and `known_size()` takes that same mutex. `put()` (disk.rs:345-357) holds it across a scan, metadata, create, write
   and rename.
   The new probe wrapper calls `d.size()` on the worker (crates/ui-egui/src/dialogs/settings/performance.rs:542-551). The
   frame calls `known_size()` every frame twice: the "In use" row (performance.rs:512) and `thumbs_status_job`'s `bytes`
   (crates/engine/src/cmd/previews.rs:2119).
   Scenario: choose a folder on a slow network share that already holds thousands of thumbnails, or finish a move (the
   worker calls `forget_size()`, previews.rs:2473). The next probe lists the whole folder while holding `total`, and every
   Settings frame blocks in `known_size()` until the listing ends. A thumbnail write to the new folder that stalls on the
   share holds the frame the same way, because the grid keeps rendering into it.
   This is the same freeze the bot's item asked `known_size()` to remove. The reply line ("In use shows known_size") and
   the draft PR sentence ("a sleeping share can't freeze the window") overstate it. The test does not catch it: its held
   write blocks in the gate (`writable()`), before `put` takes `total`, and only in the old cache.
   Root-cause fix: count without holding the lock in `size()` (scan, then lock and store it if still unknown), and make
   `known_size()` lock-free (an AtomicU64 mirror with a "not known" sentinel), or use `try_lock` and show "Counting…" when
   the lock is busy. Add a test that holds a scan or a put inside the new cache and checks that a frame (or `known_size`)
   still returns.

2. (Medium, open review) Maintainer thread PRRT_kwDOU1ac_M7JK9Sb (P3, crates/preview/src/disk.rs:906, posted 19:57) has
   no reply line and no change. The d1 report answers only the eight bot threads.
   Scenario (Linux): the old cache's shard `ab` is bind-mounted at `ab` in the new cache. The root identities differ,
   so Delete passes the root check, unlinks the files through the old path and removes the active cache's thumbnails.
   This is still true at 59ed338c7: `remove_all` (disk.rs:885-925) never compares a shard's identity with the matching
   shard under `in_use`. `move_all` needs the same check before it removes a source.
   Fix: before touching a shard, compare it with `in_use.join(shard)` by `same_file`, and report a shared shard as kept.
   Add a test with a symlinked shard (Unix) or a mock identity.

3. (Low) `wait: true` from the control channel still holds the window.
   `thumbs_change_apply` runs `run()` inline when `from.wait` (previews.rs:2491-2493), and `run()` calls `old.retire()`
   first, then does the whole move or delete. On the control channel that happens on the UI thread (thumbs_folder.rs:45),
   so a write stuck on the old share freezes the window. The new docs row (docs/background-tasks.md:100: "so a sleeping
   share never holds a frame") and the command help do not mention this. The move itself already ran inline before this
   change; the retire wait is new on this path.
   Fix: in `ask`, run a `wait` change's job on the worker as well (spawn the move and answer when it ends), or narrow the
   docs to non-wait changes.

## Nits
- previews.rs:2331-2338: `check_writable` creates the folder before its write test. If the test fails (quota, ACL), the
  made folder is left. Bot 2's "every refusal comes before the folder is made" does not hold for that one refusal; undo
  the folder when `made` and the check fails.
- unmake_thumbs_folder (previews.rs:2357-2367) removes `dir/CACHEDIR.TAG` by path. If the path was swapped for a link
  between check and refusal, the tag of the folder it now leads to goes. Checking `symlink_metadata(dir).is_dir()` first
  closes that.
- A change checked when Quit is chosen (a `tasks::spawn` with no activity row, so Quit does not ask) leaves a tagged empty
  folder it made.
- Leave A to B and back to A, then a Move or Delete of A: the first unhooked A cache may still be retiring on its thread.
  Its last stuck write can land in A after the move or delete, so one thumbnail is left behind. It is harmless and kept.
- "Checking the folders…" appears as a plain hint and is not announced through a live region (AGENTS.md rule 21).
- Three commits instead of the one the step asked for. The author says so and offers to squash.

## Replies and PR text
- PRRT_kwDOU1ac_M7JItvt: partly true. The check, the skipped probe and the off-thread retire are real. "In use shows
  known_size" does not keep frames free (finding 1), and "keeps drawing frames" holds only for writes stuck on the old
  folder.
- PRRT_kwDOU1ac_M7JItvx: true, except for the check_writable nit.
- The other six reply lines are true as written.
- Draft PR sentence: change it to "never waits on a write to the old folder in flight" (drop "so a sleeping share can't
  freeze the window") until finding 1 is fixed. Also say that `wait: true` from the control channel still runs on the
  window's thread.
- Missing: a reply for PRRT_kwDOU1ac_M7JK9Sb.

## Out-of-scope follow-ups
- Smart preview location changes from Settings synchronously: library.smartPreviewsLocation, the same freeze shape (the
  author noted it).
- A status query of library.thumbnailCacheLocation over the control channel still runs its probe on the UI thread:
  crates/ui-egui/src/control.rs, thumbs_location_json (the author noted it).

## Checks
Run: read every changed file of the three commits against cc6acf394, plus the callers (control.rs execute/on_worker,
tasks::spawn/poll, MediaCache attach/retire, PreviewCache put_at/retire, DiskCache size/known_size/put,
check_writable); git diff --check (clean, no CRLF); scanned for other vendors' names in new prose (none).
Not run: no build, fmt, clippy, tests or wasm check. Reading settled every point, so I did not revert-and-run the new
tests.
