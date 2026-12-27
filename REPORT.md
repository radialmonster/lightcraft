Reviewed: 9f712ba6365d48acce64f477fa8967867f93cef7
Verdict: CLEAN

Pull request #7025 (red eye leaves a red at the noise level alone on signed raw shadows), whole diff against its merge base with upstream main. The newest commit, 9f712ba63, was read closely. Everything up to 26991c755 was reviewed CLEAN in claude/report-7025-d3-review.

What changed since that review
- git diff 26991c755 9f712ba63 touches only docs/whats-new.md (4 lines added, 2 removed). The parent of 9f712ba63 is 26991c755, so no other file or commit changed. The regression pass and the code findings from d3 still stand; I did not redo them.

Neighbour list (made before reading the threads)
The What's New text has to match every path that applies the floor and every path that skips it:
- CPU lin_cpu_with_alpha (pipeline lib.rs:978). The floor is black_noise only when signed_nr. Measured-look sources without signed_nr get Some(0.0), meaning no floor.
- The GPU's CPU branch and redeye_k (render.rs:1653). The floor is set only when signed_nr and the value is finite, else 0.
- Color Range pick (lib.rs:1340).
- black_noise returns None (no floor) for: not signed_nr; spots empty with pet eyes only; no tile to measure.
- signed_nr (lib.rs:761): info.raw, process >= V19, and both colour NR parameters present (nr_params(..).1 and nrc_params, from craft-libs local.rs:601/692).
- info.raw is true for every source the raw decoder opens (files/load.rs:338), every DNG kind and smart previews (quick.rs:263) included. Rendered files (JPEG, TIFF, PSD...) are false.
- Process numbers: the rule is >= V19, so V22 and V23 keep it.

Checking the What's New text word by word (thread PRRT_kwDOU1ac_M7JR1kx: which photos; thread PRRT_kwDOU1ac_M7JR1k5: quarter and half)
- "a red counts only from a quarter of the photo's measured noise at black, and fully from half of it": true. above_noise is smooth(0.25 f, 0.5 f, R) on the pixel's red channel (redeye.rs:177). The GPU does the same with sstep(0.25 f, 0.5 f, c.x) (map.wgsl:296). It multiplies the existing redness weight, so "counts" matches. The measurement is black_noise, the "noise at black" the code and the V19 row name.
- "raw photos": true. Every source with info.raw counts, whatever the demosaic or DNG kind (linear, mosaic, merged, smart preview). All of them keep signed samples under signed_nr. Rendered files never get the floor.
- "process V19 or later": true (>= V19; V20 and V21 render as V19).
- "with Color noise reduction on": true for the floor, which needs Color > 0 (nrc_params). The other part of the gate, nr_params' colour blend weight >= 0.01 at the render's detail scale, can switch it off for a very small render of a large raw (sigma ~1.5 x scale), such as a 128 px grid thumbnail. That thumbnail then renders as before, which the text allows ("all others are corrected as before"). Every V19 signed rule shares this gate, and the V19 row is worded the same way. Not a finding.
- "all others are corrected as before": true. Every other case has floor 0, and the arithmetic is identical to main (multiplier 1.0; WGSL select picks 1.0). Measured-look sources without colour NR get Some(0.0), so no floor (main does the same). Inside the stated scope, a frame with no measurable tile also gets no floor. The sentence says what the change is for, not that every such photo changes, so it stays true.
- "A red pupil that dark may keep a trace more red than before": consistent with the V19 row's measured figures (residual 25.1 to 25.6 % at two noise deviations, unchanged from four).
- The text agrees with docs/process-versions.md V19.
Both threads' requests are met, and the new text claims nothing the code doesn't do.

Regression pass
Nothing new: the newest commit is documentation only. The d3 list holds:
- eye_pixel: differs only for signed_nr with a measurement.
- black_noise: also measured for a red eye without spots.
- black_key: re-keyed by what the measurement reads.
- The detector is identical to main.
- Render cache 107.
Each of these is intended by #5638.

