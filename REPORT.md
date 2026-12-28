Reviewed: 20ea006549faa01b21c41639fa834dab796d7350
Verdict: NOT CLEAN

Review of claude/7189-d1 (one commit on upstream/main bc6d81685). The sidecar reads are out of scope, as the brief says.

## Root cause
Main decides whether a promotion needs a new Smart Preview with an ORF-only special case: for any other raw it looked only at the sensor names and an old facts-less file, never at the Smart Preview built from the embedded preview (previews.rs:1870 on main). The commit removes that special case: one rule for every raw (no usable sensor Smart Preview, and a file at the photo's own names or at the sensor names), so this is a fix of the cause, not of the symptom. But one of the three callers, Relink (missing.rs:249 held_back), runs that build synchronously inside photo.relink, which the desktop app runs on the UI thread, so the wider rule brings a raw decode onto the UI thread in the ordinary case.

## Neighbour list (own, made before reading the author's)
Reload in the app (ui-egui/src/reload.rs:71, worker); photo.reload command (convert.rs:1382, synchronous, CLI/MCP); Recheck Preview-Only (recheck.rs:99 probe_job, worker; ui-egui/src/recheck.rs:47 toast for deferred); Relink / Locate Photo (missing.rs:249, ui-egui/src/menus/run.rs:3060 -> app.run, UI thread) incl. family copies at the destination; virtual copies with same and infrared settings (include_same_file_copies; infrared has no content-only name); ORF with with_orf true/false; disconnected chosen folder; changed content (relink to another file); damaged, newer-build and undecodable files; concurrent Smart Preview build (write fence); Undo (old files kept); wasm (all cfg'd out). Find Missing commit_find does not promote through this code. The author's list matches; it does not say which thread Relink builds on.

## Findings
1. Locate Photo freezes the window for a raw decode (missing.rs:249, previews.rs:1876). Steps: a raw this version could not decode was imported preview-only, its Smart Preview built; after an update that decodes it, the file is moved and the person uses Locate Photo. photo.relink runs on the UI thread (menus/run.rs:3060 -> app.rs:462 run -> session.execute), held_back calls the upgrade closure in place, and the closure now reads the whole raw again (with_verified_source) and decodes and encodes it. On main the same Relink promoted at once (it built only for an old facts-less file). The changed test relink_ignores_wrong_destination_pixels... proves the build runs inside the command (status true right after photo.relink returns). Not timed; one full extra read plus a raw decode, longer from a network share. Fix at that place: Relink must not build on the session thread. Ask the rule without the build (the split d2 plans for the sidecar reads) and, when a replacement is needed, relink but hold the photo preview-only with the warning to Recheck (which builds on its worker), or run the upgrade on a worker as Reload does.

## Regression pass (inputs whose result differs from main)
- Non-ORF preview-only raw with a current Smart Preview at its preview name: was promoted without one, now built first, held on failure. Intended.
- Non-ORF with a content-only file that has preview facts, or is damaged: was promoted, now built first. Intended (that file fits the preview-only photo).
- Content-only file whose facts can't be read (IO error): was held with "Cannot check the old Smart Preview", now a build is tried; Path::exists hides the error. Fine.
- No Smart Preview at all, usable sensor one, ORF (either with_orf), unreadable chosen folder: same as main.
- Write fence now includes the photo's own names for every raw: a Smart Preview build of the preview-only photo landing in between holds the promotion until the next Reload. Safe.
- Relink: everything above, now on the UI thread (finding 1).
Stuck for good: only while the build keeps failing (read-only or full Smart Previews folder, a raw whose full decode fails though the probe passes); the photo keeps a fitting Smart Preview and Reload/Relink warnings and the Recheck toast say why. Not harm.

## Notes
- User-visible help is now too narrow: photo.relink spec (missing.rs:1239) and the comments at missing.rs:231/294 and reload.rs:275 still say only "an old Smart Preview without decoder facts" is replaced; it is now any Smart Preview the photo has.
- In the changed Relink test, `build()["built"] == 1` counts the already valid file (previews.rs:2152), so it no longer shows a build; the status assert carries it.
- A virtual copy promoted in the same Reload after a failed build tries the same decode again (one per copy). Cost only.
- Body under "## Body" in the author's report is true of the code, apart from not mentioning that Relink builds while the window waits.

## New issues
None beyond the author's (disconnected chosen folder; main has it too).

## Checks
Ran (rustc 1.101.0 stable): cargo fmt --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); lib tests filtered smart_interpretation|relink|recheck|orf|promotion|held_back at RUST_TEST_THREADS=2: 152 passed. With previews.rs and smart.rs reverted to main: the new test fails at smart_interpretation.rs:1324 (photo.reload, no fitting Smart Preview) and the changed relink test fails at :391.
Not run: full engine suite, ui-egui and desktop app clippy/tests (not touched), wasm check (only cfg(not wasm32) code changed), xtask ci, timing of the Relink freeze.
