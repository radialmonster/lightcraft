# Review of claude/2556-r3 (e0692b307, one commit on upstream c652b3c11), part of #2556

Verdict: NOT CLEAN (one low finding; the r2 review's findings are settled)

## The r2 review's findings
1. Refused spot edits are dropped silently: settled. LightcraftApp::run_typed (crates/ui-egui/src/app.rs:480) shows a toast for any refused spot.add or spot.update. Every site the r2 review listed (retouch.rs:145 and :265, crop.rs:1137 via apply_slider_out, brush.rs:94, menus/run.rs:153) and both spot.add sites call app.run, which goes through run_typed.
2. Copies of one photo leave out different spots: settled at the root. The plan measures at native_size(src, info) (crates/pipeline/src/lib.rs:687). Through info_or (media/source.rs:333), a decode without its own native size takes the catalog's (media/quick.rs:252). The engine measures at the catalog's size too, through photo_spot_view (engine lib.rs:1025), so the plan, export/prepare.rs:514 and media/session.rs:643 agree. The rounding is gone. With the plan reverted to the source's own size, a_smaller_copy_leaves_out_the_spots_the_original_does fails (I ran it).
3. A crop angle past 45 degrees gets around the limit: settled. SpotView::new keeps crop.bounded(w, h) (develop settings.rs). With bounded taken out, a_turned_crop_holds_every_spot_it_shows fails (I ran it).
4. Points per stroke: not limited, and the commit, whats-new and PR text now say so. "About 16 s" is gone.
5. Auto Upright and lens differences, and crop, paste, sync and presets not being checked: disclosed as follow-ups. The Remove panel line now also covers a tighter crop.
Versions: RENDER_CACHE_VERSION goes 105 -> 106. Upstream main is still at 105. No process bump is needed.

## Ordinary photos stay byte-identical to main
This holds by construction. The plan changes the settings only when rendered_spots < spots.len() (pipeline lib.rs:689-691), and the loupe-window check does the same (media/session.rs:645). Export's snapshot estimate passes the same full slice when nothing is cut. A list under the limit therefore reaches every renderer unchanged. The develop test for an honest list (4,000 dust spots, 40 of the largest, 20 strokes, at several crops, turned and narrowed) asserts that all of it renders. I did not render ordinary photos on main and on the branch and compare the bytes.

## Findings
1. Low (AGENTS.md rule 15; present in r2 as well, which the r2 review missed): the Find Dust Spots button ignores overLimit. crates/ui-egui/src/panels/right/crop.rs:1053-1062 reads only r["added"].
   Scenario: a photo's spots are at the limit and the person clicks Find Dust Spots. It finds 12 spots and adds none, and the toast says "No dust spots found". Or it finds 10, adds 3, and the toast says "Healed 3 dust spots" with no word about the other 7.
   whats-new says Find Dust "say[s] how many they left out", but that is true only of the command result, not the app.
   Fix: when overLimit > 0, add the count to the toast (for example "{n} not added: past the spot area limit"). Find Blemishes and Find Film Defects have no app buttons, so only this one site needs it.

## Nits
- Cost: plan_with now builds spots::view on every render, even for a photo with no spots (pipeline lib.rs:687-688). That builds a Frame::with_lens, whose constrain_to_image searches the crop edges when a lens correction moves pixels. It costs once per slider frame. Not measured. Guarding with `if !settings.spots.is_empty()` makes it free for most photos. The same goes for export/prepare.rs:514 and media/session.rs:643.
- A photo whose catalog size is still unknown (width or height 0) gets no native_size from quick.rs:252. Each copy then measures at its own size, and the engine at 1x1. At the limit, its preview and export can disagree by a spot. This is rare and transient.
- The PR text's process note admits a force-push to claude/2556-r3, which the lane rules forbid. It touched only that branch.

## Claims in the PR text against the code
They match. The toast covers every listed path. The measurement uses the original's size. The crop is bounded. overLimit is returned by all three finders. photo.inspect returns renderedSpots and spotsLeftOut (query.rs:513). The Remove panel line is translated through tr_format, in English only. The single exception is "say how many they left out" in the app, which is finding 1.

## Out-of-scope follow-ups
- These are already listed in the PR text and in #2556: the number of points per stroke (pipeline spots.rs stroke_weights and pinned_distances), and the engine measuring Auto Upright and the lens differently from the render.

## Checks
Ran, with RUST_TEST_THREADS=2:
- cargo fmt --all --check: clean.
- clippy -D warnings --all-targets for lightcraft-develop, -pipeline and -engine: clean.
- develop lib: 106 ok.
- pipeline lib, filtered to spots, release: 59 ok.
- engine lib, filtered to spot, release: 43 ok.
- Revert checks: both a_smaller_copy_leaves_out_the_spots_the_original_does and a_turned_crop_holds_every_spot_it_shows fail with their fix reverted.
- No CRLF in the diff, no scratch files, no other vendors' names in the new prose.
- ui-egui lib filtered to spot_stroke (debug): 12 ok, the two new tests included.
Not run:
- the wasm check (no wasm32 target here);
- GPU tests;
- ui-egui clippy;
- the full ui-egui suite;
- full cargo xtask ci;
- a pixel comparison of ordinary photos against main;
- revert checks of the ui-egui tests;
- an app screenshot.
