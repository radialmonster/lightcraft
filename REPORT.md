Reviewed: f564b01b01039aecb7bd2d32b22f4b3fab80d9e5
Verdict: CLEAN

storytold/craft-libs #8324, thread b (final AC-3 Matroska block with front padding). Commit made from 0001.patch on bd6c9cab56 with git am as briefed; hash matches.

Neighbours (my own list): DURATION-tag branch of the same function (from = CodecDelay skip); BlockDuration branch with end padding, front padding, no padding; final block alone vs last of several; spans (seeking/decoding) vs frames (duration); rate/timebase rescaling; the writer's BlockDuration meaning (mux.rs:445-451, not adjusted for padding).

Regression pass, old vs new end of the final BlockDuration (D = BlockDuration in samples, F = front padding in samples, B = presented samples before the block):
- old: max(B - F, 0) + D; new: B + max(D - F, 0).
- B >= F, D >= F: identical (same integer arithmetic, same rounding order: rescale(ticks) then +/- F).
- B >= F, D < F: old end < B, new end = B; both land in "frames = base" (nothing of the block). Identical.
- B < F (lone block, B = 0; or earlier blocks shorter than the padding): old kept F too many samples, new keeps D - F, or nothing when D <= F. This is the intended change and the only one.
- End padding / no padding: lead 0, from = base. Identical.
- DURATION-tag branch: lead 0, from = skip. Identical.
- Cap `ticks < expected` and `frames.min(end)` unchanged, so the padding-adjusted cap stays.
- Spans (front/back cuts) are untouched; only the final frames count moves, as before, so seeking and the decoded count follow the same trimmed total they did on other inputs.
- Rates other than 48 kHz: the change is in sample units at the track rate on both sides; no new rounding.

Root cause
The end of a final BlockDuration was computed from a start position kept as an unsigned count of presented samples (base - front), which clamps at zero when the front padding exceeds the samples before the block, so a lone padded block started F samples too late. The commit removes that negative position: it adds the duration's own length minus the padding to the block's presented start, which is what RFC 9559 and our writer (BlockDuration over stored samples, padding not subtracted) describe. I found no other path to the same fault: the tag branch never subtracts, and the timestamp reader for other codecs uses signed ticks.

Findings: none.

Notes
- The test covers 48 kHz only; the arithmetic is rate-independent, so not a gap.
- `assert_eq!(frames(1, 2ms), Some(0))` is a value, but it is "nothing left", a relation in substance.

New issues
- qoa_oracle (crates/audio/tests/qoa_oracle.rs:56) fails with this machine's ffmpeg 6.1.1; it fails the same way at bd6c9cab56 without the commit. Unrelated to this change.

Checks (rustc 1.98.1 stable)
- New test passes with the commit; with ac3_mkv.rs reverted it fails (30 ms: left 1440, right 1344).
- cargo test -p craft-audio --all-features --lib ac3: 44 passed, 1 ignored; filter mkv/matroska: 18 passed.
- cargo test -p craft-audio --all-features (whole lib incl. integration module): 595 passed, 1 failed (qoa_oracle, above), 2 ignored.
- cargo fmt --check -p craft-audio: OK. cargo clippy -p craft-audio --all-targets -D warnings, default and --all-features: OK.
- Not run: other crates, wasm (no shared-code change outside craft-audio's reader).
