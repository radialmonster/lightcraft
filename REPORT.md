Report 7034-d8, pull request #7034

Branch claude/7034-d8, head 5195f63bf (base 4506883a1, the head of claude/7034-d7). One commit. No merge of main.

Root cause
Finding 1 (review of d7): leaving Detail while a look-ahead thumbnail is running notes it as dropped.
- Symptom: a neighbour's thumbnail is running when Detail is left. Its camera preview turns out unreadable while the
  grid is shown. On return to Detail the look-ahead asks for that thumbnail again, so the preview is read again.
  Shown on d7 by the new test a_thumbnail_running_when_detail_is_left_is_not_asked_again_on_return. With d7's
  render.rs it fails at thumbnail_tests.rs:4163, "the return doesn't ask for it again: {("thumbnail", 2)}".
- Why it is asked again: look_ahead::update asks for the thumbnails of the photos that take_ahead_dropped names
  (look_ahead.rs:243-250). Photo 2 is in that list.
- Why it is in the list: drop_ahead_work called note_dropped after every branch (render.rs:1434 at d7). That included
  the "running and wanted" branch, which only unwants the entry. The job runs on, and finished() hands its result
  (the thumbnail, or its failure) to the renderer as for any view.
- The decision underneath: "dropped" had no single meaning. It was written once at the end of a five-way branch,
  so it meant "was in the leave loop", not "will not run, and nobody gets its result". The same line explains the
  reviewer's variant: a job unwanted on an earlier frame took the `continue` and was not noted, while a job unwanted on
  this frame was, though both are the same state.
- Table (kind of work and state at leave -> what happens -> noted as dropped?):
  stand-in queued -> drop_queued, entry gone -> yes (it will not run).
  stand-in running -> detach, result thrown away -> yes (nobody gets it).
  stand-in made or failed -> untouched -> no.
  decode queued -> drop_queued -> yes.
  decode running -> unwant, runs on, the caches get the decode -> was yes, now no.
  decode done -> untouched -> no.
  thumbnail queued (ours) -> drop_queued -> yes.
  thumbnail running (ours) -> unwant, runs on, the renderer keeps its outcome -> was yes, now no.
  thumbnail adopted by a view -> skipped -> no.
  any entry whose job is already gone (for example trimmed by the grid's scroll) -> entry removed -> yes.
  Readers: take_ahead_dropped (render.rs:1812) is the only one. It is used by look_ahead::update to replan and to ask
  for the listed thumbnails. Attempts::clear empties the list on a renderer reset.
- Other symptoms of the same cause: a running decode was noted too, which forced a replan on return for work that had
  not been lost (no visible effect, as the decode's entry stays and is not asked again). No other reader exists.
- Fix: each branch of drop_ahead_work now says whether it dropped the work, and only those branches note it. The let-go
  branch notes nothing, whether unwanted now or earlier. The `wanted` field and the `continue` went, because unwant is a
  no-op on an entry already unwanted. The docs of drop_ahead_work, take_ahead_dropped, Attempts::dropped and
  note_dropped now state the one meaning. A separate state for "dropped" (an Outcome variant) was considered. It would
  keep an entry for work that no longer exists, and the planner asks for work that has no entry, so it would need a
  second rule. The one list with one definition is simpler.

Maintainer note 4 (12-27 16:18, scope gap): a slideshow started from Detail keeps Detail's working images.
- Symptom: start a slideshow from Detail (zoomed, Before/After). The loupe's and Before's stage caches, the zoomed-in
  windows and Detail's queued work stay for the whole slideshow. New test
  a_slideshow_started_from_detail_lets_go_of_its_working_images. Without the fix it fails at preview_limit.rs:615
  ("nothing of the loupe's or Before's stages is kept during the slideshow").
- Why: the slideshow is drawn in the fullscreen branch of frame.rs:778, which never calls compare::prepare. That is the
  only caller of Detail's leave, and it tests `view != Detail`, while the slideshow keeps view == Detail.
- The decision underneath: "Detail is left" was tied to the view setting, not to what is drawn in its place.
- Fix: compare::detail_hidden is the one "something else is drawn in Detail's place" step (release the windows, then
  detail::leave). compare::prepare calls it for other views, and slideshow::show calls it, since the slideshow takes
  the screen whatever view it started from. This belongs to the pull request's promise (free Detail's working images
  when another view is shown), so it is fixed here, and the text names the slideshow.
- Other paths checked: fullscreen without a slideshow draws Detail itself (not affected). A slideshow started from the
  grid finds nothing to do (the grid already left Detail; cheap no-op). The second window borrows only Main's finished
  picture, which stays. Ending the slideshow returns to Detail, whose finished pictures are kept, and the look-ahead
  asks again for what was dropped.

Maintainer notes 1 to 3 (written on head 5746b4816, before d7): checked on d7 and this head. The loupe's queued
Slot::Preview is in only_in_detail (render.rs:853) and is dropped with its mark cleared only when the job was removed
(leave_detail). Leaving works from the renderer's record of the look-ahead, not from the plan key (look_ahead::leave
calls drop_ahead_work unconditionally). A failed stand-in keeps its entry and is not asked again on return (the table
test, two rounds). Nothing to change.

