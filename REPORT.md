Reviewed: e5752ceb93bb83e90668d4dce8a99b24c1a60da8
Verdict: CLEAN

PR #5563 (Whites shapes HDR highlights, issue #5507) at claude/5563-d2. Scope as FINISH NOW asks: the commits since the last reviewed head f9a5c27ee: 3292882f9 (merge of main, V40 -> V47) and e5752ceb9 (V41 tests, GPU cases, doc line), against the maintainer's P2 (V41 photos must keep their look; the new process must be the latest).

Neighbour list (own, before the author's report)
- Process registry: enum, ALL, LATEST, version(), fallback of unassigned numbers (42 to 46), is_outdated.
- Exhaustive matches: finish.rs grain arms (215, 239), base_tone (850), tests_grain.rs.
- Every `>= V41` gate from main: vibrance_stage.rs:29, curve_input.rs:57 (V47 must inherit them).
- hdr_whites gate finish.rs:550 and luminance_tone (Vibrance first, then tone, then shape_headroom), GPU finish.wgsl and params.rs.
- Strings or fixtures that pin 41 as the latest (grep "version 41", "process": 41: none outside the registry and its test).
- Engine/caches/XMP use ProcessVersion::LATEST generically; not touched by these commits.
Same places as the author's list; nothing missing.

Regression pass (against main 22b0853ab, latest still V41)
- LATEST V41 -> V47: new photos, Reset, Update write 47; 41 now outdated. Intended.
- 1 to 46 resolve as on main (42 to 46 -> V41 on both); 47+ render V41 on main, V47 here. Intended.
- hdr_whites is 0 below V47, and shape_headroom returns its input at 0, so V41 (Vibrance included) computes what main computes; the new test pins 41, 42, 46 with Whites -100/60/100 against Whites 0.
- Grain and base_tone: V47 takes V41's arm.
- Docs: V29 "names no process", rows 42-46 -> V41, V47 latest; true against the code.

Findings
None.

Root cause
The maintainer's P2 came from `>=` gates on an ordered Process enum: a new process number below one already shipped (V40 under main's V41) either leaks into the shipped photos or stops being the latest. The fix puts the change above every shipped and claimed number (V47) and keeps the gate `>= V47`, which removes that fault for main as it stands; tests_process derives the fallback from ALL, so a misordered ALL or a stale LATEST fails. The remaining cause, numbers allocated when a pull request opens rather than when it merges, lies outside this code and can't be checked from this repository.

Revert probe: gate set to `>= V41` -> v41_and_the_numbers_after_it_keep_hdr_whites_out_of_the_headroom_with_vibrance and whites_moves_hdr_highlights_on_v47 fail; restored.

Notes
- If one of the numbers 42 to 46 claimed by open pull requests merges after this change and keeps its number, its `>=` gate reaches V47 photos. That is for the later pull request to renumber; nothing here can prevent it.
- docs history dates for V47 and the vendor format name in docs follow main's wording (nits carried from the last round).

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo +stable clippy (rustc 1.101.0) -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings: clean.
- develop lib "process": 9 passed. pipeline lib "hdr grain vibrance": 51 passed.
- gpu --test it equivalence, LIGHTCRAFT_GPU_ALLOW_SOFTWARE=1: 64 passed (software adapter, no hardware GPU).
- The revert probe above.
Checks not run
- engine, ui-egui, mcp suites; cargo xtask ci, wasm, parity; a main-vs-branch byte probe of my own (the author's covers 1 to 46); hardware GPU; a look at real HDR photos (the maintainer's open look decision).
