Reviewed: 5b42444315cd6f897ceaaaeebeeed3e7c82c59f6
Verdict: NOT CLEAN

Review of PR #6885 at 5b4244431 (base: merge base aed1672fc with upstream main). Most care went to the newest commit, 5b4244431, which answers PRRT_kwDOU1ac_M7JLEmI.

Neighbour list (made before reading the author's report)
- Every caller of untouched_crop (one, apply_prepared) and every reader of gave_settings (only the still-file-only rule).
- Rows of one file in every order: untouched crop then cached packet; a caption-only row in between; two untouched rows; an edited develop-text row in between; a packet that has its own crop or HasCrop=False.
- Each way a row resolves: a photo the file step just made (library path, FileOnly::of), a staged record (same bytes or offline, put back to its start by a later untouched row), a browsed Local photo, an edited library photo with and without updateExisting (keep_develop, reset), virtual copies (own ids, not file-only).
- Orientation and flips: the crop kept must be in the same frame as the import look it is put on.
- Docs and PR text: docs/lightroom-catalog-import.md crop paragraph, What's New.
The author's report covers the same set, plus two sweep rules (restored record, updateExisting reset). Nothing missing from it with a real scenario.

Settled at the root: yes. gave_settings no longer carries the crop; the catalogue crop is its own per-photo mark that lives only beside the file-only mark (FileOnly::stays). Both halves of the thread are fixed for the library path (file-step photo, browsed photo) and the staged path. file_import_look keeps the photo's orientation and flips, so copying p.develop.crop onto it stays in the same frame (lightroom_catalog.rs:1081-1087, 1665-1669). A packet with its own crop or HasCrop=False still overrides it, because merge_into runs after the reset. No ordinary case changes: the mark is set only for repeated rows that are still file-only, and the only other effect of the old gave_settings |= crop was the still-file-only rule this commit sets out to change.

Findings
1. Low. The restored-record rule has no test. crates/engine/src/lightroom_catalog.rs:1813 (catalog_crop = staged.restored_file_only.is_none() && ...). Scenario: a new raw whose bytes match a library photo (staged path), sidecar with Contrast +30 and a crop 0.1-0.9; row 1 untouched with a catalogue crop 0.3-0.7; row 2 untouched with no crop (puts the record back to its start); row 3 edited with only a cached packet. Correct result: import look's crop and Contrast. With the `restored_file_only.is_none() &&` guard removed, the photo ends with the file's crop (0.1,0.2)-(0.9,0.8), and all 147 lightroom_catalog tests still pass (only my scratch test of this scenario failed). The code at the head is right (scratch test passes); the half-right fix is just not caught, and the brief asked for a test per fix. Fix: add this as a case to a_cached_packet_after_an_untouched_cropped_row_keeps_the_crop_but_not_the_files_sliders, using the same-bytes setup from a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders ("same bytes, after an untouched row"), asserting crop == import look's crop and Contrast == import look's.

Nits
- lightroom_catalog.rs:1951 `catalog_crop &= !reset` is untested too (removing it: 148 passed). By reading it is not observable today, since after the reset the photo's crop is the library import look's, which is what file_import_look gives; keep it as a guard, no test needed unless the two looks can differ.
- The new test asserts `width <` for the kept crop instead of the crop equal to the catalogue's; enough for this bug, slightly weaker than it reads.

Reply lines: true. PRRT_kwDOU1ac_M7JLEmI reply and the REVIEW line match the code; "fails without the fix" confirmed: with 5b4244431's lightroom_catalog.rs reverted, the new test panics (tests.rs:780). The proposed PR body sentence is accurate.

Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendors' names in new prose or the commit message. No version numbers touched by this commit.

Out-of-scope follow-ups
- Untouched later rows treat the two paths differently: a staged record is put back to its start (crop dropped), a photo the file step made is not (lightroom_catalog.rs:1947-1950, reset needs !just_imported), so row 1's crop survives an untouched row 2 only on the file-step path. Pre-existing, consistent with the mark on each path.

Checks run
- cargo fmt --check -p lightcraft-engine: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- cargo test -p lightcraft-engine --lib lightroom_catalog (RUST_TEST_THREADS=2): 147 passed at head (plus my scratch test, passing).
- Reverts: guard at :1813 removed -> only scratch test fails; line :1951 removed -> 148 passed; 5b4244431's lightroom_catalog.rs reverted -> the new test fails.
Not run: full engine lib suite, other crates, wasm check (engine-only change; the author reports it ok), cargo xtask ci.
