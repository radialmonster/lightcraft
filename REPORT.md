Branch: claude/6885-d6
Head: ee5b4ed3d (base: claude/6885-d5 at 5b4244431; no merge of main, no production code changed)
Note: two commits, not one. The first (9409cfa4f, the brief's finding) was pushed as soon as it compiled; the second
(ee5b4ed3d) adds the cases the rule sweep asked for. Folding them would need a force-push, which the rules forbid.

What changed (crates/engine/src/lightroom_catalog/tests.rs only)
1. Review finding 1: a_cached_packet_after_an_untouched_cropped_row_keeps_the_crop_but_not_the_files_sliders gains
   "same bytes, put back to its start": a new raw whose bytes match a library photo (staged path), sidecar Contrast +30
   and crop 0.1-0.9; row 1 untouched with catalogue crop 0.3-0.7, row 2 untouched with no crop, row 3 edited with only a
   cached packet. Asserts the import look's crop and Contrast and the packet's Exposure. The kept-crop assertion now
   compares all four crop edges with the catalogue's crop (within 1e-6), not only the width.
2. Rule sweep, new test a_cached_packet_starts_from_the_import_look_only_over_the_files_own_settings (new import and
   matching-bytes record, each with: one row whose packet is a caption alone -> file's Exposure and Contrast stay,
   caption set; an edited row with develop text Contrast -20 then a packet-only row -> first row's Contrast stays).
3. Rule sweep, a_cached_xmp_only_row_doesnt_keep_the_files_other_sliders gains "browsed, original offline" (Local record
   with sidecar settings, original removed before the catalogue import, packet-only row -> import look's Contrast).

Rule removals (each run against cargo test -p lightcraft-engine --lib lightroom, 230/231 tests)
- restored_file_only.is_none() guard (:1813): passed all at d5; now fails the new crop case (passes at head).
- if catalog_crop keep crop (:1666): fails (crop test).
- file_only && settings -> file_only (:1664): passed all before; now fails test 2 (caption-only case).
- FileOnly::of ignoring the staged set (:2130): passed all before; now fails test 2 (edited row then packet, new import).
- !gave_settings dropped from still (:2062): passed all before; now fails test 2 (edited row then packet).
- || untouched_local() dropped from file_only (:1827): passed all before; now fails case 3 (browsed, original offline).
- restored_file_only ignored (:1811), promoted_untouched dropped (:1823), !untouched_local() dropped from stored_edited
  (:1824), file_only = true dropped for a file-step record (:1906): already failed existing tests.
Removals that still pass every test, and why they can't be observed:
- catalog_crop &= !reset (:1951): reset puts the photo on file_import_look, the same look a later packet starts from, so
  the "kept" crop equals the look's crop.
- !keep_develop in file_only for the shape (:1970) and in still (:2062): keep_develop needs stored_edited, which needs
  !made_by_import && !untouched_local, exactly the cases where the library-path file_only is false; on the staged path
  file_only comes from still, which an earlier row of the same photo (same keep_develop) only set when !keep_develop.
  So file_only && keep_develop never holds.
- file_only && in catalog_crop = file_only && catalog_cropped (:1828) and in FileOnly::stays (:2141): catalog_crop is
  only read inside merge_catalog_xmp's file_only branch and by stays together with file_only, so a crop mark without
  file_only does nothing.

Checks run
- cargo fmt -p lightcraft-engine --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- cargo test -p lightcraft-engine --lib lightroom (RUST_TEST_THREADS=2): 231 passed at head (lightroom_catalog alone: 147
  passed after the first commit).
- The 15 rule removals above, each a rebuild and run of the same filter.
Not run: full engine lib suite, other crates, wasm check (tests only), cargo xtask ci.

REVIEW: Added the restored-record case to the crop test (an untouched cropped row, an untouched row without a crop, then a packet-only row on a matching-bytes original), which fails with the restored-record guard removed; the kept crop is now checked against the catalogue's crop edges. Also added cases for three other rules that no test caught (a metadata-only packet, a packet after an edited row, a browsed record with its original offline); the remaining unchecked guards can't change the result and are listed in the report.

Follow-ups
- The redundant guards listed above (:1828, :1951, :1970, :2062 !keep_develop, :2141) could be dropped or turned into
  debug assertions; left as they are since this round adds tests only.
