Report 7034-d7, pull request #7034

Branch claude/7034-d7, head 4506883a1 (base b752d8494, the head of claude/7034-d6). No merge of main.
Two commits instead of the one the brief asked for. 002b07091 is the fix. Then a stricter test found that a
return asked again per photo rather than per job, and 4506883a1 fixes that. The first commit was already
pushed and force-push is not allowed. Squash them when merging if one commit is wanted.

Root cause
- Symptom (review finding 1): a neighbour's camera preview can't be read when Detail plans (its volume is offline,
  or it is an online-only file). The volume comes back or the file is downloaded, and the renderer runs its retry
  (follow_files, retry_online_only). The look-ahead still never asks for that thumbnail again while the photo stays
  in the plan, on a step or on a return.
- Why: the planner skipped a thumbnail whose record said Unreadable under the same render key
  (look_ahead.rs:262-263 at b752d8494, request_thumb_unless). The retry signals clear the renderer's own failure
  records (render.rs `failed`, `quick_tried`), not this one.
- Why that record existed: the earlier round found that an unreadable preview was read again on every return to
  Detail. It was answered with a second failure record that the look-ahead kept by hand. That round's real cause was
  that the return asked for every planned thumbnail. It did so because the only signal that work had been dropped was
  a revision number for the whole record, so the planner could not tell which photos had lost work.
- The one decision underneath: a return said only "something was dropped" (the revision), not what. So the planner
  asked again for everything and needed a failure record to hold back what had already failed.
- Other symptoms of the same cause: the revision moved on every frame outside Detail while a let-go job ran (nit 3).
  The Unreadable entries grew with each edit of an unreadable neighbour (nit 1). Fixing per photo instead of per job
  left one more: a dropped stand-in of photo 3 brought back photo 3's unreadable thumbnail on return. The stricter
  test caught that, and the second commit fixes it.
- Fix (removing): leaving Detail now notes exactly which work it dropped or let go, as (kind of work, photo). The
  return asks again for that work alone: stand-ins and decodes by their entries, as before, and thumbnails only for
  the photos whose thumbnail was dropped. A thumbnail's outcome is the renderer's alone again, so its retry signals
  work as on main, and a step asks as main does. Gone: Outcome::Unreadable, unreadable(), ahead_unreadable,
  request_thumb_unless and the skip closure (grid.rs is back to main), the key on thumbnail entries, the revision
  counter, its bump/revision accessors and the planner's asked_at field. Added: one list of dropped work, taken by
  the planner. The simpler design (no list, ask every planned thumbnail on return) is what made the failure record
  necessary. The new test fails against it.
- Size: outside tests and docs, 122 lines went and 91 came (net -31). With tests and docs: +167/-138.

Neighbour list
- Planner return/step (look_ahead::update): changed. A return asks for the dropped work alone; a step, an edit, a
  reload and a library switch ask as before.
- Leaving Detail (Renderer::drop_ahead_work): changed. It notes dropped work, and does nothing on a frame where only
  already let-go jobs still run (nit 3).
- Renderer reset (forget_all to Attempts::clear): changed. It clears the list, and the epoch in the plan key re-plans
  everything (covered by the library-switch step of the table test).
- Detail with no photo (look_ahead::clear): not affected. The list stays until the next plan takes it, bounded by
  distinct (work, photo) pairs.
- Thumbnail requests from the grid, filmstrip, Compare and print: grid.rs back to main (request_thumb_with), so
  covered.
- Renderer retry signals (follow_files render.rs:2373, retry_online_only render.rs:3267): now reach the look-ahead,
  because it keeps no failure of its own. Covered by the new test, one case per signal.
- neighbours_pending (Linux repaint tick, look_ahead.rs:298): changed back to main's rule. It counts only the
  look-ahead's own jobs whose slot is queued or running, plus let-go jobs.
- note_ahead_outcome: the deferred parameter went; a camera-preview failure without a fallback is Failed, and the
  thumbnail entry goes as for any finished thumbnail.
- Stand-ins and decodes (submit_ahead, settle_ahead, prefetch): not affected. Their finished outcomes stay under their
  keys as before.
- Web worker wire, stage retirement, CPU/GPU: not affected (no look-ahead state crosses the wire).
- Code for other systems: searched the whole repo (cfg(windows), macos and wasm32 included) for remember_ahead_thumbnails,
  own_thumbnail, request_thumb_unless, ahead_revision, ahead_unreadable, any_pending, note_ahead_outcome,
  take_ahead_dropped and asked_at. The only uses are in render.rs, render/ahead.rs, look_ahead.rs and
  thumbnail_tests.rs, none under a cfg gate.

Tests
- New: a_retry_signal_brings_back_a_neighbours_unreadable_camera_preview_on_the_next_step. This is the review's
  probe, run once with each signal (files found back, online-only retry). It checks that the step asks for photo 3's
  thumbnail and that the thumbnail arrives.
- Changed: the_look_ahead_asks_again_only_for_what_did_not_finish_or_changed. A step asks for the unreadable preview
  again (as main does). A return after it finishes, with other work still queued, asks for exactly that queued work
  and not for photo 3's preview. Two later round trips ask for nothing (the regression check: an unreadable neighbour
  isn't read again on a return).
- render::ahead unit test rewritten: a finished thumbnail leaves no entry, and a failed stand-in keeps its key.
- Fail without the fix: with b752d8494's render.rs, ahead.rs, look_ahead.rs and grid.rs under the new tests, both
  tests fail (thumbnail_tests.rs:4018 "a step asks for the unreadable camera preview again", and :4109 for the files
  signal).