Earlier rounds: d6 and d7 both fixed what a return asks again. d7 removed the second failure record and made the
dropped list the one signal; this round makes that signal mean one thing, and adds no new state.

Neighbour list
- drop_ahead_work (render.rs:1408): changed.
- Attempts::note_dropped / take_dropped / clear (render/ahead.rs): docs changed, behaviour the same.
- take_ahead_dropped and look_ahead::update: not affected (they read the list; now it holds only lost work).
- retain_ahead_thumbnails, retain_prefetches: not affected. They unwant running work in Detail without noting it,
  which already matched the new meaning. On a replan after return they take a running job back (reclaim).
- settle_ahead's detach of a running stand-in in Detail: not affected. A plan change there is not a return, and the
  plan asks for what it wants by its own entries.
- compare::prepare (docking.rs:1809): changed to call detail_hidden. Same steps in the same order.
- slideshow::show (frame.rs:778, icon_button_tests.rs:478): changed, calls detail_hidden first.
- The web worker wire: covered, through leave_detail's drop_stages (retire_stages), the same as for other views.
- Code for other systems: searched the whole repo for drop_ahead_work, note_dropped, take_ahead_dropped,
  compare::prepare, detail_hidden, slideshow::show and detail::leave. None is under cfg(windows), macos or wasm32.

Tests
- New: a_thumbnail_running_when_detail_is_left_is_not_asked_again_on_return (render/thumbnail_tests.rs). It fails with
  d7's render.rs, as above.
- New: a_slideshow_started_from_detail_lets_go_of_its_working_images (tests/preview_limit.rs). It fails without the
  slideshow change, as above.
- Half-right versions tried: (a) the slideshow calls only detail::leave and does not release the windows. The test fails
  at preview_limit.rs:616 ("nor its windows"). (b) d7's rule, which notes running work while it is wanted, is the
  reverted run above. The thumbnail test covers thumbnails only. A running decode noted as dropped has no visible effect
  (its entry stays, and the decode is not asked again), so no test can tell it apart.
- Regression pass, against d7: a running thumbnail that ends Done while away is not asked again (before, it was
  asked again as a no-op). One still running on return stays unwanted until a replan takes it back or it ends. Its
  memory is counted the whole time, either as the plan's or as orphaned. With no other dropped work, the return does
  not replan until that job ends. No queued or dropped work goes unasked.

