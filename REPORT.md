# Report 5563-d2 (PR #5563, HDR Whites, issue #5507): renumbered to process V47

Branch claude/5563-d2. Head e5752ceb93bb83e90668d4dce8a99b24c1a60da8. Base: PR head 183f6d7bce1c0882bedc4db2a36f8eb9cbc7a332 merged with upstream/main fe6ee4a86d6ca494109a8dfd9af496bacaec4b73.
Commits: 3292882f9 (merge of main, conflicts resolved, V40 -> V47) and e5752ceb9 (V41 regression tests, GPU case, process table note).

## Which number, and why 47
- Main: latest is V41 (Vibrance, #521). settings.rs on main says "38 to 40 are taken by open work"; docs say 38 to 40 "claimed by open pull requests"; 29 was "reserved by #5563". Main itself names no 42 or 43 anywhere (searched code and docs); those claims are in open pull requests.
- Open pull requests' own settings.rs (fetched pull/N/head): #7113 V39, #6877 V42, #6879 43 (named by #6917 and #4103), #6917 V44, #4103 V45, #7161 V46. Searches for V47 to V50 in open pull requests found nothing.
- So the next number above every claim is 47. 42 to 46 render as V41 here, as they do on main.

## Merge (3292882f9)
Conflicted files: crates/develop/src/settings.rs, crates/pipeline/src/finish.rs, crates/pipeline/src/tests_grain.rs, docs/parity-checklist.md, docs/process-versions.md, docs/whats-new.md.
- settings.rs: enum ... V37, V41, V47; ALL has 26 entries ending V41, V47; LATEST = V47; version() maps V47 -> 47. V41 keeps main's doc; V47's doc: "V41 with Whites also shaping HDR luminance ...; V1 to V41 leave that headroom alone. Processes 42 to 46 are taken by open work and render as V41". ALL's doc adds "42 to 46 ... render as V41".
- finish.rs: grain arms and base_tone's V18-family arm list V41 and V47 (V47 = V41 there); the hdr_whites gate is `>= Process::V47`. Main's Vibrance stage (VibranceStage, applied to the scene colour before the tone) and this change's shaping (after the tone) both kept in luminance_tone.
- tests_grain.rs: V41 and V47 in the crystal arm.
- process-versions.md: rows V32-V36 (none, -> V31), V37, V38-V40 (main's row), V41 (no longer "the latest"), new "V42 to V46 (none) -> V41", V47 (the latest, "V41 plus", "V1 to V41 leave the headroom", note on Vibrance's place). V29 row: "names no process" (this PR no longer reserves it). History: V47 line, "first claimed as 21, then 29, then 40", main's V41 line kept.
- parity-checklist.md: LRC-DEV-PROCESS row keeps main's V41 text and adds V47; 29 now "names no process"; "42 to 46 as V41". LR-EDIT-LIGHT-WHITES "From V47". History line: V47, "V1 to V41 unchanged".
- whats-new.md: both entries kept; ours says process 47.
- Not conflicted but needed: tests_process.rs (pending numbers 40, 41, 42, 46 added; pins 40 -> V37, 41 -> V41, 46 -> V41, 47 -> V47), tests_hdr.rs and gpu equivalence.rs (V40 -> V47), finish.wgsl comment.

## Follow-up commit (e5752ceb9)
- tests_hdr.rs: new v41_and_the_numbers_after_it_keep_hdr_whites_out_of_the_headroom_with_vibrance: a raw colour whose channels all tone above SDR white, Vibrance 60 (checked to act: V41 differs from V37). For 41, 42 and 46 with Whites -100/60/100, every channel stays within 0.001 of Whites 0 (the headroom is the tone map's, as on main); V47 at Whites 0 equals V41, and at -100/+100 moves each channel by more than 0.05. The other HDR Whites tests now compare V47 with V41 (the process it builds on) and list V41 among the old processes.
- gpu equivalence.rs: "V47 Vibrance {v} with HDR Whites" on all six tone-curve sources (profile, camera, generic, default, default with offset, JPEG) for Vibrance -100, -35, 40, 100.
- process-versions.md: one sentence on the stage order (below).

## Does the formula fit V41's stage order?
Yes. V41 moves Vibrance to the scene's light right before the tone curve (CPU luminance_tone line 1 `fp.vibrance.apply(c)`; GPU finish.wgsl:1365 `vibrance_stage(c)` then 1368 `shape_headroom(tone_apply(yl))`). The HDR shaping acts on the tone's output luminance (and per channel on the per-channel curves), after the tone map, the same place relative to Vibrance as the SDR Whites of the curve stage. So it sees the colours Vibrance made and does not feed back into Vibrance's weights; nothing in V41 is reordered or dropped. CPU and GPU agree with Vibrance and HDR Whites together (max 0.001 HDR steps on llvmpipe, all six curves). The chroma bound path takes the shaped luminance with the post-Vibrance colour, as before.

## Root cause
Symptom (maintainer P2): the change was written as V40 with a `>= V40` gate; main meanwhile shipped V41. Kept as V40 below V41, V41 photos get HDR Whites (their look changes without Update); made latest as V40, V41 is no longer the default.
- Why: process gates are `>=` on an ordered enum (settings.rs Process derives Ord; finish.rs:550 `>= Process::V47`), so a process inherits every lower process's behaviour. A new process is only safe if its number is above every process that ships before it.
- Why was 40 below a shipped process: the number was taken from what main had at the time (37 latest, 38-40 free by main's code), while other open pull requests had claimed numbers too. The claims live only in each pull request and in prose on main; nothing in this code knows them. Evidence: this is the fourth number for this change (21 -> 29 -> 40 -> 47, docs history line), and each round followed another change merging first.
- Other symptom of the same cause, not reported: the reverse order. If #6877 (V42) or any of 42 to 46 merges AFTER this change with its number, its `>= V42` gate also applies to V47, so photos saved as V47 change look without Update. 47 protects this change from the claims that exist today, not from a later merge of a lower number. Whichever merges later must take a number above the latest on main; the tests here catch it for HDR Whites only (V41/42/46 headroom test), not in general.
- What the code makes impossible today: tests_process checks ALL is sorted, ends with LATEST, and derives the fallback from ALL (a V47 placed before V41, or LATEST left at V41, fails 3 tests, shown below). It cannot know about numbers claimed elsewhere. The cause at the root is allocation at open time instead of merge time; that is outside this code (follow-up).
- Earlier rounds (c1, c2, d1): each renumbered by hand to the next free number on main. What they had in common is the allocation, not a code fault; I did not add a check, because a check in this repository cannot see other pull requests' claims.

## Neighbour list (every place that lists or compares processes)
- develop settings.rs: enum, ALL ([Process; 26]), LATEST, version(), ProcessVersion::process() (newest known <= n, so 42-46 -> V41, >=47 -> V47), is_known, is_outdated, legacy(): changed (enum/ALL/LATEST/version) or covered (fallback rule unchanged).
- Wire/serialise: ProcessVersion serialises as its number; unknown numbers keep their wire value (test pending_process_numbers...): covered.
- Exhaustive matches: finish.rs grain (two arms), base_tone, tests_grain.rs: changed.
- `>=` gates: vibrance_stage.rs:29 and curve_input.rs:57 (>= V41): V47 inherits Vibrance, covered; colorops, curve_stage, local (V37), spots/pinned, engine cmd/color.rs (V18): not affected, V47 is above them.
- finish.rs:550 hdr_whites gate: changed to V47.
- GPU: params.rs HDR_WHITES uniform and finish.wgsl shape_headroom take FinishParams::hdr_whites, 0 below V47; the shader has no process gate of its own: covered (equivalence incl. new V47+Vibrance cases).
- Web: same pipeline and shaders on wasm; the worker wire carries DevelopSettings, not FinishParams: not affected (wasm check run).
- Caches: render, thumbnail and variant keys include the resolved process (engine thumbnail_hash tests use Process::LATEST, pass); 1 to 46 resolve as on main, so their keys are unchanged; 47+ get V47's key. No cache version bump needed.
- Engine: Reset, Update to Current Process, new photos, the "already on the current process (version N)" message, catalog defaults (model.rs) all use ProcessVersion::LATEST: covered (engine process 22, xmp 140, thumbnail_hash 30 pass). Copy/paste/sync/presets/sidecars carry the number: covered by the same tests.
- UI: no list of processes in ui-egui (grep): not affected.
- Lightroom catalog import tests compare with LATEST generically: not affected.
- Docs: process-versions.md (table, history), parity-checklist.md (two rows and history), whats-new.md, settings.rs doc comments: changed. docs/gpu-pipeline.md names only V30: not affected.
- Older files: 1 to 46 render the bytes they render on main (probe below); 47 written by an older build renders as its LATEST (V41 on main), as for any newer number.

## V41 and older render as on main (probe, not committed)
An integration test rendered, for every process number 1 to 48, the demo sunset and a colour ramp through four sources (generic raw, raw with camera curve, raw with per-channel profile curve, non-raw), HDR max 2 EV, Exposure +1, Highlights -30, Whites -100/0/60/100, Vibrance 0/60/-40, as F32Hdr (8-bit companion and float bits), F32Linear and SDR 8-bit, hashing every byte. Built in release from upstream/main (worktree) and from this branch.
Result: 1 to 46 identical hashes on both; 47 and 48 differ (main renders them as V41, the branch as V47). On main 41 = 46 = 47 = 48 (e68967bebf443f23); branch 47 = 48 = f4c425168cf96fe1.
Caution, as in the earlier round: the first branch run reused main's objects (shared target dir, mtime fingerprints) and showed 47 equal to 41; I touched the changed files, cargo rebuilt develop and pipeline (seen in its output), and the result above is from that rebuild.

## Regression pass over the whole diff against main (old commits included)
- Process::LATEST V41 -> V47: new photos, Reset and Update write 47; photos on 41 (and 42 to 46) count as outdated and Update is enabled; the message reads "already on the current process (version 47)". Intended.
- ProcessVersion(n).process(): 1 to 46 resolve as on main (42 to 46 -> V41 on both); 47 and above: V41 on main, V47 here. Intended (a number from a newer build renders as the latest).
- base_tone and grain matches: V47 takes V41's arm; no old process changes.
- FinishParams::hdr_whites (new): 0.0 unless process >= V47, peak > 1 and not the phone-raw chain; shape_headroom returns its input unchanged when whites == 0.0 (finish.rs:1624, finish.wgsl:162), so luminance, chroma-bound and per-channel paths compute what main computes for 1 to 46: confirmed by the byte probe (CPU) and by the old-process GPU equivalence cases (V18 to V41, SDR and HDR).
- GPU uniform block: HDR_WHITES inserted, later offsets shift; constants are generated from the field list and every equivalence case passes.
- SDR renders, the SDR rendition of an HDR edit, F32Linear: peak 1, so hdr_whites 0 for V47 too (tested).
- Docs: V29 "reserved by #5563" -> "names no process"; new rows 42 to 46 and V47; V41 no longer "the latest". True against the code.
- Outside reader's pass: no work on the window's thread, no messages after partial work, nothing saved by one path and read by another, no fixed waits in the tests. Nothing found.

## Tests and what fails without the change
- pipeline tests_hdr with the gate at `>= V41` (the maintainer's case: HDR Whites reaching V41 photos): v41_and_the_numbers_after_it_keep_hdr_whites_out_of_the_headroom_with_vibrance and whites_moves_hdr_highlights_on_v47 fail.
- develop tests_process with LATEST left at V41: new_settings_get_the_latest_process, pending_process_numbers..., unknown_process_numbers... fail. With V47 declared before V41 in ALL: the same three fail.
- Half-right versions tried: gate one process too low (above); LATEST not moved; wrong order in ALL; a V41 test without Vibrance would pass with Vibrance broken, so the new test asserts Vibrance acts (V41 != V37) and uses it at 60.

## Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo +stable clippy (rustc 1.101.0, 2026-12-22) -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings: clean.
- develop lib: 106 passed.
- pipeline lib filters: hdr 31, grain 12, process 15, finish 31, vibrance 9: all passed.
- engine lib filters: process 22, xmp 140, thumbnail_hash 30: all passed.
- gpu --test it equivalence, LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 64 passed, on a software adapter, llvmpipe (LLVM 20.1.2, 256 bits, Vulkan); V47 cases max 0.001. No hardware GPU.
- The main-vs-branch byte probe above.
- cargo xtask wasm (wasm32 target installed for 1.98 in this run): OK, warnings only in code this change does not touch. cargo xtask layers: OK. cargo xtask parity: OK.
## Checks not run
- Full pipeline, engine, ui-egui and mcp suites; cargo xtask ci; hardware GPU; the desktop app (not touched); a visual check on real HDR photos.

## Follow-ups
- Process numbers should be given at merge time (or from one register that the docs and the fallback test read). Until then: if any of 42 to 46 merges before this change, nothing is needed here; if this merges first, the later ones must move above 47, or V47 photos change look without Update.
- docs/process-versions.md "V38 to V40 (none): claimed by open pull requests" is main's text; 40 is no longer claimed by this change. Left as main has it.

## Reply lines
PRRT_kwDOU1ac_M7JQY8N: Merged current main again: V32 to V37 and main's V41 keep their definitions and tests, and this change is now V47, the latest, built on V41. Processes 1 to 46 render byte-identical to main on a probe of SDR and HDR renders; 42 to 46 (claimed by other open pull requests) render as V41; GPU equivalence ran on a software adapter (llvmpipe) only.
REVIEW: Taken as P2: the change is now process 47, above every number main or an open pull request names (V41 on main; 42 #6877, 43 #6879, 44 #6917, 45 #4103, 46 #7161), and V41 with Whites in HDR renders exactly as on main (byte probe 1 to 46, and a test with Vibrance and Whites on V41, 42 and 46). If any of 42 to 46 merges after this, it has to take a number above 47, or photos saved as 47 would change; the HDR Whites curve itself is still the open look decision.

## Needs decision (for the maintainer, two sentences)
Should Whites in an HDR edit also brighten or darken the highlights above SDR white, by bending them t + w*t*(1-t) between SDR white and the peak while white and the peak stay fixed? The question is only the look on real HDR photos: the joint at SDR white and the strength at Whites +/-100 have been checked on synthetic renders only, never against another editor's HDR output.

## Draft PR title
Whites shapes HDR highlights (process V47)

## Draft PR body
Fixes #5507

In an HDR edit, Whites now also moves the highlights between SDR white and the render's peak, not only the SDR range. This is a new rendering process, V47, so photos already edited keep their look until Photo > Update to Current Process.

How it works: for luminance between SDR white and the peak, with t the position in that interval and w = Whites / 100, the tone becomes t + w*t*(1-t). Both ends stay fixed and the slope stays between 1-|w| and 1+|w|, so tones keep their order (also for adjacent float values). Where the tone applies per channel (the fitted default curve, an imported profile's curve), each channel takes the same shaping; where the camera chroma is bounded along a colour ray, the shaped luminance goes into that bound. CPU (finish::shape_headroom) and GPU (finish.wgsl) share the formula. SDR renders and photos in the phone-raw tone chain of process 17 are unchanged.

Stage order: V47 is V41 plus this shaping. V41's Vibrance still acts on the scene's light before the tone curve; the shaping comes after the tone map, where the SDR Whites of the curve stage also sit, so it works on the colours Vibrance made.

Process numbers: main's latest is V41, and open pull requests claim 42 to 46, so this change takes 47. 42 to 46 name no process here and render as V41, as on main; 29 names no process and renders as V28 (this change first claimed 21, then 29, then 40). Update to Current Process moves any older number to 47. Every process up to 46 renders the same bytes as on main on a probe of SDR and HDR renders with Whites and Vibrance set. If one of 42 to 46 merges after this change, it needs a number above 47, or photos saved as 47 would pick up its change.

Older photos: a photo on V41 or earlier, with any Whites, renders exactly as before, also in HDR; only Update to Current Process (or a new photo, or Reset) brings the HDR Whites response.

Tests: the HDR Whites response, the order over the whole rendered width, white and the peak held, adjacent floats, the process 17 phone-raw chain unchanged, Highlights then Whites, the per-channel curve, V41 (and 42 to 46) with Vibrance and Whites leaving the headroom alone, and V41 and earlier unchanged (crates/pipeline/src/tests_hdr.rs, finish.rs); the fallback of unassigned numbers (crates/develop/src/tests_process.rs); CPU against GPU float output for V47, also after Vibrance on every tone curve (crates/gpu/tests/it/equivalence.rs).

Not checked: output on a hardware GPU (the equivalence tests ran on a software adapter), and the look of the curve on real HDR photos. The open question for review: whether this curve is the right look for Whites above SDR white.

## Nit not changed
- docs/whats-new.md and docs/process-versions.md (text from earlier rounds, following main's wording) name a phone maker's raw format brand; the draft body above avoids it.