Findings
None.

Root cause (taken over from the d3 review, which I agree with; the newest commit adds no code)
- Cause: redness is judged by a ratio, (R - max(G,B)) / R, which says nothing about a red at noise level. On signed samples, a near-black R with negative G and B scores far above 1. The pixel is then replaced by its negative grey, which colour NR spreads as black.
- The fix removes this at the pixel: a red counts only as far as it stands above the frame's measured noise at black. CPU (above_noise) and GPU (redeye_k) use the same rule. Negative G/B gets no special case, so an out-of-gamut real red still counts.
- Other paths to the same fault (GPU kernel, the GPU's CPU branch, window renders, Color Range pick) all receive the same floor.
- black_key is keyed by what the measurement reads, plus whether it is taken.
- No flag, retry or per-caller special case: the single gate, signed_nr, is exactly where signed samples exist.
- The newest commit only rewords the user-facing note. The wording now matches the code's actual scope and thresholds; it doesn't hide any behaviour.

Tests
Unchanged since d3, where the half-right probes were run: floor removed, too slack, too high, black_key without the taken flag, and GPU without the floor. Every one failed as it should. The newest commit needs no test.

Architecture note (after a cache version change, loupe look-ahead may download a neighbour that is online only)
It is true on main, and broader than a version change:
- Grid thumbnails are the only jobs that carry cache_only, the online-only gate (media/session.rs:262).
- Loupe jobs and look-ahead neighbour jobs (prep.rs:280, queued_loupe_job, session.rs:598) carry no gate. Whenever the view cache misses, they render from the original at the Preview level. Reading an online-only placeholder makes the cloud client download it.
- The view cache key includes RENDER_CACHE_VERSION (session.rs:570). So every version bump, from any pipeline change and not only this one, empties it for every photo. The next loupe browse of a synced library then downloads up to ModePrep.ahead (default 5) neighbours ahead of the user.
- The same happens without any bump: for a photo with no kept view, or after an edit.
- In Develop mode it happens always: neighbour_job sets view_cache = None and decodes the source (prep.rs:285).
- Not caused by this pull request. It is worth one issue, framed at the root rather than at version changes. Suggested title: "Loupe look-ahead reads online-only originals". Scenario: a Dropbox-synced folder with online-only raws; open one in the loupe or in Develop. The next 5 photos are downloaded although the user never opened them.
- Fix: give neighbour prefetch jobs the same online-only check as grid thumbnails. Use a kept view if there is one, else skip the prefetch; the photo the user actually opens still reads its original.
- Priority: medium. It costs bandwidth and disk on synced libraries, and loses no data.

Nits
- None new. From d3: the Color Range pick also measures black_noise uncached when the photo has a red eye and no spots (small cost, one click).

Out-of-scope follow-ups
- Loupe look-ahead reads online-only originals (above): crates/engine/src/prep.rs:280 and crates/engine/src/media/session.rs:598 on main.
- From d3, still open:
  - red eye on measured-look sources without colour NR passes Some(0.0) (pipeline lib.rs:978);
  - noise_key re-fits on eye drags (lib.rs:792);
  - pupil detector on signed samples (#5638).

Checks
Run:
- git diff 26991c755..9f712ba63: docs only.
- Parent check.
- No CRLF in the commit.
- No other vendors' names in the new text or the commit message.
- Each claim in the text read against pipeline lib.rs, redeye.rs, map.wgsl, render.rs, engine files/load.rs and quick.rs, and craft-libs develop local.rs at the pinned rev ef61dfcc.
- Look-ahead and online-only paths traced in engine prep.rs, media/session.rs and media/quick.rs, and ui-egui panels/detail.rs.
Not run (the tree's code equals 26991c755, whose tests passed in the d3 review):
- builds, cargo tests, clippy, fmt, wasm check, cargo xtask ci, a GPU, the app.