Checks run (RUST_TEST_THREADS=2, on 5195f63bf)
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui -p lightcraft --all-targets -- -D warnings, rustc 1.101.0 (stable updated
  today): clean (only cargo's unused-workspace-field warnings).
- lightcraft-ui-egui lib tests by filter: look_ahead 15, leaving_detail 7, leaving_the_loupe 5, stand_in 19,
  thumbnail 178, slideshow 67, render::ahead 2, preview_limit 89 (1 ignored), icon_button 16 (calls slideshow::show directly): all pass.
- cargo xtask wasm: passes. 13 warnings in lightcraft-ui-egui, none in changed files (the same count as d7).
Checks not run: the full ui-egui suite (memory), cargo xtask ci, lightcraft-web tests (not changed), a desktop or
browser run.

Follow-ups
- Unchanged from d7: adopted look-ahead thumbnail entries whose queued job the grid's scroll trim drops are swept only
  at the next remember_ahead_thumbnails.

Thread replies
PRRT_kwDOU1ac_M7JOkq0: Fixed: leaving Detail drops the loupe's queued stand-in and clears its mark only when the job was actually removed; a finished stand-in stays and shows at once on return.
PRRT_kwDOU1ac_M7JOqFO: Fixed: leaving drops the look-ahead's queued work from the renderer's record of what it asked for, whatever the last plan did, so a plan that did not settle leaves nothing queued; Detail with no photo does the same.
PRRT_kwDOU1ac_M7JOqFU: Fixed: only work that will not run, or whose result is thrown away, is noted as dropped and asked for again on return, so a failed stand-in or an unreadable neighbour is not decoded again while its photo is unchanged and in the plan.
PRRT_kwDOU1ac_M7JOqFX: Same case as the first thread, fixed there: the loupe's queued stand-in no longer runs after Detail is left, and is asked for again on return.
PRRT_kwDOU1ac_M7JQZ99: Fixed: the queued Slot::Preview job is dropped when Detail is left, its mark is cleared only when the job was removed, and a finished texture is kept.
PRRT_kwDOU1ac_M7JQZ-C: Fixed: leaving works from the renderer's record of the look-ahead's jobs, not from the plan key, so work kept by a plan that did not settle is dropped too.
PRRT_kwDOU1ac_M7JQZ-H: Fixed: a return asks again only for work that leaving actually dropped; a failed stand-in is not retried, and a thumbnail that was running when Detail was left runs on and is not asked again, however it ends.
REVIEW: The three thread notes are fixed (see the threads). The slideshow gap is fixed here, as it is part of what this change promises: a slideshow started from Detail now lets go of Detail's stage caches, zoomed-in windows and queued work, like any other view, and keeps its finished pictures for the return.

Pull request text

Title: Free Detail's working images when another view is shown, keep its pictures

Leaving Detail (for the grid, Compare, Reference, Survey, Map or People, or a slideshow started from it) frees what only Detail uses, right away instead of after a minute of idle. That covers the stage caches of the loupe, its zoomed-in windows, Before and Hover, which are the intermediate images that make slider drags fast and are often over 100 MB. It also covers the queued renders of those views, of the loupe's stand-in and of the full-size camera preview, and the look-ahead's work. An edit that was not rendered yet is rendered when you come back, not in a view that does not show it. A render already running finishes and then lets go of its cache. If a newer request for that view was queued behind it, both are dropped and the edit renders on return. Which slots leaving Detail lets go of is decided by one match over every kind of slot, so a slot added later must be placed there. One step does this whenever something else is drawn in Detail's place: another view, or a slideshow, which takes the screen whatever view it started from.

Finished pictures are kept: the loupe, Before, Hover, the camera preview and the prepared neighbours. Going back to Detail shows them at once, and only the first edit there rebuilds the stages. The scopes, the histogram and the tone curve's histogram keep their caches, because their panels show in every view.

The look-ahead (the stand-ins, prepared decodes and thumbnails of the photos next to the open one) keeps one record in the renderer of what it asked for, with how each attempt ended and the memory it holds. Leaving Detail drops its queued work, whatever the last plan did, so the grid's thumbnails no longer wait behind it. A running stand-in is detached and its result is thrown away. A running decode or thumbnail cannot be stopped and its result is used, so it runs on with its memory counted until it ends. Leaving notes as dropped only the work that will not run or whose result is thrown away. Back in Detail, the look-ahead asks again for that work alone. A stand-in that was made or failed stays recorded until its photo changes or leaves the plan. A neighbour thumbnail that finished, including one whose camera preview could not be read, is the renderer's to keep, as for every view. Detail with no photo drops the look-ahead's work the same way.

In the browser, each render worker gets a retirement message for those views and drops its own stage caches. A job sent to a worker before that message renders without them, so it cannot fill them again. Zooming back to Fit does the same for the zoomed-in windows, and drops their queued renders. Every way a view's stage cache leaves the renderer goes through one place, so the workers are always told, once. Starting the renderer over (another library, a display profile change, cleared previews) also tells the workers to drop every view's stages. On the web the GPU device pool still shrinks only when idle.

Fixes #6792

What's New (docs/whats-new.md, changed): "Going from Detail to the grid (or Compare, Reference, Survey, Map, People, or a
slideshow) now frees the working images ..." (rest unchanged).
