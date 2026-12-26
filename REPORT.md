# Issue 5635: stopped, needs a craft-develop change

Status: stopped before a fix, as the brief allows. No fix branch was pushed (claude/5635-fix has no commit).
Base checked: upstream/main e50f7bf733b6033e0cfe6b11422ca62c047e3d80. craft-develop pin: ef61dfcc77558e2c2caea9664c19b35c31a54456; craft-libs main has no newer export for this either.

Recheck: main still has the duplicate. ColorOps::bw_input (crates/pipeline/src/colorops.rs:105) repeats the mixer, Point Color, vibrance, saturation and local-hue part of craft_develop::colorops::ColorOps::apply. No open PR in lightcraft or craft-libs covers it.

Root cause: craft-develop's ColorOps::apply goes straight from the OkLCh colour entering the B&W mix to final Rec.2020 RGB. It exposes no function for that intermediate OkLCh, so the pipeline's B&W colour probe (finish.rs color_probe, used by the targeted B&W Mix drag in engine cmd/color.rs:221) keeps its own copy.

Why no fix without craft-develop: the only public route is apply's RGB output with the B&W mix and grading turned off, then back to OkLCh. That is not exact: it adds a round trip, it loses the hue whenever chroma reaches zero (saturation -100, local saturation -100), and near-neutral hues become rounding noise. The probe needs the hue at zero chroma (sample() takes a circular mean of it, and the test bw_probe_keeps_rotated_band_weights_when_desaturated pins it). A second, desaturated call to recover the hue still fails when the mixer or a Point Color drives chroma to zero, and it clones the ops per pixel. That would replace a clear duplicate with a lossy workaround, so I stopped.

Proposed fix (two PRs):
1. craft-libs: split ColorOps::apply. Add a public ColorOps::lch_before_bw(&self, lab or rgb, local_sat, local_hue) -> [f32; 3] holding the mixer, Point Color, vibrance, saturation and local-hue steps of the slow path, and have apply call it, keeping its chroma-only fast path. Renders stay byte-identical because the arithmetic and its order do not change.
2. lightcraft: move the craft-libs rev (its own PR), then make bw_input call ops.lch_before_bw, and pin it with a test against ops.apply on saturated and near-neutral colours.

Finding worth knowing: in every reachable state the B&W mix and the colour mixer / Point Color never run together. craft-develop's ColorOps::new turns the mixer off and drops Point Color samples when is_bw(s), and the engine asks for the B&W probe only under the same predicate. So only bw_input's vibrance, saturation and local-hue part is live. Its mixer and Point Color branches run only in the synthetic test retained_bw_input_matches_shared_render_band_by_band.

Tests and checks: none run, because nothing changed. The existing pin test retained_bw_input_matches_shared_render_band_by_band (colorops.rs:313) already compares bw_input band by band against the shared render on three colours.

Follow-ups:
- crates/pipeline/src/colorops.rs:313: the pin test has no Point Color and no near-neutral colour. Near-neutral would also be a weak check, because the B&W mix scales its effect by chroma.
- crates/engine/src/cmd/color.rs:220: repeats craft_develop::colorops::is_bw inline instead of calling it. A new monochrome profile prefix would make the probe choice disagree with the render.

Draft PR title (for the lightcraft half, after the craft-libs change lands):
Use craft-develop's pre-B&W colour stage for the B&W colour probe

Draft PR body:
The B&W Mix colour probe kept its own copy of the colour step that runs before the B&W mix: mixer, Point Color, vibrance, saturation and the masks' hue shift. A change to the shared step could make the probe pick different bands than the render uses. This moves the craft-libs rev to the version that exports ColorOps::lch_before_bw, and has the probe call it, so there is one definition. Renders are byte-identical. A test pins the probe against the shared render on saturated and near-neutral colours.

Fixes #5635
