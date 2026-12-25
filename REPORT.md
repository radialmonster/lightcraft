Review of claude/650-r2 (3cbaef93f, one commit on ee3ec8a06) for "Fixes #650"

Verdict: NOT CLEAN (one moderate finding; the rest is sound)

Findings
1. The sample link is offered for decoder failures that mostly mean a damaged or over-limit file.
   crates/engine/src/files/probe.rs:410 (preview_reason, `e => Ok(e.to_string())`) stores RawError::Limit and
   TiffError::Invalid / Limit / MissingTag reasons with no damaged prefix, so preview_only_cause (probe.rs:379)
   calls them Variant and raw_sample_wanted offers the link. The new test pins this
   (crates/engine/src/files/tests.rs:2392 asserts Limit("too big") and MissingTag(273) want a sample).
   Scenario: a CR2 copied off a card that broke mid-write fails with "limit exceeded: lossless JPEG frame larger
   than expected" or "CR2 row index overflow", or a DNG fails with "invalid TIFF structure: ...". The notice
   says "can't decode this raw variant yet" and asks the user to publish the file under CC0, which helps no
   one and asks for a needless public upload of a personal photo. CR3 "corrupt raw data: ..." also gets the
   link (deliberate, documented, but the reason text itself says corrupt).
   Root-cause fix: classify in preview_reason, the one place that sees the typed error: give RawError::Limit
   and TiffError::Invalid/Limit the damaged prefix (or a third "no sample" cause), and flip the test to assert
   relations (damaged/limit never wanted). The PR text's "A damaged file ... gets none" is only true for
   what preview_only_damaged recognises; it says so, but the guarantee is narrower than a reader assumes.

Nits
- Honesty of the upload text (probe.rs:371): it says the site publishes every file under CC0, which is right,
  but not that the file's metadata goes with it (GPS location, camera serial number, owner name). Suggest
  "...publishes every file, with its metadata, under CC0". It is clear that LightCraft itself sends nothing.
- previewOnlySample is on catalog.query only (crates/engine/src/cmd/query.rs:45); photo.inspect and the MCP
  resources don't carry it. Fine for the issue, worth a line in docs/mcp.md saying where it appears (it does).
- Commit message lacks the Claude-Session trailer.

Checked and fine
- Licensed list: LICENSED_CODECS "Nikon High Efficiency NEF (" matches the decoder's string (craft-libs
  nef.rs:43); explanation and automation share it. No new vendor names in new prose (only moved code).
- Offline: engine uses media.availability.is_offline, the UI thumb::offline_original, same predicate.
- Keyboard / screen reader: egui link, Tab reaches it, exposed as Role::Link named by its label, Enter opens
  the URL; tested. Widget ids link:rawSample:{edit,info} registered for automation. Guidance string is in
  app_messages for translation; English only.
- Opening goes through links::open (error toast when no opener, e.g. headless).
- No CRLF, no scratch files, no unrelated changes. Draft PR text matches the diff.

Out of scope
- Licensed-codec explanation names the codec differently from the decoder (crates/ui-egui/src/widgets.rs:392
  on main vs craft-libs nef.rs:43); pre-existing.

Checks run
- cargo fmt --check: pass. CRLF scan: none.
- clippy -D warnings: lightcraft-engine --all-targets pass; lightcraft-ui-egui --lib pass.
- engine lib tests (RUST_TEST_THREADS=2): a_sample_is_asked..., catalog_query_offers_no_sample...,
  unsupported_raw_imports_as_preview_only..., decode_failures_of_recognised...: 4 pass.
- ui-egui lib tests filtered "preview_only" (RUST_TEST_THREADS=2): 6 pass.
- Revert check (raw_sample_wanted lets Damaged through): both engine tests and
  preview_only_notice_offers_a_sample_link_only_where_a_sample_helps fail. Confirmed.
- Merge with current upstream main (1d6054452, 52 commits ahead of base): conflicts only in docs/whats-new.md
  (both add an Unreleased entry); trivial, not a finding.
Not run: full ui-egui suite, e2e, wasm check, xtask layers/assets/parity, Windows/macOS.
