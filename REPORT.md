Reviewed: 79b8db65f369b8f0bb2cef2634465c1e120e7373
Verdict: CLEAN

Review of pull request #6885 (issue #3434), FINISH NOW scope: the two commits since the d12 review (0ded4ddb9 -> 0ad67a130 -> 79b8db65f), the two 12-28 threads they answer (PRRT_kwDOU1ac_M7Jf9T9 sidecar.rs:694, PRRT_kwDOU1ac_M7Jf9WM lightroom_catalog.rs:2240) and the direct callers of the changed lines. Thread PRRT_kwDOU1ac_M7Jf9SD (catalog format number vs main) is out of scope. Read-only.

Neighbour list (own, before the author's report)
- settings_by_after_read: one caller, start_from_file (import/commit.rs:383), used by import and Local browse. Read Metadata from File keeps its own step. Writer of lc:edited (sidecar writer) unchanged.
- packet_edit: callers packet_on_import_look (file-look reset) and library_row_start (later-row start, #6298). merge_catalog_xmp sets sc.upright = None (lightroom_catalog.rs:1724), set_frame then leaves placed_upright None, so the merge indeed never applies a saved matrix.
- has_saved_upright_transform elsewhere (crs.rs, upright warnings): untouched.
- No signature, type, field or cfg(windows/macos/wasm32) change; no render, wire, cache or journal change.

Regression pass (head vs 0ded4ddb9)
- Full lc:settings packet, lc:edited True, settings equal to import look (or differ only in what is_edited ignores): NoOne -> Person, History [Import, "Settings from XMP"]. Intended by thread T9.
- lc:edited False, or absent, or a partial/other-app packet: unchanged (match arms give the same values as the old expression).
- Cached catalog packet whose only develop content is a saved Upright matrix (malformed or modeless), photo with only file settings: file look kept (was reset to import look). Intended by thread WM.
- Same packet as a later row of a repeated path: still starts over from the stored photo, as on main (explicit upright_matrix() in library_row_start). Unchanged.
- Packet with an Upright mode the merge can't give: still counts via its UprightGeometry warning. Unchanged.

Findings
None.

Root cause
Thread T9's cause was that one expression gated the sidecar's explicit provenance word behind the value comparison, which is only meant to infer provenance when the sidecar says nothing; the commit makes the stated word decide and keeps the inference for the unmarked case, which removes the cause rather than special-casing Reset. Thread WM's cause was that packet_edit answered "is this an edit" from raw XMP keys (the matrix shortcut inherited from main's later-row rule) instead of from what the catalogue merge applies; the shortcut is removed from packet_edit and kept only where main used it, so the two questions are no longer conflated. packet_edit still predicts the merge by re-parsing rather than asking it, but no remaining divergence was found for this PR's inputs (note, not a finding).

Reply texts
- T9 reply ("explicit lc:edited=True ... records the step even when the settings equal the import look; comparison only for packets without the marker"): true of sidecar.rs:696-702.
- WM reply ("a saved Upright matrix alone, malformed or modeless, leaves the file's settings intact"): true of lightroom_catalog.rs packet_edit and the two new test cases.
- SD reply (not part of this round, format number unchanged): true.

Notes
- The new Reset test asserts settings_by == Person and the History label; it does not run the follow-on catalogue import its doc comment mentions. The catalogue's reliance on settings_by is covered by earlier tests; fine.
- A Person record from an lc:edited True Reset has no edit time (p.edited None); author lists it. Nothing reads it ahead of History today.
- Choosing to keep main's matrix rule in library_row_start is a deliberate non-change; the author filed the main bug as a new issue (later row with only a matrix discards the earlier row's settings, main lightroom_catalog.rs:1788). Agree it is main's.

New issues
- None beyond the author's two.

Checks run
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lightroom_catalog sidecar import:: on 79b8db65f: 772 passed, 0 failed.
- Reverted sidecar.rs and lightroom_catalog.rs to 0ded4ddb9: a_reset_saved_to_the_sidecar_is_a_persons_settings_on_import and a_cached_packet_starts_from_the_import_look_only_over_the_files_own_settings fail. Restored.
- Probe: removed upright_matrix() from library_row_start: a_later_catalog_row_with_only_metadata_in_its_packet_keeps_the_earlier_rows_settings fails, so main's rule is guarded. Restored.
- cargo fmt --all --check: ok. git diff --check over both commits: ok.
- rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
Not run: full engine suite, ui-egui, desktop app clippy (no change outside engine), wasm check, mcp e2e, Windows/macOS builds, cargo xtask ci.
