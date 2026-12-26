# PR #6961 round c2

Branch claude/6961-c2, head 76fe25d92, base 753c61364 (claude/6961-c1; one commit on it, not rebased).

## Root cause
c1 folded two questions into one answer. Is the raw eligible for a sample (an unsupported variant)? Is its original known to be there? catalog.query gave previewOnlySample only when both were yes. A synchronous session (headless MCP, CLI) never knows availability during a query (Availability::known is None there), so it gave null for every file-backed raw, forever. An agent also could not tell "no sample would help" from "not checked".

## What changed
- probe.rs: raw_sample_wanted(reason) is eligibility only (the unused `online` flag is gone). New raw_sample_original_found(source, availability) -> Option<bool>: known(path) for a file, Some(true) for a demo photo. raw_sample_offered = wanted && found == Some(true), still used by the panel notice, which is unchanged.
- query.rs: an eligible row gets previewOnlySample = {url, guidance, originalFound}, where originalFound is true, false or null (not known). Ineligible rows get null and are never asked about. No query waits on a file system.
- Nits: widgets.rs doc now points to raw_sample_offered; docs/mcp.md describes originalFound and tells agents to check the file before submitting. What's New is still right (it describes the app's link).

## Tests
- files::tests::catalog_query_says_apart_whether_a_sample_helps_and_the_original_was_found (renamed from c1's test, same shape): the eligible row always has the sample and the damaged row never does. originalFound is null in a synchronous session with no probe call, null while the first background check hangs, true once found, false when missing, true when back. Probes only the eligible path, never on the query thread.
- unsupported_raw_imports_as_preview_only_and_survives_reopen: a real imported file-backed CR3 now gets the sample through a query, with originalFound null.
- catalog_query_offers_no_sample_link_for_a_damaged_raw: a demo row gives originalFound true.
- a_sample_is_asked_for_only_for_an_unsupported_variant: follows the one-argument raw_sample_wanted.
- Revert check (I ran it): with c1's query.rs restored, the first three fail (tests.rs:2513, 2183, 2459).
- The ui-egui notice test preview_only_sample_link_waits_for_a_known_online_original is untouched. Its code path (raw_sample_offered) behaves as before.

## Checks
Ran and passed: cargo fmt (engine, ui-egui); clippy -D warnings -p lightcraft-engine --all-targets; engine lib tests filtered to files::, availability and query at RUST_TEST_THREADS=2 (267 passed, 1 ignored).
Not run: clippy for ui-egui (this round changes only a doc comment there); the ui-egui headless tests; the wasm check; xtask layers, assets and parity; e2e; cargo xtask ci.

## Follow-ups
None new. The ui-egui test-file clippy errors noted in round c1 remain, if CI's toolchain is the same.

## Thread replies
PRRT_kwDOU1ac_M7JAnJf: Fixed. catalog.query never checks a file: it reads Availability::known, which answers from the app's background cache and checks nothing in a headless or CLI session. Eligibility comes first, so ineligible rows are never asked about. Eligibility and availability are now separate fields. An eligible row gets previewOnlySample {url, guidance, originalFound}, and originalFound is true, false, or null while unknown, so unknown never reads as online. A test holds the first probe and checks that the page returns with originalFound null, then covers missing (false) and reconnect (true).
PRRT_kwDOU1ac_M7JDhGp: Fixed. The notice shows its link only for an eligible raw whose original the background checks have found (raw_sample_offered: eligibility, then Some(true)). Unknown or missing gives no link. A headless test covers a blocked first probe, a missing result and a reconnect, and checks that no probe ran on the UI thread.

## PR body: changes
Full new body (whoever updates the PR should list only the checks run on the final head):

A raw LightCraft can't decode is shown from its embedded preview, and the notice explained why but not what to do
next. The Edit and Info notices now say how to submit a sample file at raw.pixls.us, warn that the site publishes
every file, with its metadata, under CC0 (so only send your own test shots you don't mind sharing), and link there.
The link works by keyboard and is exposed as a link named by its label.

A sample is asked for only when the decoder reports a raw variant it doesn't handle yet (CR3 included). It is not
asked for when the file is most likely damaged or exceeds a size limit (corrupt data, truncated, invalid structure,
missing tag, any other CR3 failure), or for a codec refused for licensing. Each decoder error kind is classified
where it is still typed. Reasons stored by earlier versions that show damage or a limit don't start asking either.

The notice shows the link only once the original has been found. Whether the original is there is never checked
on the UI thread or during a query. The app answers from its background file checks.

`catalog.query` gives `previewOnlySample: {url, guidance, originalFound}` for an eligible raw, or `null`.
`originalFound` is `true`, `false`, or `null` when not known: a headless session checks no file during a query,
and in the app the first check may not have finished.

Tests: the classifier for every error kind and older stored reasons; `catalog.query` for a variant, a damaged and
an over-limit raw, an imported file-backed raw in a headless session, and a file-backed raw whose first check
hangs, is missing and comes back; the notice's link by keyboard, absent for a licensed codec, a damaged, an
over-limit and a corrupt CR3 file, and absent until a hanging first check finds the original. They fail without
the change.

Checks on the latest head: fmt; clippy -D warnings for the engine (all targets); engine lib tests for files,
availability and query. Not run on the latest head: clippy for ui-egui, the ui-egui tests, wasm, xtask layers,
assets and parity, e2e tests, the Windows leg.

Fixes #650
