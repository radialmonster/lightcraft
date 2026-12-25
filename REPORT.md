Independent review: claude/4182-r2 (1c79ffb27, two commits on a77279f99), for "Fixes #4182"

Verdict: NOT CLEAN (one minor finding; the rest of the change holds up)

Findings

1. Minor: copies of an original that was relinked to another file are measured against that other file's names, so Reload splits them.
   crates/engine/src/cmd/convert.rs:1100-1105 (reload_ops_held: `original = cat.photo(root).meta` for any copy).
   Scenario (confirmed with a scratch test, not committed): original O and copies C1, C2 on a.png; O is relinked alone to b.png (photo.relink moves only the selected photo) and has "Other Body"; C1 and C2 have "Old Body". a.png's Make is fixed; Reload of C1 only. Result: C1 "New Body", C2 "Old Body" (C2's name differs from O's, so `own` keeps it). Two copies of one file now list two bodies in the Camera filter, which is the #4182 symptom and contradicts the PR body's "Reloading any photo in a virtual-copy family updates the family".
   Root-cause fix: measure an unselected member against the pre-read names of the family member that shares this file: the root when shares_reload_source(root, ph), else the read's representative `ph` (or any selected member), all from the catalog before the ops apply. Add the scenario above as a test.

Nits
- "fixed with an EXIF tool" (whats-new, commit messages, test comments, PR body) reads close to a product name; "a metadata editor" says the same without it.
- take_source_names' `shared: Option<&Meta>` does two jobs (marks the photo as unselected and gives the names to compare with); two parameters, or a small enum, would read more plainly. Not a behaviour issue.
- The film-gear rule compares the file's camera with the photo's film camera exactly (convert.rs:850-851). If the person later edits the film camera field (a typo fix) and the file has no lc:scan* in its own XMP, Reload makes the film camera the photo's camera and the device name read from the sidecar at import is lost. Rare: the export writes lc:scan* into the file, and meta_of reads it back.

Questions the task asked
- Reload and Relink of photos with virtual copies: Reload updates the original and copies that had the original's names, keeps copies' own names and unselected empty fields, all in one undo step (tested); the gap is finding 1. Relink still moves only the selected photo; family members already at the destination take facts but not names, as on main.
- Film cameras and lenses: a file whose camera/lens is the photo's film camera/lens keeps the device, for Reload and Relink (tested); see the nit on edited film fields.
- Lens profile chosen by hand: the lens name stays, the lens make follows the file, for Reload and now Relink to a replacement (tested); lens_ops still keeps the chosen profile.
- Several photos in one undo step: yes (reload_gives_photos_and_copies_the_names_their_files_state checks one undo restores all).
- Offline originals: no probe, no ops; names unchanged (tested; that test passes on main too, as a guard).
- Names a person would lose: camera/lens names are not directly editable; they come from file reads, lc:scan* (file XMP or sidecar) and a chosen lens profile, and the last two are kept. Relink of the same bytes keeps catalog names as before; Relink to a replacement is now more conservative than main (keeps a chosen lens name and the film device). I found no ordinary path that drops a name a person set, beyond the rare film-field nit.
- Other callers: import's promote_photo (commit.rs:699) and library.recheckPreviewOnly share reload_ops and now also take the file's names for the target; both read the current file, so that is consistent. The superseded-read path (reload.rs:77) applies names only for the same content hash. lookup_meta_changed now includes lens make, so remembered lens misses are cleared on a lens-make fix. A camera-name change on an edited raw goes through reload_wb_op with the new name, as the updated existing test checks.
- Could it be simpler: the shared rule with Relink (source_name moved to convert, take_source_names) is a fair simplification of missing.rs. The family rule is about as small as the chosen behaviour (keep copies' own names and unselected empties) allows; fixing finding 1 does not make it larger.
- Merge with current upstream main (ee3ec8a06): merges cleanly (git merge-tree); convert.rs, missing.rs and reload.rs are unchanged on main since a77279f99.

Other checks against the review list
- No cache keys, versions, UI, CLI/MCP schema or web paths change; the photo.reload help text is updated. No GPU/HDR involvement.
- Tests assert relations and use TestDir per test; no shared globals; ran at RUST_TEST_THREADS=2.
- One existing test changed (convert.rs:1376): it asserted the old behaviour (a reload keeps a stale camera); it now asserts the file's camera. That is a deliberate behaviour change, named in the PR body, not a weakened test.
- Hygiene: no CRLF, no scratch files, no unrelated changes. Co-author credit for the earlier PR's author is in both commits and the body.

Out-of-scope follow-ups
- None beyond finding 1.

Checks run
- cargo fmt --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4079 passed, 0 failed, 12 ignored.
- Revert check: main's production code in convert.rs and missing.rs with the branch's tests kept: 5 fail (reload_takes_the_camera_and_lens_names_the_file_states, reload_gives_photos_and_copies_the_names_their_files_state, reloading_only_a_copy_gives_its_original_the_files_names, relink_to_a_replacement_keeps_a_chosen_lens_name_and_the_device_of_film_gear, and the updated existing test); reload_keeps_the_names_of_offline_originals passes on main (a guard).
- Scratch test for finding 1: fails on the branch (C1 "New Body", C2 "Old Body"); not committed.
- cargo xtask wasm: ok.
- git merge-tree against upstream/main ee3ec8a06: clean.
Not run: full cargo xtask ci, ui-egui/mcp/cli suites and e2e sweeps, Windows and macOS legs.
