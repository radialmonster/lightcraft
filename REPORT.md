Reviewed: bd706a9a4a543808ab61809ccad32e88c7303a76
Verdict: CLEAN

Review of pull request #5558, step bd706a9a4 only (one commit on 0718aeb5ac, which the maintainer called ready on 2026-12-27). It answers thread PRRT_kwDOU1ac_M7J6VRh: keep geometry-only raw probes out of the sensor decoder.

## Neighbour list (mine, before the author's)
Every caller of lightcraft_raw::probe_info / probe_layout (grep over crates and apps, cfg(wasm32/windows/macos) included): files/frame.rs frame_bytes (Synchronize Folder's sparse and whole-file frame probe, fs_frame_probe, desktop only via files/fs.rs:140); import/job.rs legacy_dng_matches (Restore of a stored Copy as DNG); files/probe.rs:232 probe_bytes (import, web store, convert; needs the white, stays on probe_info); sidecar.rs:1015 and merge/plan.rs:77 (already probe_layout). Mode::Header has no other user. Same list as the author's.

## Findings
None.

## Root cause
The cause is that this pull request made the header probe decode samples for raws that record no white and no matrix, so any caller of it that reads only geometry or recorded tags pays a full decode (on a mostly empty buffer in the sparse frame read). The step moves the two remaining such callers to probe_layout; after it, the only probe_info caller in production code is probe_bytes, which stores the estimated white, so the choice now matches what each caller reads and no caller is left on the wrong probe. That removes the cause (per-caller choice of probe made correctly everywhere), not a symptom: no flag, no special case; Layout and Header share the same header path and finish(), and as_shot_neutral comes from the header in both (convert.rs:23-31, :212), so job.rs reads identical values.

## Regression pass (this step vs its base)
- frame_bytes: for a raw that records a white, Header and Layout return the same header image (convert.rs:28); for an eligible raw, no decode and no estimate, same developed size and orientation (test). Errors map through the same preview_reason.
- legacy_dng_matches: reads only copy.format and copy.color.as_shot_neutral, which the estimate never sets (it sets wb_multipliers), so the result is the same for every input; only the needless decode of the copy goes.
- docs: the caller list is true of the code.

## Brief: the web app's Synchronize Folder (sync.rs:346, :1130)
A person on the web does not meet it. The fallback to the full import probe is only called through check_photos/read_sidecar, and on wasm check_photos returns Nothing for every photo (sync.rs:801), so no metadata changes are found, no sidecars are read and the frame probe is never asked; read_sidecar also goes through std::fs. New files are probed by the import, which uses the full probe anyway. If the web ever gains sidecar checks, the cost would be one in-memory decode of an old no-white raw per changed sidecar with a crop or Upright: seconds, not a freeze or memory exhaustion. Not blocking.

## Notes
1. The job.rs swap has no test that fails without it (results are identical by construction; it only saves a decode). Fine.
2. The maintainer's P3 of 2026-12-27 (PR says "Fixes #1273", issue already closed) is about the PR text, not this step; the commit title still starts "#1273:". Settle in the body when replies are posted.
3. Thread reply line for PRRT_kwDOU1ac_M7J6VRh is true of the code.

## New issues
- None from this step. (Web sync's frame-probe fallback to the full probe exists on main too and is unreachable today, see above.)

## Checks
- cargo +stable test -p lightcraft-engine --lib files::frame import::job, RUST_TEST_THREADS=2, rustc 1.101.0: 14 passed.
- Reverted frame.rs to probe_info: the new test FAILS at frame.rs:145 ("the geometry read decoded the samples"); restored.
- cargo fmt --all --check: clean. cargo +stable clippy -p lightcraft-engine --lib --tests -D warnings (rustc 1.101.0): clean.
- Not run: wasm check (no signature or cfg change), desktop app clippy (no app code changed), full engine suite.
