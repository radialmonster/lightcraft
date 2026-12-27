# Report 5563-d1 (PR #5563, merge of main, V40 latest)

Branch claude/5563-d1. Head f9a5c27ee37884efd4b55d688469c82d82ba23cd. Base: PR head b7e87394271549bf5d9b0c3313d375d8b0e3b506 merged with upstream/main 03aa29a7b89ab009828c6075d562c05d5c4b9a1c.
Two commits: ffc61fa7d (merge of main, conflicts resolved) and f9a5c27ee (tests and docs follow-up).

## What main had
Main shipped exactly one process after V31: V37 (#2866, local Moiré and Noise weighted by luminance), with 32 to 36 documented as taken by open work and rendering as V31. Nothing on main uses 32 to 36 or 38 to 40, so 40 is still free and V40 keeps its number.

## Merge (ffc61fa7d)
Conflicted files: crates/develop/src/settings.rs, crates/pipeline/src/finish.rs, crates/pipeline/src/tests_grain.rs, docs/process-versions.md.
- settings.rs: enum and ALL are V31, V37, V40 (ALL has 25 entries); LATEST = V40; V37 keeps main's doc; V40's doc says "V37 with Whites ...; 38 and 39 name no process and render as V37"; the ALL doc lists 32 to 36 -> V31 and 38, 39 -> V37.
- finish.rs and tests_grain.rs: both V37 and V40 in the grain arms and in base_tone's V18-family arm (V40 behaves as V37 there).
- process-versions.md: rows V31, "V32 to V36 (none) -> V31", V37 (main's text, no longer "the latest"), "V38, V39 (none) -> V37", V40 (the latest) now "V37 plus" and "V1 to V37 leave the headroom". History: the V40 line now says V1 to V37 keep the earlier headroom, 32 to 36 render as V31, 38 and 39 as V37; main's V37 line kept.
- tests_process.rs (in the merge, needed for it to pass): the pending-number test covers 20, 21, 25, 27, 28, 29, 32, 36, 37, 38, 39, expects the preceding shipped process from Process::ALL, and pins 36 -> V31, 37 -> V37, 39 -> V37, 40 -> V40.

## Follow-up commit (f9a5c27ee)
- tests_hdr.rs: the four HDR Whites tests compare V40 with V37, the process it now follows, instead of V31; whites_moves_hdr_highlights_on_v40 also checks that V37 with Whites at 0 and 100 leaves the headroom.
- parity-checklist.md: LRC-DEV-PROCESS row names V40 and the unassigned numbers (25, 27, 29; 32 to 36 -> V31; 38, 39 -> V37; "29 is reserved" was stale); LR-EDIT-LIGHT-WHITES row mentions V40; the loose 2026-12-12 paragraph above the history table became a table row.
- whats-new.md: a "Whites shapes HDR highlights (process 40)" entry, like main's process 31 and 37 entries.

## Root cause
Symptom (the maintainer's note): the pull request's V40 sat on V31 and its fallback docs and tests said 32 to 39 render as V31, while main had meanwhile shipped V37.
Why: the number and its predecessor are written by hand in several places (enum doc, ALL doc, the process table, history, the fallback test's list, the HDR tests' "previous process"). A merge that keeps them consistent with main has to update each one.
Why that happens again (21, then 29, now 40: third renumbering): a number is claimed when a pull request opens, and others ship first. That cause is in how numbers are allocated, outside this code; noted as a follow-up.
What the code already makes impossible: the tests derive the expected fallback from Process::ALL (not from a hand list) and check that ALL is sorted and ends with LATEST, so a merge that ordered V40 before V37 or left LATEST at V37 fails (shown below). What remains hand-written is prose; I checked every place.

## Neighbour list (places that list versions, say "latest" or "at least")
- crates/develop/src/settings.rs enum, ALL, LATEST, version(): changed.
- Every `process() >= Process::Vn` gate (pipeline colorops, curve_stage, curve_input, default_tone, finish, local.rs V37 gate, engine cmd/color.rs): not affected, because V40 > V37 and all are >= gates, so V40 inherits V37 and earlier behaviour. local::chroma_weighting (>= V37) applies to V40: covered by ordering.
- Exhaustive matches on Process (finish.rs grain, base_tone; tests_grain.rs): changed.
- `== Process::Vn` uses (spots V14, tests_blacks V31, equivalence V19, curve_input_tests V18): not affected, they name old processes.
- GPU: finish.wgsl shape_headroom and params HDR_WHITES are fed by FinishParams::hdr_whites, which is 0 below V40: covered (probe and equivalence).
- Web worker wire / web app: carries DevelopSettings, not FinishParams (grep finds no FinishParams outside pipeline and gpu): not affected.
- Caches: persistent render keys include the resolved process (V3 on); V40 resolves to its own process, 38/39 to V37: not affected, no cache bump needed (main's V37 did not bump either).
- Presets, copy/paste, sync, sidecars, catalog, engine Update to Current Process and Reset: all use ProcessVersion::LATEST: covered (engine process and xmp tests pass).
- Docs: process-versions.md, parity-checklist.md (two rows and history), whats-new.md: changed. docs/gpu-pipeline.md names only V30: not affected.
- Older files: a photo saved with 32 to 36 renders as V31, 37 as V37, 38/39 as V37, 40 as V40; Update moves to 40 and never downgrades a future number (existing tests).

## Old processes render the same bytes as on main
A temporary probe (not committed) rendered, for every process number 1 to 39, a demo sunset and a colour ramp through four sources (generic raw, raw with camera curve, raw with per-channel profile curve, non-raw), SDR 8-bit, HDR float and linear float, Whites -100/0/60/100 with Exposure +1 and Highlights -30, and hashed every output byte and float bit. Built from upstream/main in a separate worktree and from this branch: all 39 hashes identical; 40 differs (so the probe sees HDR Whites).
Note: my first branch run reused main's build (shared target dir, mtime fingerprints) and was invalid; I touched the changed files, rebuilt, and the result above is from the real branch build (V40 hash differs from V39's, which it could not with main's code).

## Tests and what fails without the change
- tests_process (develop): pending_process_numbers... with V40 declared before V37 in ALL (a plausible wrong merge): 3 tests fail (new_settings_get_the_latest_process, pending_process_numbers..., unknown_process_numbers...). With LATEST left at V37: the same 3 fail.
- tests_hdr (pipeline): with the HDR Whites gate at >= V37 instead of V40 (half-right: V40 placed but the gate moved): whites_moves_hdr_highlights_on_v40 fails.
- On the pre-merge PR head these tests do not compile (no V37), as expected of merge adaptations.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --lib --tests -D warnings: clean.
- develop lib tests: 106 passed. pipeline lib tests: 673 passed, 3 ignored (existing).
- engine lib tests filtered "process": 22 passed; filtered "xmp": 137 passed.
- GPU equivalence (crates/gpu --test it, filter equivalence) with LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 63 passed, on a software adapter, llvmpipe (LLVM 20.1.2, Vulkan); the V40 cases print max differences of 0.004 and 0.001. No hardware GPU.
- cargo xtask layers: OK.
- cargo xtask parity: OK.
- cargo xtask wasm: OK (ui-egui prints warnings on wasm32 in code this change does not touch).

## Not run
- Full engine suite (only the process and xmp filters), ui-egui, mcp, cargo xtask ci, hardware GPU.

## Follow-ups
- Process numbers are claimed when a pull request opens and renumbered when others ship first (this one moved 21 -> 29 -> 40). Allocating the number at merge time, or keeping one list of reserved numbers that the docs and the fallback test read, would end these rounds.

## Reply lines
PRRT_kwDOU1ac_M7JQY8N: Merged main: V32 to V37 as main has them (only V37 is a process; 32 to 36 render as V31) with their tests, V40 now follows V37 and is the latest, 38 and 39 render as V37; the fallback test and docs cover only those unassigned numbers. Every process 1 to 39 renders byte-identical to main on a probe of SDR and HDR renders; GPU equivalence ran on a software adapter (llvmpipe) and passes.
REVIEW: The visual choice of the HDR Whites curve is unchanged and still open for your call; the code findings are addressed and V40 still has its number after the merge (main uses 37 only).

## Draft PR title
Whites shapes HDR highlights (process V40)

## Draft PR body
Fixes #5507

In an HDR edit, Whites now also moves the highlights between SDR white and the render's peak, not only the SDR range. This is a new rendering process, V40, so photos already edited keep their look until Photo > Update to Current Process.

How it works: for luminance between SDR white and the peak, with t the position in that interval and w = Whites / 100, the tone becomes t + w*t*(1-t). Both ends stay fixed and the slope stays between 1-|w| and 1+|w|, so tones keep their order (also for adjacent float values). Where the tone applies per channel (the fitted default curve, an imported profile's curve), each channel takes the same shaping; where the camera chroma is bounded along a colour ray, the shaped luminance goes into that bound. CPU (finish::shape_headroom) and GPU (finish.wgsl) share the formula. SDR renders and ProRAW photos are unchanged.

Process numbers: V40 follows V37, the latest on main. 29 names no process and renders as V28, 32 to 36 render as V31, 38 and 39 as V37, and Update to Current Process moves any of them to V40. Every process up to 39 renders the same bytes as before this change on a probe of SDR and HDR renders.

Tests: the HDR Whites response, the order over the whole rendered width, white and the peak held, adjacent floats, ProRAW unchanged, Highlights then Whites, the per-channel curve, and V37 and earlier unchanged (crates/pipeline/src/tests_hdr.rs, finish.rs); the fallback of unassigned numbers (crates/develop/src/tests_process.rs); CPU against GPU float output for V40 (crates/gpu/tests/it/equivalence.rs).

Not checked: output on a hardware GPU (the equivalence tests ran on a software adapter), and the visual choice of the curve on real HDR photos.
