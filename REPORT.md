# 7029-d7 report (merge step)

Branch claude/7029-d7, head 10c559575 (one merge commit).
- First parent: claude/7029-d6, 12878029722d5bed83ff1d353ccdf64655f07580.
- Second parent: upstream main, a85c3e7a032e616eb31d96dd667009987891767c.
No version number changes: this pull request has no catalog format, look version or render cache version of its own.
The pull request's diff against main touches the same 17 files as before the merge. Nothing was lost or added, apart from what is listed below.

## Conflicts and how they were settled

Main added the Upright correction a paste or sync brings from its source photo (crate::upright_transfer: UprightSource, settle). paste_items and paste_settings gained an `upright` argument, and the three commands compute the source.

1. crates/engine/src/cmd/develop.rs
- paste_items: main's signature with `upright`, and main's settle call per target (that part merged cleanly). The body is this branch's: it does no measuring and returns failed/auto_wb/profiles empty, because PastePlan measures.
- paste_ops and main's bodies of develop.paste, develop.pastePrevious and develop.sync are dropped, as this branch had dropped them. All three commands are `PastePlan::new(..)?.run_here(s)`.
- The source each body computed moved into the plan (item 2).

2. crates/engine/src/cmd/paste.rs (no textual conflict, but the merge needs this change)
- What gained `upright: Option<UprightSource>`. It is filled exactly as main's command bodies filled it:
  - Paste: `s.clipboard_source` when it was taken in this library.
  - Paste from Previous: source_of(previous photo, its settings).
  - Sync: source_of(active photo, its settings).
