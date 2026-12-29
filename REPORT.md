Reviewed: 713539e3d136f5c991b0460e84e97e4bec8ac467
Verdict: NOT CLEAN

Review of #1425 at claude/1425-w5: only commit 713539e3d (on f7e20a97f, judged CLEAN in the w2 review), against thread PRRT_kwDOU1ac_M7J6VU6 (job.rs:1359).

## Neighbour list (mine, made before the author's)
- promote_browsed's only caller, sort_by_library (job.rs:1356-1361); browsed file changed / convert_dng (job.rs:1344-1355): go through the probe loop, untouched.
- Probe-loop override (job.rs:1668-1716): same tell_anyway rule, untouched.
- Commit Promote arm (commit.rs:1160-1188): check_promotions (1060) runs before, on the base hash; new_hash/by_base/trash.purged feed import_content_hash (448) as in the Ready arm (1251).
- The photo's own data when its key becomes :dup<id>: Session::apply (engine lib.rs:1758) sees a changed hash -> media.forget (in-memory pixels, re-decoded once) and faces.content_replaced (embeddings and the scanned mark only; named regions live in meta.regions and stay; a Local photo is not searched). Previews are keyed by id, not hash. Edits, rating, stack, albums untouched (test checks rating and stack). sidecar.rs:500 and missing::stored_hash compare without :dup, so the reload/missing checks do not see it as changed.
- Undo: SetContent is in the import op group; its inverse restores the base hash, then SetLocal brings it back to Local.
- Later re-import of the same file: by_path finds it -> path duplicate. Another file with that content: by_hash only holds base hashes (filter at job.rs:1443), so the first library photo stays the owner; the :dup photo never blocks or is blocked.
- Restore: a trashed library match, not Fresh: ticked -> copy promoted with :dup (as for an unbrowsed ticked file); Fresh -> the trashed one is purged, no :dup, not counted importedAnyway (same as the Ready arm).
- Two ticked browsed copies of one new content in one batch: the first owns new_hash, the second gets :dup; across batches by_base has the first.
- Watch import skips Promote. Web/wasm: shared code. No cfg(windows)/macos/wasm code uses promote_browsed (private, one caller); tests: see finding 1.

## Regression pass (inputs whose result differs from f7e20a97f)
- Browsed unchanged file, library content match, ticked, distinct file: content duplicate -> promoted with :dup<id>, importedAnyway +1. Intended (the thread).
- Same, ticked, the library photo's own file under another name: content duplicate -> path duplicate naming that photo. Intended (stays refused).
- Same, ticked, identity can't be told: unchanged (content duplicate).
- Unticked: tell_anyway returns None -> unchanged content duplicate. No match: unchanged (index_hash, promoted).
- :dup-keyed browsed hash: filtered as before.

## Findings
1. Test failure on Windows CI (blocks). crates/engine/src/tests/import.rs:7173-7175 makes the link only under #[cfg(unix)], but 7179 imports it and 7208 does `browsed(&s, &link).unwrap()` on every platform. On Windows no file exists at `link`, so there is no Local record and the unwrap panics. ci-windows.yml runs the engine tests for this pull request (it lists crates/engine/src/import/job.rs and crates/engine/src/tests/import.rs in its paths). Fix: as the other link tests in this file do (10267-10270, 10403-10406), take the link only `if cfg!(unix)` (leave `link` out of the local import, the importAnyway list and the last block elsewhere), or put the whole link part under #[cfg(unix)]. Not run on Windows here; read from the code and the workflow.

No other finding. The reply text for PRRT_kwDOU1ac_M7J6VU6 is true of the code (promoted under its Local id with edits and stack, own key, counted; the library's own file stays refused; untold stays a content duplicate).

## Root cause
The thread's fault was that the Import Anyway override was asked in only one of the two places that decide a file's content match: the probe loop, not promote_browsed, which an unchanged browsed file takes. The commit puts the same identity-checked decision (tell_anyway -> KnownFiles::same_file) into promote_browsed and the same import_content_hash into the commit's Promote arm, so both paths now share one rule rather than a special case; I found no third path (changed/convert_dng browsed files and new files already go through the probe loop). This removes the cause, not a symptom.

## Notes
- The :dup key on a promoted photo drops its in-memory decoded pixels and face embeddings although the bytes are the same (engine lib.rs:1758-1763); a re-decode and re-embed once, nothing lost. Could pass it through preserve_faces; not needed.
- Parity text change is accurate.

## New issues
None.

## Checks
Ran (rustc 1.101.0 stable, RUST_TEST_THREADS=2): cargo fmt --check -p lightcraft-engine (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); engine lib tests filtered import:: : 435 passed, 0 failed; the new test with job.rs and commit.rs reverted to f7e20a97f fails at tests/import.rs:7194 ((0,1) vs (1,0), content duplicate), passes with them.
Not run: Windows tests (finding 1 is from reading the code and ci-windows.yml), wasm check (no cfg-dependent change), ui-egui and desktop (untouched), full engine suite, cargo xtask ci.
