# Review of claude/6188-fix (753ea38f9) for #6188

Verdict: NOT CLEAN

The change does fix the 120-read-as-35 mm crop, but it does so by demanding positive 35 mm evidence (a clear density step on both long edges at the 24 mm band). Correct 35 mm strips with hidden holes whose long edges are thin, low contrast or soft, which main crops accurately, are now refused, and refused with a message that blames the format the user correctly chose.

## Findings

1. (major) crates/film/src/strip.rs:1018: correct 35 mm crops on main are now refused.
   The check needs refine_edge to report share > 0 on both edges, i.e. the 35th-percentile step across the columns must reach 0.15 (refine_row, strip.rs:659). Thin negatives and soft frame edges miss that, although main's lattice places the frame well. Made-up strips (holes hidden, Mm35 stated, test generator, k 6.5, angle 2°) with main's result and then the branch's:
   - picture contrast scaled to 0.35, 0.25 or 0.18 of the test default (thin / underexposed): main miss 0.003 at confidence 0.62 to 0.83; branch FormatMismatch.
   - the same with noise 0.05 or 0.1: same result.
   - both long edges fading over 6 %, 10 % or 20 % of the band (soft gate, flare): main miss 0.0005 to 0.0006 at confidence 0.82 to 0.97; branch FormatMismatch.
   - bottom edge alone fading over 20 % (shadowed foreground): main miss 0.006 at confidence 0.90; branch FormatMismatch.
   - image band 23 mm, a slightly small gate: main miss 0.010 at confidence 0.97; branch FormatMismatch. It fails the 6 % band tolerance, which main only used to choose between the found and the predicted rows.
   - Half (18 mm) and Pano (65 mm) at contrast 0.3: main miss 0.000 / 0.003; branch FormatMismatch.
   Unaffected: rotation from -7° to 9°, noise up to 0.2 at full contrast, edge print, vignetting 0.4, a light leak, k 4.5 and 8, one frame and then the end of the film.
   Refusing these is not right. They are the user's own format on 35 mm film, main crops them to within 1 % of the scan, and the only evidence against them is a weak edge, which already lowers the confidence (the "long" term, strip.rs:1069). The error text (frame.rs:161, "...do not fit the format asked for") is also wrong for them and tells the user to change a format that is correct.
   Root-cause fix: the scale is ambiguous between two films, so test the rival scale rather than demand proof of the stated one. When lay.stated and the 35 mm band is not borne out, refine the long edges at the 120 scale (s * 35/61.5, BAND_120) and decline as FormatMismatch only if that band fits with both shares > 0. Otherwise go on as main does. I tried this as a scratch patch (not pushed). It kept every main crop above, and still declined all four 120 sizes stated as Mm35 (FormatMismatch at full contrast, Uncertain when thin, as on main). The branch's new test passed with it. Compare evidence from both scales, not just the one that was asked for.

2. (minor) strip.rs:1428 test: the 35 mm half of the new test uses the default high-contrast picture, so it cannot catch the over-refusal above. It also only asserts is_err for the 120 cases, so a 120 strip declined for any other reason passes. Add a thin or soft-edged hidden-hole 35 mm strip that must still be cropped.

3. (minor) Commit message, PR text and docs/convert-negative.md:186 say a 35 mm strip with hidden holes "is still cropped when its format is stated" / "cropped only when the frame's long edges sit where 35 mm puts them". Per finding 1, the first claim is not true for thin or soft-edged frames, and the doc sentence describes a user-facing refusal that the error message then misattributes.

## Nits
- strip.rs:1018: the condition `share > 0.0` is a proxy for "the step reached 0.15". Naming that (or returning a found flag from refine_edge) would make the gate readable.

## Other checks against the brief
- Callers and state: Layout.stated is only read in analyze(). A Holder decline with FormatMismatch does not fall through to the Picture detector under Auto (frame.rs:745, only NoStructure does), so for these strips Auto with a stated format also returns nothing. No cache, catalog, sidecar, CLI, MCP or version-number impact; no GPU path; layer 1, pure function, so it behaves the same on every platform and on the web.
- Repo rules: English only, no vendor names, no CRLF, no scratch files, one issue. Tests assert relations.

## Out of scope follow-ups
- Auto method never retries the Picture detector after a Holder decline (frame.rs:745 on main). A stated-format decline on a hole-less strip leaves the user with no crop where the Picture detector might find one.

## Checks
Ran on the branch head: cargo fmt --all --check (clean); cargo clippy -p lightcraft-film --all-targets -D warnings (clean); RUST_TEST_THREADS=2 cargo test -p lightcraft-film --lib (79 passed); the new test with the new guard disabled (fails, as claimed); cargo check -p lightcraft-film --target wasm32-unknown-unknown (clean); git diff --check (clean). Made-up strip probes on main and on the branch, plus the alternative fix, each in a separate target dir (scratch test, not pushed).
Not run: cargo xtask ci, workspace tests, lightcraft-ui-egui tests, xtask parity/layers. No search of open PRs or issue text: GitHub access to storytold/lightcraft is not enabled in this session. No real scans: probe strips are synthetic.
