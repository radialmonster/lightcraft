# 6979-d1: merge main, and the Linux shard's Missing Photos failure

Branch claude/6979-d1, head 3a28dd27a: the PR head 59b5a57d9 plus one merge commit of upstream/main 9ec9a6037.
Base sha (upstream/main) 9ec9a6037. Nothing else changed: the merge's diff against main is still only the PR's
four files (crates/engine/src/lightroom_catalog.rs, lightroom_catalog/tests.rs, docs/lightroom-catalog-import.md,
docs/whats-new.md).

## Merge
Conflicted file: docs/whats-new.md only (Unreleased). Both sides kept: the PR's "Catalog crops from cached XMP
follow the photo's orientation" entry first, then main's entries unchanged. lightroom_catalog.rs and tests.rs
merged without conflict. No catalog, look or cache version number is involved.

## The Linux shard failure: not caused by this branch, a race in main's own test
Failing test: tests::panels::a_count_overtaken_by_edits_still_shows_a_file_that_is_gone, panels.rs:2718,
"the check has not returned".

Can this branch cause it? No. The branch changes only the catalog import's crop path (merge_catalog_xmp ->
catalog_crop); nothing in ui-egui, availability.rs, missing_count.rs or caches.rs, and the test imports no
catalog. Measured (RUST_TEST_THREADS=2):
- merge tree, alone: 30/30 pass; in its group (tests::panels::, 132 tests): 10/10 runs pass; the 88 "missing"
  tests: pass; alone under load (12 busy-loop processes on 4 cores): 38/40, 2 failures at panels.rs:2718;
  "missing" group under load: 8/8 runs pass.
- main 9ec9a6037, same binary build without the branch: alone 20/20; tests::panels:: 3/3 runs; "missing" pass;
  alone under load: 39/40, 1 failure at panels.rs:2718, the same assertion.
So main fails the same way at about the same rate.

Cause (for an issue of its own; not changed here). The test's probe gate holds only "the next probe of the file"
(panels.rs:2603-2606, slot.take()), but two workers check the same file (availability.rs: the ask worker for what
a frame asks, the sweep worker for the timed refresh). start_missing_refresh calls availability.invalidate(file),
which drops the cached answer, so the next frame's question about the photo (thumbnail and grid cells ask
is_offline every frame, e.g. thumb.rs:570, grid.rs:2069) queues an ask; the timed sweep starts in the same frames.
Whichever worker probes first is held; the other probes the real file unheld. Instrumented runs on main (eprintln
in the test's probe, timestamps; not committed), under load, 75 runs:
- 45 runs: the frame's ask is the held probe; the sweep waits behind it (availability.rs, the sweep waits while
  ask_worker); the test passes in about 0.6-1.3 s.
- 30 runs: the sweep's probe is held, and the frame's ask probes unheld 5 ms later, only 1 ms before the test
  removes the file: 433.8 ms ask probe "exists=true", 434.8 ms "removing the file", 463.9 ms sweep returns
  "exists=false" and is thrown away as older than the ask's answer (availability.rs sweep worker, "outdated"),
  then 15.44 s the ask worker rechecks after RECHECK (15 s) and finds it gone; the test passes in 15.5-16.2 s.
When load delays that unheld ask past the removal, it answers "gone" while the test still holds the "refresh":
the Missing Photos row appears before release and line 2718 fails. That is the CI failure.
The product behaviour is right (a newer answer replaces an older one); the test's assumption that its held probe
is the only check of the file in flight is wrong. Other symptoms of the same cause: in the 30 "sweep held" runs
the test passes only through the 15 s recheck against a 20 s limit (T), so a slow runner can also fail at "the
Missing Photos row never came"; the sibling tests that use the same gate (a_missing_photo_added_during_a_timed_
refresh_is_counted, a_photo_moved_during_a_count_is_not_missing_at_its_old_place, the KDE relink test) hold one
probe of a file that the frame may also ask about, so they can take the unheld path too. Suggested fix for that
issue: the gate holds every probe of the file until released (not only the next), or the refresh is started
without invalidating a file the frame asks about, so no unheld check of it can run.

## Regression pass over the whole diff
One changed condition in main's code: merge_catalog_xmp now runs catalog_crop on the packet's partial before the
masks. Inputs whose result differs from main: a catalog photo whose crop comes from the cached XMP alone (no
develop text, or text with an unusable crop) and whose catalog orientation is not upright, or whose crop is
straightened, or that the person turned in LightCraft before updating: the crop now lands in the photo's frame.
Unchanged: upright unstraightened crops (early return), packets without a crop or with a partial rect, usable
develop-text crops (they still replace the packet's), untouched rows (packet develop dropped). All intended by
issue #6950. Outside reader's pass: no UI-thread work, no messages, no background jobs, no fixed waits in the
PR's test.

## Thread and review replies
PRRT_kwDOU1ac_M7JQZDn: Merged current main; both release-note sections are kept. The shard 4 failure is in main's own test and not reachable from this change: it fails at the same line on main under load (1 of 40 runs, 2 of 40 on this branch), because the test's gate holds only one of two checks of the file; details for a separate issue are below in the review reply.
REVIEW: Conflicts resolved by merging main (only docs/whats-new.md conflicted). The Linux failure reproduces on main 9ec9a6037 under CPU load at panels.rs:2718: the test holds only the next probe of its file, and when the timed sweep takes that hold, the frame's own check of the same file runs unheld and can find the file gone before the test releases its hold. Engine lightroom_catalog and crop tests, the Missing Photos tests, fmt and engine clippy pass on the merge.

## Checks
Ran on the merge tree: cargo fmt --all --check ok; cargo clippy -p lightcraft-engine --all-targets -D warnings ok;
engine lib tests "lightroom_catalog" 149 passed, "crop" 134 passed; ui-egui lib tests "missing" 87 passed,
1 ignored; tests::panels:: 132 passed (10 runs); the failing test alone 30/30 and under load 38/40 (as above).
Ran on main: the same ui-egui runs as listed above.
Not run: cargo xtask ci, the full ui-egui or engine suites, wasm check, Windows/macOS, the PR test against the
reverted fix (earlier rounds did; no code changed in this round).

## Follow-ups
- New issue: flaky Missing Photos refresh tests in crates/ui-egui/src/tests/panels.rs (cause above). Not changed here.

## PR body (full, final state)
Title: Catalog import: turn a crop from the cached XMP into the photo's frame

A catalog's cached XMP places its crop on the image as the camera stored it, like the catalog's develop text. The
text's crop was turned through the catalog's orientation and the photo's own Rotate / Flip, and so were the
packet's masks, but the packet's crop was applied as written. A portrait or turned photo whose crop came only from
the packet (no develop text, or text with an unusable crop) was cut in the wrong place, and a straightened crop
leaned the wrong way.

The packet's crop now goes through the same frame as its masks, with the same code the develop text uses. Upright,
unstraightened crops are unchanged, and a usable crop in the develop text still replaces the packet's.

Tests: cached_xmp_crops_land_where_the_develop_texts_do compares the packet path with the develop-text path for
all eight catalog orientations, straightened and not, with and without a stored size, and with a rotation the
person made before updating.

Checks: fmt, clippy -D warnings for the engine, the engine's catalog import and crop tests, and the ui-egui Missing
Photos tests pass on the branch merged with current main. Not run here: the full CI, wasm, Windows and macOS.

The earlier Linux failure (a_count_overtaken_by_edits_still_shows_a_file_that_is_gone) also happens on main under
load and is not touched by this change; it is reported separately.

Fixes #6950
