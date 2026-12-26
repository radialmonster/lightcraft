# Review of claude/6980-r1 (bbd5c8202..5247b539e), round r1 of draft PR #6980

Verdict: NOT CLEAN (one medium finding: the fix sits one layer above the cause)

## Findings

1. Medium. crates/engine/src/lightroom_catalog.rs:1128-1137 (offline_row_look) and AddedRecords::add (lightroom_catalog.rs:2302-2306).
The remembered look is only as good as the last untouched row, and an untouched later row still picks the default preset again from the metadata the earlier rows composed. Scenario (verified with a scratch test, not committed): global raw preset A (sharpening 61), per-camera preset B (97) for "Testmaker Synthetic X2"; three rows of one offline file: row 1 untouched with a packet naming that camera (lc:scanCamera), row 2 untouched with no packet, row 3 edited (crs:Contrast2012 +20 packet). Result on 5247b539e: the record ends with sharpening 97 (B). Row 2 re-picks B (meta.camera is already set by row 1), add() overwrites the remembered look with B, and row 3 puts B back on. Row 2 or row 3 alone would give A. So the commit message's claim ("an edited later row keeps the earlier row's actual import look") holds only when no untouched row comes between. The untouched-row re-pick itself is on main (the round's report lists it as a follow-up), but the PR now builds on it.
Root cause: default_preset_in reads p.meta.camera of the staged record, which StartState::restore does not put back (it restores develop state only). Fix at the cause: pick the import look for every later row of a staged offline record against the metadata the record was made with (e.g. remember the start camera in StartState, or keep the first untouched row's look and put it on for later untouched rows too, not only edited ones). Then the separate ImportLook plumbing for edited rows mostly falls out. Add the three-row case to the test.

## Nits
- tests.rs (new test): `assert_eq!(p.develop.detail.sharpen_amount, 61.0, ...)` and the camera string assert chosen fixture values; they are precondition checks, acceptable, but a relation (`!=` the camera preset's value) would read better under the relations rule.
- The test does not cover `kept` (the kept-own-profile flag now carried by ImportLook::put_on), only develop/import_look.

## Checked, no finding
- apply_import_look/apply_default_look change only develop and import_look, so ImportLook captures everything the re-pick used to set; kept is carried too.
- staged look is Some only for an edited row (edits_of_its_own is false for untouched), so put_on never runs after a fresh pick in the same row; look is Some only for offline records, as the old `offline && ...` guard required.
- ImportLook is transient within apply_prepared: no catalog, sidecar, undo, cache key or MCP/CLI surface changes; dry run takes the same path. No GPU/HDR, platform or version-number impact.
- Hygiene: no CRLF, no scratch files, only the two engine files changed; no other vendors' names in new prose or the commit message beyond existing namespace URIs in the test fixture. The round's REPORT.md describes the diff accurately and itself flags the untouched-row follow-up.

## Out-of-scope follow-up
- Title: Catalogue import: an untouched later row of a new offline record picks the default preset from an earlier row's camera. File: crates/engine/src/lightroom_catalog.rs, `kept |= offline_import_defaults(s, &mut p, offline && src.untouched)` on main (line ~1932 at 47d9fef1b). Scenario: as finding 1 with two untouched rows: record gets B, either row alone gives A. (Fold into finding 1 if this PR takes the root-cause fix.)

## Checks
Ran (on 5247b539e, CARGO_TARGET_DIR separate): cargo fmt --all --check (ok); cargo clippy -p lightcraft-engine --all-targets -- -D warnings (ok); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib (4132 passed, 0 failed, 12 ignored). New test with lightroom_catalog.rs reverted to bbd5c8202: fails ("packet true: the earlier row's import look", sharpening 97 vs 61); with the fix: passes. Scratch probes for the two- and three-row cases (described above, removed afterwards).
Not run: cargo xtask wasm (no wasm32 target installed here), cargo xtask ci / --quick, engine integration tests, ui-egui, mcp and cli suites.
