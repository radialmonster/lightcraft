Review of PR 6997, commits 776e8009b and ceb8463de (claude/6997-d1 head ceb8463de) on PR head daecc37b8

Verdict: NOT CLEAN

Findings (most severe first)

1. P2: the web worker drops spot_basis, so on web the catalog and the render still measure on different inputs (the P2 / JIJOG finding is not settled there).
   apps/lightcraft-web/src/wire.rs:40-56 (WireJob has no spot_basis field), wire.rs:221-233 (WireJob::info() builds SourceInfo with ..Default::default(), so spot_basis is None), wire.rs:376 (src.info_or(job.info()) keeps header.spot_basis, i.e. None; crates/engine/src/media/source.rs:337).
   With None, plan_with goes back to the old branch (crates/pipeline/src/lib.rs:699-702): the decoded size and info.lens, which pinned_lens fills from the decode's own File correction. spot.add, photo.inspect, the Remove panel and the window preflight measure on media::spot_basis(p) (crates/engine/src/lib.rs:1027).
   Scenario: in the web build, a file whose decode finds a File lens correction that the catalog record lacks, lens correction on, spots near the limit: spot.add accepts a spot and photo.inspect counts it as rendered, but the worker's preview leaves it out (the case the new engine test covers on desktop). Demo photos in the web build: native_size is None, so the worker measures at each render's own size and the preview leaves out different spots from the export and from photo.inspect (the old demo thread).
   The docs (control-protocol.md:578-581, whats-new.md:31-33), the JIJOG reply and the PR-body paragraph all say spot.add, photo.inspect, the preview and the export agree; on web they don't.
   Fix: carry the basis on the wire: a serde-default `spot_basis: Option<SpotBasis>` on WireJob (derive Serialize/Deserialize on SpotBasis; EmbeddedLens already has them), filled from job.info.spot_basis in the WireJob constructor (wire.rs:~186) and set in info(). A wire round-trip test that the plan keeps spots_rendered's count would have caught it.

2. P3: render and thumbnail cache keys don't cover the catalog's File lens data, which now decides which spots render.
   crates/engine/src/media/quick.rs:233-242 (lens_key counts only Database and Chosen profiles: "the file's own correction changes only with the file ... existing thumbnails stay valid"), keys at crates/engine/src/media/session.rs:213-231 and :352, :555. Before this commit, the spots a render kept depended only on the decode (the file content, which the key covers). Now they depend on p.embedded_lens and p.width/height through spot_basis (quick.rs:261).
   Scenario: a photo imported before lens data was read has embedded_lens None, is edited with lens correction on, and has spots near the limit. Reload or the lens refresh reads the file's lens data and applies Op::SetEmbeddedLens with a File lens without changing the content (crates/engine/src/cmd/convert.rs:955-969; lens_ops adds no SetDevelop for an edited photo). spot_basis changes, so photo.inspect and spot.add now count fewer spots as rendered, but content_key, settings hash and lens_key are unchanged. The disk thumbnails and the in-memory previews made before keep showing the spots that are now left out until the settings change. (media.forget in lens_refresh.rs:472 drops sources only, not rendered thumbnails.) Undoing the op gives the reverse.
   Fix: when the settings have spots, put the spot basis into the render, thumbnail and view keys (a hash of size and any embedded lens), or have lens_key count a File lens when spots are present. Add a test: SetEmbeddedLens with a File lens changes the thumbnail key of a photo with spots.

3. Low: a refused pin drag carries its backlog to another photo.
   crates/ui-egui/src/panels/detail/retouch.rs:138-149: `behind` grows by every refused step and is applied in full on the next successful spot.update. The gesture holds only the spot index, not the photo, and the active-photo change doesn't clear it (no gesture = None on navigation; app.rs:434 clears Brush only).
   Scenario: drag a pin into a refused stretch (behind grows to, say, 0.4), press an arrow key while still holding the button: the next drag step sends move [0.4+dx, ...] with the same index to the new photo's spot, which jumps across the photo. Before this commit only per-frame deltas leaked.
   Fix: keep the photo id in Gesture::SpotMove and end the gesture (endInteraction, drop behind) when the active photo differs.

Checked and fine
- Every other path that builds a render's SourceInfo gets the basis: render jobs, Before and snapshot renders (session.rs:270, 403, 478), source_info_of / source_facts (cache.rs:377-392, info_or), smart previews (smart.rs:712 sets None and info_or takes the header's), files/load.rs, the Fit path (source.rs:424 keeps it), aidefringe (info_or), export estimate (export/prepare.rs:514) and window preflight (session.rs:645) through photo_spot_view. Virtual copies carry their own width and embedded_lens. Merges and negative framing don't plan spots (negative.rs:193 frames only).
- Photos at or under the limit: plan_with only truncates, and SourceInfo isn't hashed into any key (no Debug-format key over it), so their pixels and keys are unchanged. Photos with 0x0 catalog size now measure at 1x1 on both sides: they agree, and they can only over-count.
- count-areas: only a dev-dependency feature of engine (resolver 3). Normal and release builds of the binaries don't enable it. The counter is thread-local, so it doesn't race at RUST_TEST_THREADS=2.
- SpotBudget adds in the same order as rendered_spots and stops at the same point. Opacity: the renderer drops opacity <= 0 and non-finite values (pipeline spots.rs:736, 809), which matches area_in. A tiny positive opacity that rounds to 0 in f32 is over-counted, which is safe.
- The Remove panel cache key (library generation, catalog revision, photo, ptr_eq of the settings Arc) covers every input of spots_rendered. Interaction previews give a new Arc, so it recomputes as it should. The singular/plural label is right.
- The drag catch-up within one photo, undo during a drag (refused steps only accumulate) and the end of the drag (the spot stays at the last allowed place) are fine.

Reply lines and PR text
- JIJOG reply, the report's item 1, the docs and the PR-body paragraph are untrue for the web build (finding 1). Everything else is accurate. The other replies (JIJOM, JIJOP, JIJOR, JIJOT, JIJOU, REVIEW) match the code.
- Draft reply, PRRT_kwDOU1ac_M7JK9H1: Agreed: the merge will take the next free RENDER_CACHE_VERSION on main (107 if still free), so caches written by main rebuild. That doesn't cover everything: the spots a render keeps now depend on the catalog's own lens data and size, which lens_key leaves out for a file's own correction. The render and thumbnail keys will also hash that basis when the settings have spots, so a reload that only adds the file's lens data re-renders.

Nits
- The new engine test a_render_leaves_out_the_spots_the_catalog_counts_whatever_lens_its_decode_finds uses a demo photo, while its doc speaks of a replaced original. It still exercises the info_or path the scenario needs.
- Two commits for one round: squash at merge, as the author says.

Out-of-scope follow-ups
- Gesture::SpotMove (and other detail gestures) survive an active-photo change: crates/ui-egui/src/panels/detail/retouch.rs:136-155 on main sends spot.update by index to whichever photo is active. Scenario: change photo mid-drag and the new photo's spot of that index moves.

Checks
- Ran: rustfmt --check (edition 2024) on every changed .rs file: clean. CRLF scan of the diff: none. Other vendors' names in the new prose and commit messages: none.
- Not run (review by reading, as the brief asked): cargo builds, clippy, lib tests, the wasm check, the reverted-test runs, GPU paths, the web worker.
