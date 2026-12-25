# Independent review: claude/650-sample-link (92ede39ac) for #650

Verdict: CLEAN

No blocking findings. The change adds a sample-submission hint and link to the preview-only notice (Edit, Info), gated by engine `files::raw_sample_wanted`, and `previewOnlySample` to `catalog.query`. The offline test matches the UI's (`thumb::offline_original` and engine `availability.is_offline` read the same state). `links::open` returns an error for a missing `open_url`, which shows as a toast. Desktop and web both provide `open_url`. The reason classifier builds its prefixes from the real RawError/TiffError Display strings at craft-libs ef61dfc. I checked every variant: NotRaw never reaches the catalog, and Unsupported is stored as bare text. The classifier is correct. The draft PR title and body match the diff, including its stated checks and its follow-up about persisting the cause.

Root cause: the deeper fix is to store the decoder's error kind on Photo next to `preview_only`, instead of reading it back from text. The draft PR names this as a follow-up, and the string approach is bounded and tested. That is acceptable for this issue.

Nits
1. crates/engine/src/files/probe.rs:349 vs crates/ui-egui/src/widgets.rs:388: there are now two lists of licensed codecs. If a second licensed codec is added to one list and not the other, the notice will show the licence explanation and still offer the sample link, or the reverse. widgets.rs could call `preview_only_cause(..) == Licensed`.
2. crates/ui-egui/src/widgets.rs:430 vs crates/engine/src/files/probe.rs:345: the guidance text is duplicated by hand ("keep the two alike"), and no test checks that the two match. An edit to one makes the app and automation say different things. A one-line test comparing `tr`'s English key with RAW_SAMPLE_GUIDANCE would catch that.
3. crates/engine/src/files/probe.rs:365: the list of damaged kinds is not an exhaustive match. If craft-libs adds a RawError or TiffError variant (for example an I/O kind), it is classed as Variant without warning and gets the sample link. An exhaustive `match` on a constructed value would make the compiler flag it.
4. crates/engine/src/files/probe.rs:349: the new code names another vendor's product, mirroring the decoder's own message. It is needed for the match, and the UI already does the same.
5. `previewOnlySample` is only in `catalog.query`; `photo.inspect` (crates/engine/src/cmd/query.rs:509) gives `preview_only` without it. docs/mcp.md documents this accurately.

Out-of-scope follow-ups
- Damaged raw is described as an unsupported variant: crates/ui-egui/src/widgets.rs:387 on main (`preview_only_explanation`). A raw stored with "corrupt raw data: ..." or "data truncated at offset N" shows "LightCraft can't decode this raw variant yet (corrupt raw data: ...)". That wording is now inconsistent with the new logic, which knows the file is damaged and correctly withholds the sample link. `preview_only_cause` could pick the wording.
- Persist the preview-only cause: crates/engine/src/files/probe.rs:395 on main (`preview_reason`). Storing the kind (variant, licensed, damaged) on Photo would replace the text read-back.

Checks run
- cargo fmt --all --check: clean. No CRLF, no scratch files, only crates/ and docs/ changed.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: only the known drop_non_drop errors in unrelated test files (icon_button_tests, tests_text_button, point_color_controls_tests, history_sdk_action_tests, date_picker/interaction_tests). None in the changed files.
- lightcraft-engine lib tests filtered to preview_only, sample_is_asked, unsupported_raw and decode_failures, at RUST_TEST_THREADS=2: 12 passed.
- lightcraft-ui-egui lib tests filtered to preview_only, at RUST_TEST_THREADS=2: 6 passed, including the new keyboard/accesskit link test.
- Revert check: with catalog.query back on photo_summary, unsupported_raw_imports_as_preview_only_and_survives_reopen fails at tests.rs:2183, the new assertion.
- Searched PRs for duplicates of #650: none.

Checks not run
- wasm check: `cargo xtask wasm` ran but could not finish because the wasm32 target is not installed in this environment. Result unknown. The engine now has craft-tiff as a normal dependency, but lightcraft-raw already depends on it, so the risk is low.
- Revert runs of the new engine classifier test and the ui-egui link test. Both would fail by construction: the classifier test needs the new symbols to compile, and the link test asserts the `link:rawSample:info` id that only this change registers. They were not executed reverted.
- Full ui-egui suite (out of memory here), e2e and crash sweeps, Windows/macOS legs, xtask layers/assets/parity.
