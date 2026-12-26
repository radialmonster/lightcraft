# Review: claude/5593-r1 and claude/6208-fix

## (a) claude/5593-r1 at 8809a4a46 (one commit on PR #5593 head 377eceaea)

Verdict: NOT CLEAN (one low-severity finding; the deferred reload is right).

Deferred reload: checked every return after the proving loop (too many / repeated match, re-import error, reused_copy error, nothing added): each reloads nothing and names the changed photos; reloads run only after the render is imported or a copy reused, inside the same merged undo step. No render is lost, overwritten or double-imported on those paths; trashed and unreadable matches keep their older-round handling (never reloaded or restored, warning kept). The #6158 test change (trashed copy with an alias spelling is relinked to the render placed beside it) matches the exact-spelling behaviour settled earlier.

Findings
1. Low. crates/engine/src/cmd/convert.rs:993 (name_key) and :1005 (same_place, `named`) fold names with to_lowercase only, while the crate already has crate::export::fold_key (export/place.rs:174, re-exported in export.rs:43), which export placement uses for exactly this question (decomposed Unicode forms, and letters that lowercase alone does not fold, such as ϴ/θ). Scenario on macOS (APFS/HFS+ treat both Unicode forms as one name): a trashed or missing edit copy whose record spells `café-Edit.tif` decomposed, file gone; after an edit, Edit In renders the composed `café-Edit.tif`; name keys differ, so the place is not reserved, the changed render takes it, and the library has two records for one physical file with stale facts on the older one: the defect thread PRRT_kwDOU1ac_M7JDhXo asked to close "with the volume's rules". The report lists it as a follow-up, but the fix is one line: key and compare file names by fold_key(file_name) instead of to_lowercase. Not reproducible on Linux ext4 (both forms are distinct files there), so it is shown by reading, not by a run.

Nits
- convert.rs:887-897 (prove_match comment) and :976 (reused_copy): they still describe a record naming the render's own file by another spelling (#6158) as a live case; with alias spellings now reserved it is reachable only through a dangling link name. Keep the guard, say that.
- convert.rs:1000-1010: same_place asks the disk about both folders (up to twice) for every held record with the same file name in another folder; on a mounted but unreachable network share each stat can block Edit In for the share's timeout. Rare (needs a same-named edit copy on that share); worth a comment or a check order that skips the disk when no record folder could be the render's.
- convert.rs:842: reason "changed" is new; the command help (:1618) lists only unreadable | trashed. It reaches only error text today, so harmless, but the help or the doc comment of push_failure should agree.

Commit message and report text match the diff; no CRLF, no scratch files, no other vendor names.

## (b) claude/6208-fix at eb7c81eae (one commit, for #6208)

Verdict: CLEAN.

All 17 catalogs parse, each holds the key once, appended at the end. Read in the sentence each fills ("Fonts: {} (OFL)", joined as "Inter / <group>"): de, fr, es, it, pt-br, sv, fi, pl, cs, ru, uk, ja, zh-hans, zh-hant, vi read naturally; ka not judged. The group only shows when craft-fonts are embedded, so Georgian and CJK glyphs are present wherever it shows. No other open PR for #6208 found.

Test: it checks only languages whose formats catalog translates that sentence, and asks for a value differing from the English phrase; it fails without the catalog entries (verified) and fails for a later catalog only if that catalog translates the sentence and leaves the phrase out, which is the mixed-language line #6208 is about. Same kind as catalogs_contain_core_workflows; not a trap for unrelated catalogs.

Nits
- crates/ui-egui/locales/id.json (new last line): "keluarga fon craft-fonts" while the Indonesian sentence says "Font:"; "keluarga font craft-fonts" keeps one word in the line.
- crates/ui-egui/src/theme.rs:735: tr(CRAFT_FONTS_GROUP) hides the key from the source scan in i18n/gaps.rs; add CRAFT_FONTS_GROUP to app_messages() (i18n/tests.rs:1457), as the notices constants are, so the gaps report and contextual-entry check keep seeing it from source and not only from catalogs.

## Merge
The two branches touch different crates and files; no interaction.

## Out of scope
None new beyond the nits.

## Checks
Ran (a): cargo fmt --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2 (4125 passed, 0 failed); with convert.rs reverted to 377eceaea the three new or changed tests fail (external_edit_failing_on_a_later_match_never_reloads_the_stale_copy, external_edit_never_places_a_changed_render_at_a_path_a_record_spells_another_way, external_edit_again_keeps_the_render_a_restored_copy_names_by_another_spelling); cargo check --target wasm32-unknown-unknown -p lightcraft-engine (ok).
Ran (b): cargo fmt --check (clean); cargo test -p lightcraft-ui-egui --lib filtered i18n:: theme:: about at RUST_TEST_THREADS=2 (90 passed); with the locales reverted the new test fails; catalogs parsed with a JSON parser; cargo clippy -p lightcraft-ui-egui -D warnings on the library (clean); with --all-targets it fails with 20 drop_non_drop errors in untouched test files (widgets/tests_text_button.rs, widgets/icon_button_tests.rs and others) under the local rustc 1.98.1, not caused by this diff.
Not run: cargo xtask ci, the full ui-egui suite (memory), macOS or Windows (case and Unicode-form folding judged by reading), glyph tests with CRAFT_FONTS_DIR, the app itself.
