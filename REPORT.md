# Independent review: claude/4182-reload-names (6e980f0cc, on main aed1672fc) for #4182

Verdict: NOT CLEAN (one medium finding; the rest of the change holds up)

## Findings

1. Medium: if you reload only a virtual copy, a stale name stays on the original, so the camera filter lists the body twice again.
   Where: crates/engine/src/cmd/convert.rs:1097, with the `own` rule at :850.
   How it happens: photos that are not metadata targets are compared with `ph`. `ph` is the photo read, which is the first selected id (reload.rs plan_ids). When that is a copy whose name is empty, `own` (mine non-empty and not equal to "") keeps the unselected original's old name. Meanwhile fill_missing_meta_for fills the copy with the file's name. The family now carries two names. That is the duplicate this issue fixes, and the PR body says "Virtual copies that had the reloaded photo's name follow it".
   Reproduced with a scratch test (not committed): original camera "Old Body", its copy's camera "" (copies can hold cleared fields; recheck.rs:63 says so). Running photo.reload with ids [copy] and the file stating "New Body" left the original at "Old Body" and gave the copy "New Body".
   Root-cause fix: measure "the name the family shared" against the family original's pre-read meta (`copy_of.unwrap_or(id)`), not against the selected representative. Alternatively, let an original (copy_of None) always take its file's names and keep the `own` test for copies only. Add the copy-only reload above as the test.

## Nits

- In both relink and reload, a hand-chosen lens profile keeps the lens make as well as the lens name (convert.rs:852, `film_lens = lens_chosen || ...`). Choosing a profile writes only meta.lens (lens_choice.rs:66-69), so the catalog's lens make is just the old file's. A lens make corrected in the file, which is exactly this issue, is then ignored for those photos. Keeping the lens name alone would be enough.
- Relink behaviour changes silently. A replacement file (not the same content) now keeps a chosen-profile lens name and lens make, and keeps the device when the file names the film camera or lens. Main took the replacement's names. The change may well be right, but no relink test pins it: disabling the chosen or film exceptions fails only the reload unit test. Neither the commit message nor the PR body mentions it.
- "Another catalog's wording" claims: the docs/whats-new.md entry, the PR body ("Photos imported from another catalog take the file's wording"), the commit message and the take_source_names / source_name doc comments all say a catalog import gave a photo another catalog's wording. Catalog import (lightroom_catalog.rs ~1835) never stores that catalog's camera or lens names. It uses LightCraft's own probe of the file, or the duplicate's names. The sentence describes no behaviour; drop it or reword it to "names an older read stored".
- The new test reload_keeps_the_names_of_offline_originals also passes without the fix. It works as a guard, not a regression test, and it ignores the reload result (`let _ =`).

## The changed assertion (convert.rs ~1368, reload_changes_the_offline_render_key_...)

The change is right. The old line asserted the bug: a stale catalog camera that survives a reload stating another camera. The test still checks what its name says, because the white-balance mode changes and the render key changes. Since the camera now changes too, the mode flips through camera inference and no longer through an explicit SetSourceWb. With the SetSourceWb branch of reload_wb_op disabled, this test still passes. The explicit-mode path is still pinned by review_reload_reads_white_balance_after_classification_and_camera, which fails under that sabotage, so no coverage is lost.

## Checked, no finding

- Callers of the shared rule: Relink (missing.rs:341; same-content still keeps names) and the reload family (reload_ops_held). The stale-read path (reload.rs:77) is gated by an equal content hash, so the names are the same bytes'. Automatic preview-only recheck (recheck.rs: copies are not metadata targets, and an empty copy field stays empty through `own`). Browse promotion (import/commit.rs:699). Folder sync does not call it.
- Names are not hand-editable (photo.setMetadata has no camera or lens fields), so a reload cannot overwrite a user's edit other than the chosen-profile lens name, which is excepted.
- Film gear: probe.rs restores the device from lc:scan* in the file's XMP. The exception covers a file that lost that XMP and is needed (the test fails without it).
- Each exception has a test that fails without it: film, chosen, the copy `own` rule, blank-name trim, and lens make in lookup_meta_changed. lookup_meta_changed with lens_make is right, because profile_for reads lens_make.
- Undo: one step (tested). A second reload is a no-op (tested). No cache, process or look version is involved. No platform-specific code.
- Hygiene: no CRLF, no scratch files. The diff is limited to the fix, tests and whats-new. No other vendors' product names in new prose; test strings use camera model names, as existing tests do.

## Out-of-scope follow-ups

None new.

## Checks

Ran:
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4062 passed, 12 ignored.
- Fail-without-fix: with take_source_names made a no-op, 3 of the 4 new or changed tests fail (offline-originals passes, see the nit).
- Mutation of each exception, as above.
- Scratch reproduction of finding 1.

Not run (environment): cargo xtask wasm failed before reaching changed code. It stopped in lightcraft-wincolor and lightcraft-fetch, which the diff does not touch, because the wasm32-unknown-unknown target is not installed in this container.

Not run:
- full cargo xtask ci
- mcp/cli integration and e2e suites
- lightcraft-ui-egui tests (the diff does not touch it)
- GitHub issue and PR text: the GitHub API is not enabled for this repository in this session, so #4182 and #4192 were not read.
