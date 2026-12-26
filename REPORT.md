# Report: 7002-c2 (PR #7002, fix/issue-6269)

Branch: claude/7002-c2
Head: 2eb7bcfb8d03fa8f955fe982fc10b64c1112f255
Base: 3b545e62eddbb7338e997817c2c3e3ddaebdbcf2 (claude/7002-c1; PR head 966f88b8f; merge base with main 2c204b43b). Not rebased, main not merged.

Deviation from the brief: the branch has TWO commits on 3b545e62e, not one. The first (8da29e01a, place on capped expansions) was pushed before claude/report-6980-7002-review appeared. That review has a finding for 7002, and settling it in the same commit would have needed a force-push, which the rules forbid. So the review fix is a second commit (2eb7bcfb8). Squash them when applying if one commit is wanted.

## Commit 1 (8da29e01a): a capped expansion names its place
Root cause: `capped_origins` was keyed by the row's open key (place + path), but the published `capped` set kept only the path. Pictures under Home and the Pictures place are different rows with separate expansions, yet both mapped to the same entry. The toast dedupe was also by path only, so a new expansion request at a row that capped again was not told.
Change: each capped expansion is now `CappedExpansion {place, path, request}`, where request is the instruction's stamp (`Said::at`). `ui.inspect` → `localExpansion.capped` is now a list of `{place, path}` instead of a list of paths. The toast is deduplicated by row and request.
`errors` and `pending` are unchanged, and the docs say why. A listing belongs to the folder: the fs cache is per path, so every place that shows the folder shares the same listing and the same error. `pending` is one boolean. Adding a place to `errors` would repeat the same error under each place and change the reply shape for nothing. docs/library-shortcuts.md describes the `{place, path}` entries and why `errors` is keyed by path.

## Commit 2 (2eb7bcfb8): review finding (b)1, error and cap in different draws
Root cause: `publish` called `app.toast`, which replaces any toast still on screen. A listing error told in one draw was replaced a draw later by the cap toast and never told again. The c1 combined sentence covered only the same-draw case.
Change: a small `tell` helper joins the new sentence to a toast that is still on screen, the way `mask_limit_notice` does in app.rs. It skips a sentence the toast already contains and extends the expiry. The one-draw combined sentence and its translation key are removed, because joining now covers that case too.

## Tests (crates/ui-egui/src/panels/left/local.rs)
- a_capped_expansion_is_told_once_per_row_and_request (new): FAILS with path-only dedupe and path-only JSON emulated (the same folder capped under another place was not told). Passes with the fix.
- a_capped_expansion_names_its_place_when_places_overlap (new, real folders, places Home and Home/Pictures, budget 1, Pictures under Home expanded, the Pictures place opened plainly): FAILS without the fix (capped was ["…/Home/Pictures"] with no place). Passes with it.
- a_cap_in_the_next_draw_does_not_hide_a_listing_error_still_on_screen (new): FAILS with `tell` reduced to `app.toast` (replacement). Passes with the fix.
- a_listing_error_and_a_capped_expansion_in_one_draw_are_both_told (c1) still passes. It also fails with replacement.
- recursive_expand_does_not_revoke_opened_siblings_when_listings_complete: the assertion is updated to the `{place, path}` shape.

## Checks run
- cargo test -p lightcraft-ui-egui --lib -- panels::left::local::tests: 32 passed, also with RUST_TEST_THREADS=2.
- Revert runs as listed above.
- cargo fmt -p lightcraft-ui-egui --check: clean.
- cargo clippy -p lightcraft-ui-egui -- -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: fails only on the 20 pre-existing clippy::drop_non_drop errors in test files untouched here (toolchain 1.98). Nothing in local.rs.
Not run: full ui-egui suite (out of memory here), cargo xtask ci --quick, wasm check (no shared or engine code changed), app run and screenshot.

## Thread replies
- PRRT_kwDOU1ac_M7JEI1Q (bot, local.rs:989): Fixed in c1, now extended. Error and cap notices no longer overwrite each other, in the same draw or in later ones: each joins the toast still on screen. Tested both ways.
- PRRT_kwDOU1ac_M7JEI1R (bot, docs/library-shortcuts.md:124): Fixed in c1. The doc says folders past the cap stay closed with a toast, and that exactly 256 opens them all without one.
- PRRT_kwDOU1ac_M7JE1tl (wanikhawar, local.rs:985): Fixed. The c1 change covered the same draw. Since listings arrive in the background, a notice now also joins a toast still on screen from an earlier draw instead of replacing it. Tests: a_listing_error_and_a_capped_expansion_in_one_draw_are_both_told and a_cap_in_the_next_draw_does_not_hide_a_listing_error_still_on_screen.
- PRRT_kwDOU1ac_M7JE1tn (wanikhawar, local.rs:976): Fixed. `localExpansion.capped` now lists `{place, path}` for each capped expansion, and the toast is deduplicated by row (place and path) and request. A new request that caps again is told again. Covered by a test with overlapping places (Pictures under Home vs the Pictures place) and a dedupe test. `errors` stays keyed by path because a folder's listing is shared by every place that shows it; the docs now say so.
- PRRT_kwDOU1ac_M7JE1tr (wanikhawar, docs/library-shortcuts.md:124): Fixed in c1. The doc describes the refusal condition: the toast appears when a folder past the 256 cap is left closed, and exactly 256 opens them all without one.

## Review report claude/report-6980-7002-review, part (b)
- Finding 1 (error then cap in different draws): settled by commit 2.
- Nit (long combined sentence, new translation key): settled. The combined key is gone, and the two existing sentences are joined.
- Its note that leaving the place off `capped` is consistent with errors/pending is superseded by the brief and the thread above.

## Follow-ups
- app.rs `toast_for` (crates/ui-egui/src/app.rs ~1217) still replaces an unexpired toast for every other caller. Any two notices within 1.4 s lose the first. This predates the PR.
- ui-egui clippy --all-targets: 20 drop_non_drop errors on main in widgets/*tests*, panels/edit/point_color_controls_tests.rs and panels/right/history_sdk_action_tests.rs.

## PR title/body
Title unchanged. Add to the body: "`ui.inspect` → `localExpansion.capped` lists each capped expansion as `{place, path}`, so a folder shown under two places is told apart. Local listing notices join a toast still on screen instead of replacing it."
