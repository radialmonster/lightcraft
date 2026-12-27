Reviewed: b752d8494e02a6c7bd06670ed13556d4dd5dfecf
Verdict: NOT CLEAN

PR #7034 (claude/7034-d6) against merge base d4e7ea040 with upstream main. Whole diff reviewed, with the newest commits (b213d23e9, c4a2c7d25, 20e5b8cad, b752d8494, plus 9e988b402) read line by line.

Neighbour list (mine, made before reading the author's report)
- Detail's view slots on leave: Main, Region, RegionBefore, Before, Hover, Preview, QuickFull (Slot::only_in_detail), their stage caches, and queued vs running jobs (leave_detail, drop_stages, is_queued).
- Web offload: retire_stages message, stage_epoch on WireJob, a job waiting on a storage read, a worker not ready yet or dead, a respawned worker.
- Look-ahead: stand-ins (QuickAhead), prepared decodes (Prefetch), neighbour thumbnails (Thumb/ThumbQuick, which the grid and filmstrip share), adoption by a view (thumb_asked), hand-over to the loupe (take_ahead, stand_in_slot), memory accounting (held, orphaned, let go), neighbours_pending (Linux repaint tick).
- Ways the plan is met again: return to Detail, a step, an edit, undo, Reload, library switch / display profile change / cleared previews (forget_all), Detail with no photo (clear), a plan that did not settle.
- Invalidation signals the renderer already has for failures: follow_files (missing files found again), retry_online_only (online-only file downloaded), the failure map's own trim.
- Other views and windows: grid trim (evict_thumbs_within), second window (its own Slot::Second), slideshow, Compare/Survey, control channel ui.set view (same compare::prepare path), export and mask/denoise jobs (not renderer slots; stages only attached in Renderer::request).
The author's list covers all of these except the two invalidation signals (follow_files, retry_online_only), which is where finding 1 is.

Findings
1. Low. The new Unreadable outcome is a failure cache the renderer's existing retry signals do not clear, and a simpler rule would not need it.
   Where: crates/ui-egui/src/render.rs:2930 (an Err on a thumbnail asked without fallback is recorded as Unreadable, including a non-stale online-only answer), render/ahead.rs:40 and :234, look_ahead.rs:262-263 (the planner skips that key), versus render.rs:2373 follow_files and render.rs:3267 retry_online_only, which clear `failed` and `quick_tried` but not the record.
   Scenario: a neighbour's camera preview can't be read when Detail plans (its volume is offline, or it is an online-only file). Then the volume comes back, or the file is downloaded, and the renderer runs its retry. Its render key hasn't changed, so the look-ahead never asks for that neighbour's thumbnail again while the photo stays in the plan, on a step or on a return. Main and d5 asked again on every step. Probe (not pushed): Unreadable recorded for photo 3, then the preview loader made readable and retry_online_only(None) called, then a step to photo 2. It asks for stand-ins 1, 3 and 7 and thumbnails 1 and 7, but not thumbnail 3, and photo 3 has no thumbnail texture. The probe assertion failed.
   Root-cause note: this is the sign REVIEW.md names, a second record that has to be kept in step by hand with the renderer's failure invalidation. The d5 finding it answers ("an unreadable preview read again on every return") came from leave resetting made_for. This head already removes that cause (the plan stays, and the revision makes a return re-plan only after work was dropped). So the only thing Unreadable still adds is skipping the re-read on a step, which is main's behaviour and outside #6792.
   Fix: drop the Unreadable outcome, request_thumb_unless and the skip closure. On a return after a drop, ask again only for the photos whose entries drop_ahead_work removed (it knows them), not for every planned thumbnail. If the step-time skip is wanted anyway, clear Unreadable entries in follow_files and retry_online_only (per photo where they are per photo), the way `failed` is cleared there, and add a test that reaches each signal.

Nits
- render/ahead.rs:234 and render.rs:1987: Unreadable entries are kept per (photo, key) while the photo stays in the plan, so each edit of an unreadable neighbour adds an entry, and old keys are only freed when the photo leaves the plan. Small and bounded, but unbounded per photo while the user edits.
- render/ahead.rs:267 any_pending (used by neighbours_pending, render.rs:1903): it now counts any Pending entry, including one a view adopted (ours: false) and one whose job the grid's scroll trim (evict_thumbs_within) dropped without telling the record. On main, a thumbnail counted only while its slot was in `pending`. Effect: a stale entry keeps the Linux 2 s repaint tick in Detail (look_ahead.rs:298) until the next remember_ahead_thumbnails sweep. Filter on self.pending in neighbours_pending, as main did.
- drop_ahead_work (render.rs ~1405) bumps the revision on every frame outside Detail while a let-go decode or thumbnail still runs. Harmless, but the comment says it is cheap when there is nothing to drop, and here it isn't nothing.
- docs/gpu-pipeline.md:659: the line is longer than the paragraph's wrap.

Root cause
- Thread on Slot::Preview (PRRT_kwDOU1ac_M7JOkq0, _M7JOqFX, _M7JQZ99): settled at the root. Which slots leaving Detail drops is now one exhaustive match (Slot::only_in_detail, render.rs:849), with no wildcard, so a slot added later must be placed in it. The queued Preview job is dropped, and its quick_tried mark is cleared only when drop_queued removed it (is_queued && drop_queued, render.rs:1359). A finished texture stays. Verified: with Preview mapped to false, leaving_detail_drops_the_loupes_queued_stand_ins_and_asks_again_on_return fails (:3828).
- Unsettled plan (PRRT_kwDOU1ac_M7JOqFO, _M7JQZ-C): settled at the root. Leave works from the renderer's record of attempts, not from made_for, and look_ahead::clear is ungated. Tests cover both paths. I tried to reach the fault another way (no photo, a plan that did not settle, a library switch) and found none.
- Failed stand-in retried (PRRT_kwDOU1ac_M7JOqFU, _M7JQZ-H): settled. drop_ahead_work touches only Pending entries, and Done and Failed stand-in entries stay. Verified with the variant "leave also forgets finished entries": the table test fails at :4020.
- The deeper cause the author names (per-slot marks, each cleared by its own rule) is real. Replacing prefetched, ahead_thumbnails, ahead_cost, ahead_orphans and quick_tried-for-QuickAhead with one Attempts record removes it for stand-ins, decodes and thumbnails in flight. The new Unreadable outcome reintroduces a hand-kept failure record (finding 1).
- Size: the PR is +1453/-146 over 12 files. d6 alone is +763/-169, and a 325-line module answers three Low threads whose bot fixes were one-liners. The consolidation itself is net-justified, because it deletes five maps and the special rules d4 and d5 added. The Unreadable outcome, request_thumb_unless and the skip closure are the part a simpler rule makes needless (see finding 1).

Regression pass (whole diff vs main; inputs whose result differs)
- Leaving Detail (grid, Compare, Reference, Survey, Map, People; control channel view change): the stage caches of Main, Region, RegionBefore, Before and Hover are freed at once instead of after the idle trim. Queued jobs of those slots, and of Preview and QuickFull, are dropped. A running job finishes, and its picture is kept unless a newer request of its view was queued behind it. Intended (#6792).
- An edit queued when Detail is left is rendered on return. The loupe then shows the last finished picture, which is the one shown at the moment of leaving, and then the new render. No wrong photo appears in between: the Main texture is the same photo, and the second window renders its own Slot::Second. Intended.
- Scopes, histogram, curve histogram, Compare, Second, Slide and Import keep their stages and queued jobs (only_in_detail is false for them). Same as main.
- Zoom back to Fit: Region and RegionBefore stages and queued jobs are dropped through drop_stages. Intended.
- forget_all: every view's stages are retired, in web workers too. Intended.
- Web workers: retire message plus epoch, so a job posted before the retirement renders without stages. Tests in wire.rs cover it. Intended.
- Look-ahead outside Detail: queued stand-ins, decodes and own thumbnails are dropped. Running stand-ins are detached, with their memory counted until they end. Running decodes and thumbnails are let go and their results used. On main all of these ran on in the grid. Intended.
- Return with nothing dropped: no re-plan (as main). Return after a drop: the same plan asks for exactly the dropped work. Intended.
- Detail with no photo after an unsettled plan: queued neighbour work is now dropped (main kept it). Intended.
- A neighbour thumbnail whose camera preview was unreadable: on main it was read again on every step. Now it is not, while its key stays and it is in the plan, even after the renderer's retry signals. Not asked for by #6792 (finding 1).
- neighbours_pending: now true for a Pending entry whose job is gone or a view's (nit).
- A grid request that replaces an adopted look-ahead thumbnail: supersede_ahead in Renderer::request removes the entry. Same as d5. Trashed, hidden and duplicate photos: no condition on them changed.

Thread replies: all seven lines are true on this head, apart from the scope point in finding 1 (the reply to _M7JQZ-H says an unreadable camera preview "stays recorded under its key", which is accurate and is the behaviour finding 1 questions).

Checks run (on b752d8494, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-ui-egui -p lightcraft-web --lib -D warnings: clean. With --tests: errors only in six test files this PR doesn't touch (icon_button_tests, tests_text_button, date_picker interaction_tests, history_sdk_action_tests, point_color_controls_tests, red_eye_controls_flow_tests).
- lightcraft-ui-egui lib tests, filtered: render::ahead 2, render::thumbnail_tests 114, render::thumbnail_memory_tests 25, look_ahead 15, leaving_detail 7, leaving_the_loupe 5, stand_in 18, preview_limit 88 (1 ignored). All pass.
- lightcraft-web lib tests: 92 pass.
- cargo xtask wasm: passes. The 13 ui-egui warnings include none in changed lines (two in detail.rs:1479, untouched).
- Variants (built and run, then reverted): Preview removed from only_in_detail, which fails :3828. Leave also forgets finished entries, which fails :4020.
- Probe for finding 1 (above), which fails.
Checks not run: the full ui-egui suite (memory), cargo xtask ci, a desktop or browser run, measured memory, slideshow / running mask or denoise round trips in a live app (checked by reading only: those don't use Detail's stage slots).