- PastePlan::of takes `upright` and passes it to paste_items. That makes 8 arguments, so it has `#[allow(clippy::too_many_arguments)]`, as 32 other functions in the repository do.
- So every path settles the correction once, in PastePlan::of:
  - Paste, Paste from Previous and Sync.
  - In place (the command, wait:true, the CLI, headless MCP, web) and in the background (the app's worker).
  - With and without AI masks. The AI-mask paste's pending and queued commit writes items.settings, which paste_items has already settled.

3. crates/engine/src/segment/paste.rs
- paste_settings stays the cfg(test) wrapper over PastePlan::of, with main's `upright` argument. main's test paste_bounds_inference_work_before_cloning_the_clipboard_for_all_targets calls it with 5 arguments.
- paste_prepare and paste_commit are this branch's.
- The doc line names `upright` as main's does.

Where settle's reads of the target happen: at the plan. Settle reads three things of each target: its settings before the paste, its Photo.source, and its copy_of. All three are read when the plan is made. The plan's own check (Unchanged::check, cmd/negative.rs:760) refuses the write if any of them changed in the meantime:
- its settings, by comparing every target's DevelopSettings, which includes the orientation and the Upright;
- its file, by deleted, source and content key;
- an undo or redo, or another library.
copy_of never changes for a photo. The source side (the UprightSource) is captured at the plan, together with the partial it belongs to. So the background write puts exactly what main's in-place command would have put at the moment of the plan, or nothing.

Ordering is also as on main. main settled first and then measured (measure_unmeasured after settle). Here MeasurePlan::new and the Auto reads are planned from items.settings after settle. Auto reads (auto_reads_alike: profile, infrared, hot pixels, conversion) are not affected by geometry.

## Regression pass over the merge (what main added that touches this pull request's rules)

- New callers of paste_items / paste_ops: none outside these files. The whole repository was searched, cfg(windows), cfg(target_os = "macos") and cfg(target_arch = "wasm32") code included, for paste_items, paste_settings, paste_ops, PastePlan::of and PastePlan::new. The only users are cmd/develop.rs (the three commands), cmd/paste.rs, segment/paste.rs (the test wrapper and its test), tests/negative.rs and ui-egui negative_task.rs (PastePlan::new, unchanged signature). None is cfg-gated.
- Auto Sync (lib.rs, main's settle with source_of): it does not go through paste_items and this pull request does not change it.
- New reads on the window's thread: none. At the plan, the merge adds a clone of clipboard_source or a source_of (a clone of Source and the ids) and settle per target. These are matrix arithmetic, the same work main's command did on the same thread.
- New places that measure a negative: none. Main's previews change (a raw built with other camera profiles is Outdated, cmd/previews.rs) and its camera_profiles test only touch preview builds. Main's import/negative_read.rs change carries the sidecar frame into the import prediction. Neither touches read_batches, FrameRead::profiled, Unchanged or the source choice for Auto.
- Inputs whose result differs from main's in-place paste: none apart from what the pull request already changed (background reads, refusal when something moved). The Upright result is the same, as the new test shows.

## Tests added by the merge

- tests::negative::a_measuring_paste_with_an_upright_writes_the_same_from_the_background_as_in_place
  - For Paste, Paste from Previous and Sync, the source carries a conversion and an Upright correction, copied as convertNegative + geometry (no measurement).
  - There are two targets: a virtual copy of the source turned a quarter right, and another photo. Both are unmeasured, with their own scans in memory.
  - The paste runs in place, and in a fresh session through PastePlan::new, run and apply.
  - Asserts:
    - the background settings equal the in-place settings for both targets;
    - the copy's correction is the source's, turned into its frame, and differs from the source's matrix;
    - the other photo gets the mode and no matrix;
    - both targets are measured, and not with the source's measurement.
  - Without the change (paste_items given None in PastePlan::of) it fails at the turned-correction assert. Main's own tests transferred_upright_lands_in_the_target_photo_frame and transfers_in_every_frame_and_group still pass in that broken build, because their target already holds the turned correction with the same mode. Only the new test catches it.
  - Half-right version tried: the source passed for Paste only (None for Paste from Previous and Sync). The test fails, at develop.pastePrevious.
- media::tests::a_read_depends_on_the_camera_profiles_by_what_it_was_asked (the nit of the last review): a seventh photo is added. It is a raw whose original is offline, with a smart preview on disk. At Preview and at Thumb level it does not count (profiled false), and its read loads from the proxy (from_proxy). The block is cfg(not wasm32), as smart_dir is.

## Root cause

Unchanged from the last step: "this run depends on the camera profiles" is decided by what each read was asked (FrameRead::profiled), not by how it ended. The merge changes nothing there. The Upright is settled at the plan with the plan's own check, as above.

## Pull request text and What's New

What's New needs nothing: main has its own Upright entry, and this pull request adds no entry.

For the body, one sentence could go after the paragraph on what refuses the write: "The Upright correction a paste brings from its source photo is settled when the paste is planned, as in place, and an edit of a target before the write refuses it as any other edit does." This is optional, because the body's existing list already covers the refusal. The rest of the d6 body stays true.

## Threads

Both threads' answers stay true on this head:
- PRRT_kwDOU1ac_M7JQZKV: true. The merge did not touch Session::auto_wb_reads or its callers, and a_measuring_paste_reads_auto_white_balance_where_refresh_auto_wb_reads_it passes.
- PRRT_kwDOU1ac_M7JQZKX: true. auto_reads_alike and the AI-mask commit are unchanged by the merge, and the segment::paste tests pass (within the paste filter, 63 passed).
The d6 lines can be taken over unchanged, with "Checked on 10c559575" in place of "Checked on 1287802".

## Checks

Ran on the merge, RUST_TEST_THREADS=2, lightcraft-engine built with --features sam:
- engine lib filters:
  - negative 169 passed;
  - paste 63 passed;
  - auto_wb 45 passed;
  - upright 62 passed (main's tests_upright included);
  - journal 6 passed;
  - media::tests 45 passed.
- ui-egui lib filters: tests::negative 36, paste 89, sync 63 and kept_profile 9, all passed.
- cargo fmt --all --check: clean. git diff --check over the changed files: clean.
- cargo clippy -p lightcraft-engine --features sam --lib --tests -D warnings: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo xtask wasm: passes. Its 42 warnings are all in files this pull request does not touch (immich, import, claims, dialogs, panels and others).
- The revert and half-right builds described above.

Not run:
- cargo xtask ci.
- The full engine and ui-egui suites (the ui-egui suite runs out of memory here).
- ui-egui clippy --tests.
- GPU tests.
- Desktop control-channel and MCP runs.
- The engine without the sam feature: the sam build includes those tests.

## Follow-ups

These are carried over from d6, unchanged:
- Convert of a selection still works Auto out on the window's thread at its commit.
- The in-place paste caches neither its scans nor its Auto reads.
- Nothing checks a lens database reload between read and write.
