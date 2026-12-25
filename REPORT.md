# Report: storytold/lightcraft#650, rebased on #6876

Branch: claude/650-r2 (one commit)
Head: 3cbaef93f06b1fb721f208b38f21eea6d52ad9e2
Base: ee3ec8a06b8e43e049bb3c6b5a711d85705d3422 (upstream/main, includes #6876)

Recheck: no PR for #650 yet; #6876 (issue #6869) is merged and adds files::preview_only_damaged,
preview_only_damage, the "corrupt raw data: " prefix and previewOnlyDamaged in catalog.query.

## What changed against claude/650-sample-link (92ede39ac)
- Dropped this branch's own damaged-kind read-back (the list of RawError/TiffError messages) and the
  craft-tiff dev-dependency-to-dependency move. files::preview_only_cause is now: licensed codec ->
  Licensed, else preview_only_damaged(reason) -> Damaged, else Variant. So "damaged" means exactly
  what #6876 decides (RawError::Corrupt and a truncated TIFF), and the link is offered exactly when the
  notice uses the "can't decode this variant yet" wording.
- One list of licensed codecs: engine LICENSED_CODECS. The UI's preview_only_explanation no longer has
  its own prefix check; it matches on preview_only_cause.
- Exhaustive matches, no catch-all: raw_sample_wanted and preview_only_explanation both match every
  PreviewOnlyCause arm, so a new cause is a compile error at both.
- One guidance text: RAW_SAMPLE_GUIDANCE is used by catalog.query and by the notice
  (tr(RAW_SAMPLE_GUIDANCE)); the translation-gaps report lists it from its label table (as it already
  does for other engine constants), so the duplicated tr literal is gone.
- docs/mcp.md says previewOnlySample is never given with previewOnlyDamaged. What's New entry kept.

Behaviour difference from the reviewed branch: RawError::Limit and TIFF errors other than Truncated
were "damaged" there; after #6876 they are explained as an undecodable variant, so they now get the
sample link too, matching the notice text.

## Tests
- engine files::tests::a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand (reworked):
  Unsupported/Limit/MissingTag/CR3 read back as Variant; Corrupt and Truncated are preview_only_damaged,
  Damaged and never wanted; licensed and offline cases.
- engine files::tests::catalog_query_offers_no_sample_link_for_a_damaged_raw (new): previewOnlySample
  present for a variant, null (with previewOnlyDamaged true) for a damaged raw.
- engine unsupported_raw_imports_as_preview_only_and_survives_reopen: checks previewOnlySample.
- ui-egui headless::tests::preview_only_notice_offers_a_sample_link_only_where_a_sample_helps: link by
  Tab (Role::Link, named by its label), Enter opens the URL via open_url; no link for a licensed codec
  or a damaged raw ("corrupt raw data: bad strip").
- Reverted run: with raw_sample_wanted letting Damaged through, all three of the engine classifier,
  catalog.query and headless tests failed; restored, all pass.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean. --all-targets: only the known
  drop_non_drop errors in unrelated test files that fail on main too; none in changed files.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4110 passed, 0 failed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered to preview_only, damaged, translation_gaps,
  i18n::tests: 60 passed.
- cargo xtask layers, roots, assets, parity, wasm: OK (wasm warnings are all in unchanged files).

## Not run
- cargo xtask ci / ci --quick, full ui-egui suite (OOM here), mcp/cli e2e, Windows leg, app screenshot.

## Follow-ups
- Persist the preview-only cause on Photo instead of reading it back from the reason text
  (crates/engine/src/files/probe.rs preview_reason); the licensed codec is still matched by prefix
  because craft-raw's flag is pub(crate).
- photo.inspect (crates/engine/src/cmd/query.rs) gives preview_only without previewOnlySample.

## Draft PR
Title: Preview-only notice: say how to submit a sample raw

Body:
A raw LightCraft can't decode is shown from its embedded preview, and the notice explained why but not
what to do next. The Edit and Info notices now say how to submit a sample file at raw.pixls.us, warn
that the site publishes every file under CC0 (so only send your own test shots you don't mind sharing),
and link there. The link works by keyboard and is exposed as a link named by its label.

The link appears only for a raw variant the decoder doesn't handle yet whose original isn't offline. A
damaged file (as `files::preview_only_damaged` decides it) and a codec refused for licensing get none.
The licensed codecs are one list in the engine, which the notice's explanation now also uses, and the
guidance is one text shared by the notice and automation.

`catalog.query` gives the same answer as `previewOnlySample: {url, guidance}`, or `null`.

Tests: the classifier, `catalog.query` for a variant and a damaged raw, and the notice's link by
keyboard, absent for a licensed codec and a damaged raw. They fail when a damaged raw is let through.

Checks: fmt; clippy -D warnings for the engine (all targets) and ui-egui (lib); engine lib tests;
targeted ui-egui tests; xtask layers, roots, assets, parity and wasm. Not run: the full ui-egui suite,
e2e tests, the Windows leg. ui-egui clippy with --all-targets already fails on main in unrelated test
files.

Fixes #650