- Half-right versions tried: (a) noting dropped work per photo, not per kind of work, which was the first commit. The
  table test failed at :4034, because thumbnail 3 was asked again on return. That is fixed by the second commit.
  (b) asking every planned thumbnail on return is a superset of (a), so the same assertion catches it. In the first
  version of the table test, photo 3's thumbnail ran last, which left the return check empty. The test now runs that
  thumbnail first and asserts that other work is still queued.
- Regression pass: going back to Detail still shows the same picture at once. Nothing on the loupe's slots changed,
  and leaving_detail (7), leaving_the_loupe (5) and stand_in (19) pass. An unreadable neighbour isn't read again on a
  return (table test, two rounds).

Checks run (RUST_TEST_THREADS=2, on 4506883a1)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui -p lightcraft-web --lib -- -D warnings: clean.
- lightcraft-ui-egui lib tests by filter: render::ahead 2, look_ahead 15, leaving_detail 7, leaving_the_loupe 5,
  stand_in 19, render::thumbnail_tests 115, render::thumbnail_memory_tests 25, preview_limit 88 (1 ignored): all pass.
- lightcraft-web lib tests: 92 pass (run on 002b07091; the second commit touches only ui-egui).
- cargo xtask wasm: passes after installing the wasm32 target here (the first try failed only for the missing target). 13 warnings in lightcraft-ui-egui, none in changed files (same count as the previous head).
Checks not run: clippy --tests (known failures on main in untouched test files), the full ui-egui suite (memory),
cargo xtask ci, a desktop or browser run.

Follow-ups
- Adopted look-ahead thumbnail entries whose queued job the grid's scroll trim drops (evict_thumbs_within) are swept
  only at the next remember_ahead_thumbnails. They no longer keep the repaint tick (neighbours_pending now filters on
  pending), but their estimate can stay in ahead_held until that sweep.

Thread replies
PRRT_kwDOU1ac_M7JOkq0: Fixed: leaving Detail drops the loupe's queued stand-in and clears its mark only when the job was actually removed; a finished stand-in stays and shows at once on return.
PRRT_kwDOU1ac_M7JOqFO: Fixed: leaving Detail drops every queued or running look-ahead job from the renderer's record of what the look-ahead asked for, whatever the last plan did, so a plan that did not settle leaves nothing queued; Detail with no photo does the same.
PRRT_kwDOU1ac_M7JOqFU: Fixed: leaving drops only work that was queued or running and notes exactly which; on return only that work is asked for again, so a failed stand-in is not decoded again while its photo is unchanged and in the plan.
PRRT_kwDOU1ac_M7JOqFX: Same case as the first thread, fixed there: the loupe's queued stand-in no longer runs after Detail is left, and is asked for again on return.
PRRT_kwDOU1ac_M7JQZ99: Fixed: the queued Slot::Preview job is dropped when Detail is left, its mark is cleared only when the job was removed, and a finished texture is kept.
PRRT_kwDOU1ac_M7JQZ-C: Fixed: leaving works from the renderer's record of the look-ahead's jobs, not from the plan key, so work kept by a plan that did not settle is dropped too; clearing for Detail with no photo no longer depends on the plan key either.
PRRT_kwDOU1ac_M7JQZ-H: Fixed: a return asks again only for the work that was queued or running when Detail was left, so a failed stand-in is not retried; a neighbour whose camera preview could not be read is not read again on a return, and is asked again on a step, as before this change.
REVIEW: Both P2s stay fixed (stage caches retired in the browser workers with an epoch check; a queued Main job goes with its stage cache). The later notes share one cause, fixed in one place: leaving Detail records exactly which look-ahead work it dropped, and the return asks for that alone, with no separate failure record that the renderer's retry signals could not clear.

Pull request text

Title: Free Detail's working images when another view is shown, keep its pictures

Leaving Detail (for the grid, Compare, Reference, Survey, Map or People) frees what only Detail uses, right away instead of after a minute of idle. That covers the stage caches of the loupe, its zoomed-in windows, Before and Hover, which are the intermediate images that make slider drags fast and are often over 100 MB. It also covers the queued renders of those views, of the loupe's stand-in and of the full-size camera preview, and the look-ahead's work. An edit that was not rendered yet is rendered when you come back, not in a view that does not show it. A render already running finishes and then lets go of its cache. If a newer request for that view was queued behind it, both are dropped and the edit renders on return. Which slots leaving Detail lets go of is decided by one match over every kind of slot, so a slot added later must be placed there.

Finished pictures are kept: the loupe, Before, Hover, the camera preview and the prepared neighbours. Going back to Detail shows them at once, and only the first edit there rebuilds the stages. The scopes, the histogram and the tone curve's histogram keep their caches, because their panels show in every view.

The look-ahead (the stand-ins, prepared decodes and thumbnails of the photos next to the open one) keeps one record in the renderer of what it asked for, with how each attempt ended and the memory it holds. Leaving Detail drops the queued and running work as a whole, whatever the last plan did, and notes exactly which work it dropped. Queued jobs leave the queue, so the grid's thumbnails no longer wait behind them. A job that is already running keeps its memory counted until it ends. A stand-in that was made or failed stays recorded until its photo changes or leaves the plan. Back in Detail, the look-ahead asks again only for the work that was dropped. A neighbour thumbnail that finished, including one whose camera preview could not be read, is the renderer's to keep, as for every view. Detail with no photo drops the look-ahead's work the same way.

In the browser, each render worker gets a retirement message for those views and drops its own stage caches. A job sent to a worker before that message renders without them, so it cannot fill them again. Zooming back to Fit does the same for the zoomed-in windows, and drops their queued renders. Every way a view's stage cache leaves the renderer goes through one place, so the workers are always told, once. Starting the renderer over (another library, a display profile change, cleared previews) also tells the workers to drop every view's stages. On the web the GPU device pool still shrinks only when idle.

Fixes #6792
