Review of claude/6950-fix (54ecf7c03) and claude/6953-fix (ca1dbc975), both on upstream/main c652b3c11; nothing on
main since then touches lightroom_catalog.rs, sidecar.rs or crs.rs (main now 47d9fef1b).

6950 verdict: CLEAN
6953 verdict: CLEAN
Together: CLEAN. They merge without conflict in either order and both orders give the same tree (666e21d16). They
also merge cleanly onto current main. The engine lib tests pass on the merged tree.

== 6950: turn the cached XMP's crop into the photo's frame ==
merge_catalog_xmp (crates/engine/src/lightroom_catalog.rs:1693-1697) now runs the packet's crop through catalog_crop
with the same frame (in_photo_frame) and stored aspect that mapped_settings uses for the develop text's crop. This is
the root cause: merge_into/merge_develop (sidecar.rs:477-486) applies a partial's crop exactly as given, and this is
the only place where the packet's develop settings are merged on the catalog path. No double turn: a usable text crop
replaces the packet's afterwards, an unusable or deferred one keeps it (preserve_crop), untouched rows drop
sc.develop, and catalog_crop returns early for Normal and angle 0. Callers are the GUI import, library/file
importLightroom over CLI, control and MCP, and web, all through apply(). There is no cache, undo or version
interaction beyond what the import step already does.
Findings: none.
Nits:
- docs/lightroom-catalog-import.md:169 documents "Without a stored size ... a straightened crop is fitted to a
  square image" as behaviour, but it is a known shortcoming (the branch's own follow-up 2). Better to leave it out
  or describe it as a limitation.
Out-of-scope follow-ups (already listed in claude/report-6950): catalog_xmp_masks / mask_aspect use the shown aspect
when the catalog has no size (lightroom_catalog.rs:1333, :1045). catalog_crop uses a square in the same case
(:1200).

== 6953: an edited later row of a staged record is its own edit ==
AddedRecords::staged (lightroom_catalog.rs ~2240) now restores the record's start state for a row with an edit of its
own as well as for an untouched row. The predicate is moved out of library_row_start into the shared edits_of_its_own,
so the staged path and the library path now decide this the same way. That is the root gap. The `look` flag puts the
import look back when an earlier untouched row gave it and the start state had none (apply_import_look before the XMP
and text merge, :1939). This matches the stored look a library photo keeps on reimport. I traced 1, 2 and 3 rows of
untouched and edited records and found them consistent. A same-bytes duplicate record (offline=false) already has its
look in its start state, so look stays false there, which is correct. The library path's behaviour is unchanged
(same short-circuit order). Extra cost: two XMP parses per repeated row only.
Findings: none.
Nits:
- No docs/whats-new.md entry, although a first import of such a catalogue now gives different settings than before.
  6950 adds one for a change of similar size.
- The PR title says "Catalogue import" and 6950 says "Catalog import". The repo uses both.

== Checks run ==
- cargo fmt --all --check on the merged tree: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings on the merged tree: clean. Not run separately on each
  branch.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, merged tree: 4132 passed, 0 failed, 12 ignored.
- lightroom_catalog:: tests on each branch alone: 146 passed on each.
- Each fix reverted (lightroom_catalog.rs from main, tests kept). The 6950 test
  cached_xmp_crops_land_where_the_develop_texts_do FAILS (tests.rs:2218). The 6953 test
  two_edited_rows_of_a_new_file_give_the_second_rows_edit_on_every_import FAILS (tests.rs:4812). Both pass with
  their fix. Each test uses its own Session, with no shared ids or globals.
- cargo check -p lightcraft-engine --target wasm32-unknown-unknown on the merged tree: builds. Its warnings are only
  in files neither branch changed.
- Hygiene: no CRLF, no scratch files, no other vendors' names in new prose or commit messages. The commit and PR text
  match the diffs.
Not run: cargo xtask ci / ci --quick, xtask wasm with its own flags, engine integration tests, other crates' tests,
the ui-egui suite, Windows/macOS legs.
