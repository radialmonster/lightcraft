Review of claude/5558-c1 at 1c26beb9b (merge e45d260fa of main 2c204b43b, fix 1c26beb9b, on PR #5558 head 6ea1d0d72)

Verdict: NOT CLEAN (one minor finding; the merge, versions and container read are sound)

Merge
- Both sides kept. Main's SmartJob / build_smart_once / PreviewPath::needs_refresh structure is intact; the PR's Ages::checked is threaded through it, and the job keeps Sniff::Read, so one pass reads an original at most once (refresh_stale's filter, then build_smart_once). Compared the PR's own diff (merge base 9ee374622..6ea1d0d72) with the branch's diff against main (2c204b43b..1c26beb9b), file by file: smart.rs, previews.rs, wb_estimate.rs and import.rs differ only by the version renumbering, main's test API (smart_run/refresh_stale arguments, raw_look_loader) and the c1 additions. No PR change was dropped. convert.rs/lib.rs keep both wb_estimated and main's balanced_with.
- Versions: SOURCE_VERSION 3 (main 2, still 2 on today's upstream main). source_version_for gives 3 for CRW/ERF/MEF and 2 for every other raw, so main's #4078 floor holds. ARW proxies stamped 1 are rebuilt; NEF/CR2/etc. at 2 are not; non-raws (source 0) never. A folder marked "2 2" rescans once on open and is marked "3 2". RENDER_CACHE_VERSION 106 (main still 105). LOOK_VERSION is not bumped, which is right: fitted looks persist only inside proxies, and the affected formats' proxies are rebuilt through the source version.
- Bounded read: structure reads only for originals <= 64 MiB, buffer reserved with try_reserve_exact and then filled, so no release-then-allocate window; larger files get the 16-byte read. A renamed ERF/MEF over 64 MiB keeps its old proxy (documented, negligible).

Findings
1. Minor. crates/raw/src/wb_estimate.rs:90 (MONO_SPREAD 3, used at :83). The monochrome test needs every pixel within 3 codes, so a grey preview that is slightly toned or carries any small coloured area is treated as a colour preview and all its grey cells become "neutral references", which is the bias the thread asked to remove. Measured with a scratch test on the PR's own mosaic (grey quarter, blue-green wall): grey world [1.14, 1, 1.23]; the same grey preview tinted +4/+2/0 gives [1, 1, 1]; the plain grey preview with one 2x2 red patch also gives [1, 1, 1]. Realistic case: a CRW from a PowerShot (the G6 is in the corpus) shot with the camera's B/W, sepia or colour-accent effect, whose embedded JPEG keeps the tone or one accent colour. Root-cause fix: decide whether the neutral cells are references by what they show, not by an all-pixels test: e.g. treat the preview as monochrome when its chroma is (nearly) constant across pixels, (r-g, b-g) within a few codes of one shared value for, say, 99% of pixels, which catches toning and small accents; or require the mosaic ratios of the chosen neutral cells to agree (a tight spread of g/r and g/b), since true neutrals agree and a grey-rendered coloured wall does not. Add the tinted and spot cases to a_grey_preview_stored_as_rgb_is_not_a_neutral_reference.

Nits
- crates/engine/src/cmd/previews.rs:1401 / :1278: a legacy proxy at 2 that the sniff finds current is never restamped, so every explicit Build Smart Previews re-opens each Canon original with such a proxy (16 bytes) and each Epson/Mamiya/no-make raw's structure (up to 4 MiB read into a zero-filled buffer of the file's length, up to 64 MiB committed, :1321). The opening scan does it only once (marker). Cheap per file, but it is per build on network volumes; acceptable, worth a line in the PR body.
- docs/camera-preview-colour.md:32 says "without a usable colour preview" but does not say an RGB-stored grey preview counts as one; one sentence would match the code.

Out of scope follow-ups
- craft-libs: header_plan/probe taking the file length separately, so the structure read needs no full-length buffer (crates/engine/src/cmd/previews.rs:1321 on the branch; not on main).

Hygiene: no CRLF, no scratch files, no other vendors' names in new prose; commit messages plain. Proposed PR-body changes in report-5558-c1 match the diff.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-raw --lib: 135 passed.
- cargo test -p lightcraft-engine --lib filtered (smart, sniff, source_version, grey_preview, container): 135 passed, 0 failed.
- Reverted runs: monochrome check disabled -> a_grey_preview_stored_as_rgb_is_not_a_neutral_reference fails; MAX_STRUCTURE_FILE back to 1 GiB -> the_smart_preview_container_read_of_a_large_original_takes_a_bounded_buffer fails.
- Scratch test for finding 1 (not committed).
Checks not run
- Full engine lib suite, raw integration tests, mcp/cli e2e, ui-egui, xtask ci.
- wasm check: wasm32 target not installed here.
- Version clash against open PRs: no GitHub API access in this session; checked only against current upstream main.
- Reverted runs for the version changes (the fixer reports them).
