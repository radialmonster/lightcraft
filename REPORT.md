# Report: storytold/lightcraft#650 (sample-file guidance on the preview-only notice)

Branch: claude/650-sample-link
Head: 92ede39ac189d0e9309547c2c078d861f66056d9
Base: 376b661762951def5a56f2d4f2ea14822c83e4d0 (upstream/main)

Recheck: no open or merged PR covers this (searched PRs for "pixls" and "650"; the October claim has no PR).
No commits on main in the area since.

## Root cause
The preview-only notice (crates/ui-egui/src/widgets.rs, preview_only_notice / preview_only_explanation)
explained the problem and offered Reload from Disk, but gave no way forward for a variant the decoder
doesn't handle yet. catalog.query reported only the reason string.

Deeper look: main has no persisted structured cause. The decoder's structured error (RawError::Unsupported
vs Corrupt / Limit / Tiff(..)) exists only during the probe; engine files/probe.rs preview_reason turns it
into the string stored in Photo::preview_only. The licensed-codec case (High Efficiency NEF) is not
structured anywhere: craft-raw reports it as RawError::Unsupported with a pub(crate) message, and the UI
already recognises it by the reason's prefix.

## What changed
- Engine (crates/engine/src/files/probe.rs): PreviewOnlyCause {Variant, Licensed, Damaged},
  preview_only_cause(reason), raw_sample_wanted(reason, offline), RAW_SAMPLE_URL, RAW_SAMPLE_GUIDANCE.
  Smallest sound way, chosen and stated: rather than add a catalog field (47 places copy preview_only),
  the classifier sits beside preview_reason and reads the kind back from the fixed start each error kind's
  own message gives the stored reason. Those starts are built from RawError / TiffError values
  themselves, not typed-in text, so a wording change in craft-raw/craft-tiff follows. CR3 failures stay
  "variant", as preview_reason already treats them. The licensed codec is a one-entry prefix list (the
  same prefix the UI already matched). craft-tiff moved from dev-dependency to dependency of the engine.
- UI: preview_only_notice takes `sample` and returns PreviewOnlyClicks {reload, sample}. When a sample
  helps it shows the guidance (CC0 warning: only your own test shots you don't mind sharing) and an egui
  link "Submit a sample at raw.pixls.us" (link:rawSample:{edit,info}; Role::Link, name = visible label,
  keyboard focusable, Enter opens). New panels::edit::preview_only_panel_notice is shared by Edit and Info;
  it hides the link when the original is offline (thumb::offline_original) and opens through
  links::open (the host's open_url), toasting an error.
- catalog.query: each photo gets previewOnlySample {url, guidance}, or null (same rule incl. offline).
- Docs: docs/mcp.md (previewOnlySample), docs/whats-new.md Unreleased entry.

## Tests
- engine files::tests::a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand: round-trips every
  RawError/TiffError kind through preview_reason into the classifier; licensed and offline cases.
- engine files::tests::unsupported_raw_imports_as_preview_only_and_survives_reopen: extended to check
  catalog.query's previewOnlySample.
- ui-egui headless::tests::preview_only_notice_offers_a_sample_link_only_where_a_sample_helps: link shown
  in Info, reached by Tab with accesskit Role::Link and its label, Enter opens RAW_SAMPLE_URL via the
  host's open_url; a licensed-codec reason shows the notice without the link.
- Reverted run: with the UI forced to sample=false, query forced to null and the classifier forced to
  "Variant", all three tests failed (engine 2 failed, UI 1 failed); restored, all pass.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: pass.
- cargo clippy -p lightcraft-ui-egui --all-targets -D warnings: FAILS on main already (dropping_non_drop
  closures in icon_button_tests.rs, tests_text_button.rs, point_color_controls_tests.rs and others, 21
  errors with this 1.98 toolchain); none in files this change touches.
- cargo test -p lightcraft-engine --lib: 4047 passed, 0 failed.
- cargo test -p lightcraft-ui-egui --lib -- preview_only: 6 passed (full ui-egui suite not run: OOM here).
- cargo xtask layers, roots, assets, parity, wasm: all OK (wasm needed `rustup target add`).

## Not run
- cargo xtask ci --quick / full ci; full ui-egui test suite; mcp/cli e2e tests; Windows leg.
- No app screenshot taken; the headless test checked the accessibility tree and keyboard path instead.

## Notes / deviations
- Commit trailers use this session's actual model and session link instead of the ones written in
  FIX.md, which named another model and session.
- The guidance sentence exists twice: RAW_SAMPLE_GUIDANCE (automation) and a tr("…") literal in
  widgets.rs, because the translation-gap scanner only finds literal tr() arguments. Comments link them.

## Follow-ups
- crates/ui-egui/src/widgets.rs:387 preview_only_explanation says "can't decode this raw variant yet" also
  for a damaged file (RawError::Corrupt / Tiff errors are stored as preview-only too): a truncated NEF
  shows "variant" wording. preview_only_cause can now tell them apart.
- Persist the decoder's error kind (or a licensed flag from craft-raw) on Photo so the cause need not be
  read back from the reason; craft-raw's HIGH_EFFICIENCY constant is pub(crate) today.
- Issue comments suggest also linking the camera's own raw.pixls.us page and a general "help improve
  support" entry for files that decode but look wrong; not done here.
- ui-egui clippy --all-targets fails on main (drop of closures in widget tests), see above.

## Draft PR
Title: Preview-only notice: say how to submit a sample raw

Body:
A raw LightCraft can't decode is imported as preview only, with the decoder's reason, but the notice
didn't say what to do next. The Edit and Info notices now explain how to submit a sample file at
raw.pixls.us, warn that the site publishes every file under CC0 (so only your own test shots you don't
mind sharing), and link there. The link works by keyboard and is exposed as a link named by its label.

The link appears only where a sample can help: a raw variant the decoder doesn't handle yet, whose
original isn't offline. A damaged or oversized file, and a codec refused for licensing, get none.

The catalog stores only the decoder's reason, not its error kind, so `files::preview_only_cause` reads the
kind back from the fixed start each decoder error message gives the stored reason, built from the error
types themselves rather than typed-in text. The licensed codec stays a one-entry prefix list, as the UI
already matched it. Persisting the kind on the photo would be sounder but touches every place that copies
`preview_only`; I left that as a follow-up.

`catalog.query` reports the same guidance as `previewOnlySample: {url, guidance}`, or `null`.

Checks: fmt; clippy -D warnings for the engine (all targets) and ui-egui (lib); engine lib tests (4047
passed); ui-egui preview-only tests; xtask layers, roots, assets, parity and wasm. The new tests fail
with the change reverted. Not run: the full ui-egui suite, e2e tests, the Windows leg. ui-egui clippy
with --all-targets already fails on main in unrelated test files.

Fixes #650
