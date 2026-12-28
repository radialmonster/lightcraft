Reviewed: b698a83c453afd5be0c4fbd57741395581696865
Verdict: CLEAN

Review of claude/7189-d3 (d1 20ea00654 + b698a83c4) on upstream/main bc6d81685, FINISH NOW scope: the d3 commit, finding 1 and the notes of claude/report-7189-d1-review, direct callers. Sidecar reads are out of scope, as the brief says.

## Root cause
Finding 1 came from one closure that held both the question "does this promotion need a new Smart Preview?" and the raw decode that answers it, so Relink (run by photo.relink on the desktop UI thread) could only ask by building. d3 splits the question out (PromotionCheck::plan, previews.rs:1864): Relink asks only that (missing.rs:250) and holds the photo, while Reload and Recheck run plan plus the build on their workers (reload.rs:317, the only other caller). This removes the cause rather than hiding it: no path in Relink reaches the build any more (grep: promotion_upgrade has no other caller), and the counting loader in the new test proves 0 raw reads.

## Neighbour list (own)
Relink of the photo and family copies at the destination (held_back loops over promoted members); photo.reload and Reload in the app (worker), library.recheckPreviewOnly and the automatic Recheck at library open (ui-egui/src/recheck.rs:14, worker); undo/redo of the held relink; ORF destination (with_orf false -> promoted as before); disconnected chosen folder (Ok(None), as before); plan errors (held with reason, as before); wasm (all new items cfg(not wasm32)); desktop display of warnings. The author's list matches.

## Brief questions
- Relink never reads a raw for a build: yes; promotion_needs_replacement only does stats, one read_dir of a chosen folder and one Smart Preview load, which main's Relink also did on the UI thread.
- Held photo stays usable and is promoted by Reload and Recheck: yes. facts_for/keep_stamp keep preview_only and the old stamp, the Smart Preview is untouched (test asserts status unchanged), and Reload promotes it with a sensor Smart Preview (tested). Recheck runs the same upgrade_job (tested by promotion_replaces_..._on_reload_and_recheck), and because the old stamp is kept the photo stays preview_only_stale and is rechecked automatically at the next library open.
- Undo: restores path and preview-only state, keeps the Smart Preview; redo holds again (tested).
- Photos held that main promoted: a non-ORF preview-only raw whose Smart Preview was built from the embedded preview (main promoted it and its fitting Smart Preview stopped fitting, the issue itself); and a facts-less old file (main built on the UI thread). Holding is no harm: the photo keeps a working offline preview and its edits; nothing is lost.
- The three changed Relink tests now assert what a person wants (relinked, still shows its preview, warning names Reload; then Reload gives sensor pixels and keeps the old file for Undo). All four Relink tests fail with d1's held_back restored (run).
- Missing toast: the person is not left with nothing. The held photo keeps the preview-only badge on its thumbnail (thumb.rs:779, tooltip) and the Edit/Info "Preview only" notice with a Reload from Disk button (widgets.rs:407); its kept stale stamp makes the next library open recheck it on a worker with the toast "1 raw can now be developed from its raw data". So the missing toast is a new issue, not a finding.

## Regression pass (inputs whose result differs from main)
- Non-ORF preview-only raw with a current Smart Preview at its preview name: Reload/Recheck build first then promote (intended); Relink holds with warning (intended, was promoted at once).
- Same with a facts-less content-only file: Reload/Recheck as on main; Relink now holds instead of building on the UI thread (intended, finding 1).
- No Smart Preview at all, ORF destination with with_orf false, unreadable chosen folder, non-raw or still preview-only destination: same as main.
- Plan error (unreadable identities, retired folder): held with reason, as main.

## Findings
None.

## Notes
- RELINK_HELD (missing.rs:284) reads backwards: "Reload or Recheck ... decodes the raw once its Smart Preview is rebuilt"; Reload rebuilds the Smart Preview by decoding the raw. Suggest "Reload from Disk or Recheck Preview-Only Photos rebuilds its Smart Preview from the raw and then decodes it."
- The preview-only explanation in the badge tooltip/notice still says the variant can't be decoded yet, which is untrue for a held photo; the Reload button next to it is right.
- No test runs a held photo through library.recheckPreviewOnly; it shares upgrade_job with Reload, so not a gap in behaviour.
- The Body under "## Body" of claude/report-7189-d3 is true of the code.

## New issues
- Desktop window drops photo.relink warnings. Steps: preview-only raw with a Smart Preview, update LightCraft so it decodes, move the file, Locate Photo. Happens: relinked, still preview-only, no message until the next library open's Recheck toast. Should: a toast with the warning. ui-egui app.rs shows command warnings only for photo.convertToDng. Main has it too (main's failed-build hold was silent).
- From d1, still open: a disconnected chosen Smart Previews folder promotes a non-ORF without a replacement (previews.rs plan, read_dir branch). Main has it too.

## Checks
Ran (rustc 1.101.0 stable): cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib filtered smart_interpretation|relink|recheck|promotion at RUST_TEST_THREADS=2: 142 passed. With missing.rs restored to d1: 4 relink tests fail (the new one and the three changed).
Not run: full engine suite, ui-egui and desktop clippy/tests (not touched), wasm check (only cfg(not wasm32) code changed), xtask ci, e2e.
