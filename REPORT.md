# 5558-w5: geometry-only raw reads use the layout probe

Branch claude/5558-w5, head bd706a9a4a543808ab61809ccad32e88c7303a76, base (PR head) 0718aeb5ac623e3fdd69c76e4844358b34dc4354, one commit. No merge of main.

## The finding holds
On 0718aeb5ac, `frame_bytes` (crates/engine/src/files/frame.rs:72) called `lightcraft_raw::probe_info`. For a raw that records no white and has no matrix, `probe_info` goes on to `craft_raw::decode` and the estimate (crates/raw/src/convert.rs:28-48). Synchronize Folder's frame probe hands `frame_bytes` a file-sized buffer where only the header ranges are read (frame.rs `read_frame`), so it decompressed and allocated the whole sensor from zeros for a white it never reads. Confirmed by the new test: with `probe_info` the frame probe's raw info carries `wb_estimated = true` (assert "the geometry read decoded the samples" fails, frame.rs:145).

## Root cause
Symptom: a geometry read (size, orientation) decodes sensor samples. Why: frame.rs called the header probe. Why is that wrong now: this PR made the header probe decode samples for raws eligible for estimation and added `probe_layout` for callers that need no white, but moved only some callers (sidecar.rs:1015, merge/plan.rs:77); the choice between the two is made per caller, and two callers that read no white stayed on `probe_info`. The decision in code is the caller's choice of probe; every caller was re-checked below. Other symptom of the same cause: `legacy_dng_matches` (crates/engine/src/import/job.rs:1060, added by this PR) reads only the stored copy's format and recorded `AsShotNeutral`, yet `probe_info` decoded a whole DNG copy without a white just to read its header, before the full decode at job.rs:1090. Both changed. No new state or check: one call swapped in each place.

## Neighbour list (every probe_info / probe_layout caller)
- engine files/frame.rs:72 `frame_bytes` (sparse and >512 MiB whole-file paths both go through it): changed to `probe_layout` via a small `raw_frame` helper.
- engine import/job.rs:1060 `legacy_dng_matches` header read: changed; reads `format` and `color.as_shot_neutral`, which `probe_layout` returns identically (vendor_robust.rs:400 proves layout = info minus the estimate).
- engine files/probe.rs:232 `probe_bytes` (import, web store.rs:156, cmd/convert.rs:100 and :234, job.rs:1048): not affected, they store `as_shot_wb` from the estimated gains (probe.rs:271) and read whole files.
- engine sidecar.rs:1015 and merge/plan.rs:77: already `probe_layout`.
- raw convert.rs:23/:74 `craft_raw::probe_info`: lower layer, no estimate.
- Tests and corpus tests under crates/raw/tests and engine tests: compare probe_info with decode; unchanged.
- cfg(windows/macos/wasm32): no signature changed; wasm check of the engine passes.

## Tests
- New `files::frame::tests::a_raw_eligible_for_a_white_estimate_frames_without_decoding_its_samples`: a 1000x800 DNG with no white and no matrix, turned 90°. Asserts `probe_info` estimates for it (precondition), the frame probe's raw info has no estimate (no samples decoded) and the same developed size and orientation, and the sparse read (`read_frame`, under a quarter of the file read) gives the swapped size and Rotate90.
- Fails without the fix: ran with frame.rs back on `probe_info`: FAILED ("the geometry read decoded the samples"). Half-right version tried: geometry-only asserts pass on both, which is why the no-estimate assert is there.
- job.rs change: covered by the existing restore_* tests (unchanged results).

## Checks
- cargo test -p lightcraft-engine --lib files::frame import::job: 14 passed (RUST_TEST_THREADS=2, rustc 1.98).
- cargo +stable fmt --all --check: clean. cargo +stable clippy -p lightcraft-engine --lib --tests -D warnings on rustc 1.101.0: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: builds.
- Not run: full engine suite, xtask ci, desktop app clippy (no app code changed).

## Thread reply
PRRT_kwDOU1ac_M7J6VRh: Fixed: the Synchronize Folder frame probe (frame.rs) now uses `probe_layout`, and so does the header read of the stored Copy as DNG check (import/job.rs), which also reads no estimated white; a test on a raw eligible for estimation checks that its size and orientation come back from the sparse read with no samples decoded.

## Text that changes
docs/camera-preview-colour.md, the layout probe paragraph, now lists its callers as "Synchronize Folder's orientation and frame reads, merge planning, the check of a stored Copy as DNG". PR body and What's New: no sentence becomes wrong (if the body lists the layout probe's callers, add the same two).

## New issues
- Synchronize Folder without a frame probe falls back to the full import probe (crates/engine/src/sync.rs:346 and :1130, `frame_probe.or_else(file_probe)`); the web app sets no frame probe, so there a geometry read of an eligible raw still decodes its samples through `probe_bytes`. Main has the fallback too; the extra cost comes with this PR's estimate. Expected: a geometry-only probe for the web as well.
