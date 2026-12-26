# PR #6961 round c1

Branch claude/6961-c1, head 753c61364 (one commit on the PR head c978e9a695fe257773ff25615266babd6adeb745; not rebased, main not merged).

## Decision
Both threads describe one real bug, now fixed. Root cause: catalog.query and the panel notice took "online" to mean "not known to be offline" (Availability::is_offline). In a synchronous session (CLI, headless MCP) that is a blocking file check during the query, one per eligible row. In the app (background mode) an unknown answer reads as online, so the link was offered before the first check had found the file, and a query answer could not be corrected later.

Fix:
- Availability::known(path): in background mode it answers from the cache like exists() (unknown or stale paths are queued; None meanwhile). In synchronous mode it checks nothing and returns None. The browser build, which has no file system, returns Some(true), as its probe always does.
- files::raw_sample_offered(reason, source, availability): raw_sample_wanted is tested first, so an ineligible row is never asked about. For a file-backed original it then requires known(path) == Some(true); a demo source counts as there. raw_sample_wanted's flag is now `online` instead of `offline`.
- catalog.query (query_summary) and the Edit/Info notice (preview_only_panel_notice) both use it, so they agree. The notice no longer uses thumb::offline_original for this.
- Consequence, documented in docs/mcp.md: a headless session gives previewOnlySample null for a file-backed raw, because it never looks for originals during a query. With --connect it follows the app's checks. What's New updated (no link for an original not found on its drive yet).

## Tests (each fails with the old "not offline" rule restored; I ran this and checked)
- engine files::tests::catalog_query_offers_a_sample_only_for_an_original_known_to_be_there: two file-backed rows (an eligible variant and a damaged one). Synchronous session: no sample, and the probe is never called. Background: the first check is held on a channel (60 s bound, released by the test); the page returns with no sample. After release: sample. After invalidate with the file missing: none. File back: sample. Every probe call is for the eligible path only, and none runs on the query's thread. With the old rule it fails at the synchronous step (sample shown, probe called).
- ui-egui headless::tests::preview_only_sample_link_waits_for_a_known_online_original: the Info notice on a file-backed eligible raw shows no link while the first check hangs, shows it once the file is found, hides it while the file is missing, and shows it again on reconnect. The probe never runs on the UI thread. With the old rule it fails at "no sample link while the first check hangs".
- Updated: unsupported_raw_imports_as_preview_only_and_survives_reopen now expects null in its synchronous session; the raw_sample_wanted unit test follows the `online` flag.

## Checks this round
Ran and passed: cargo fmt --check (engine, ui-egui); clippy -D warnings for lightcraft-engine --all-targets and lightcraft-ui-egui --lib; engine lib tests filtered to files::, availability and query at RUST_TEST_THREADS=2 (267 pass); ui-egui lib tests filtered to headless::tests::preview_only (3 pass).
Failed, not caused by this PR: clippy --all-targets for ui-egui reports "call to std::mem::drop with a value that does not implement Drop" in test files this PR does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, widgets/date_picker/interaction_tests.rs, panels/edit/point_color_controls_tests.rs, panels/right/history_sdk_action_tests.rs) under rustc 1.98.1. None of the errors are in changed files.
Not run: wasm check (no wasm32 target installed here; the change adds one cfg!(target_arch = "wasm32") branch), xtask layers/assets/parity, the full ui-egui suite, e2e tests, cargo xtask ci.

## Follow-ups
- The ui-egui test-file clippy errors above, if CI's toolchain is the same.

## Thread replies
- PRRT_kwDOU1ac_M7JAnJf: Fixed both parts. catalog.query now uses Availability::known, which answers from the app's background cache and never checks a file in a synchronous session. It offers the sample only for a confirmed Some(true), after the eligibility test. A test holds the first probe and requires the page to return without a sample, then covers missing and reconnect.
- PRRT_kwDOU1ac_M7JDhGp: Fixed. The notice and catalog.query share raw_sample_offered: eligibility first, then a confirmed online answer from the background cache; unknown or missing gives no link. A headless test covers a blocked first probe, a missing result and a reconnect, and checks that no probe ran on the UI thread.

## PR body: changes
The body changes. Its checks line must list only checks that actually ran; whoever updates the PR should put in the checks of the final head. Full new body:

A raw LightCraft can't decode is shown from its embedded preview, and the notice explained why but not what to do
next. The Edit and Info notices now say how to submit a sample file at raw.pixls.us, warn that the site publishes
every file, with its metadata, under CC0 (so only send your own test shots you don't mind sharing), and link there.
The link works by keyboard and is exposed as a link named by its label.

The link is offered only when the decoder reports a raw variant it doesn't handle yet (CR3 included) and the
original is known to be there. It is not offered when the file is most likely damaged or exceeds a size limit
(corrupt data, truncated, invalid structure, missing tag, any other CR3 failure), for a codec refused for licensing,
or for an original that is offline or not found yet. Each decoder error kind is classified where it is still typed,
and reasons stored by earlier versions that show damage or a limit don't start asking either.

Whether the original is there is never checked on the UI thread or during a query. The app answers from its
background file checks, so the link appears once the file has been found. A headless session checks no file during
a query, so it doesn't offer the link for a file-backed raw.

`catalog.query` gives the same answer as `previewOnlySample: {url, guidance}`, or `null`.

Tests: the classifier for every error kind and older stored reasons; `catalog.query` for a variant, a damaged and
an over-limit raw, and for a file-backed raw whose first check hangs, is missing and comes back; the notice's link
by keyboard, absent for a licensed codec, a damaged, an over-limit and a corrupt CR3 file, and absent until a
hanging first check finds the original. They fail without the change.

Checks on the latest head: fmt; clippy -D warnings for the engine (all targets) and ui-egui (lib); engine lib tests
for files, availability and query; ui-egui lib tests filtered to preview_only. Not run on the latest head: wasm,
xtask layers, assets and parity, the full ui-egui suite, e2e tests, the Windows leg.

Fixes #650
