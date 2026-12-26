Review: claude/650-r3 (cdffbb64f, one commit on cc863a3bb), Fixes #650
Compared with claude/650-r2 (3cbaef93f on ee3ec8a06).

Verdict: CLEAN

What changed since r2: a fourth cause, Unreadable (limit, invalid structure, missing tag, not-TIFF, any CR3 failure that
is not Unsupported), gets the variant explanation but no sample link; legacy reason prefixes are listed so reasons
stored by older versions behave the same; preview_reason now rewrites several stored reason texts; guidance says the
site publishes metadata too. Tests, docs and commit text follow.

Findings: none.

Checked:
- Sample asked only where it helps: only Unsupported (non-licensed, not offline) reads as Variant. No craft-libs raw/tiff
  Unsupported message starts with an UNREADABLE prefix, so no real variant is misread as unreadable.
- Older stored reasons: every text main wrote for a non-Unsupported error ("limit exceeded:", "resource limit
  exceeded:", "invalid TIFF structure:", "missing required tag", "not a TIFF stream", "data truncated at offset",
  "corrupt raw data:", "CR3 ..." variants) maps to Unreadable or Damaged; old Unsupported texts stay Variant.
- Reworded reasons: nothing reads the old texts (grep of crates, apps, docs). previewOnlyDamaged is unchanged
  (non-CR3 Corrupt/Truncated still carry DAMAGED_PREFIX; CR3 still excluded). Recheck after an update rewrites a stale
  reason and stamp as before; file_changed ignores wording, so lens stamps don't churn. Reasons are shown as data in
  "Decoder: {reason}", not translation keys; the new guidance key is in app_messages.

Nits:
1. crates/engine/src/files/probe.rs:431-445: the preview_reason rewrite is not needed for the sample decision. With main's
   preview_reason body restored, both new engine tests still pass, because UNREADABLE_PREFIXES already lists the legacy
   texts. All the rewrite does is change stored/displayed wording: MissingTag and NotTiff gain "invalid TIFF structure: ",
   TiffError::Limit becomes "limit exceeded:", and CR3 Truncated/NotRaw become "CR3 corrupt raw data: ...". No test
   guards it, and the commit message ("classifies every decoder error kind while it is typed") overstates it. Fix: drop
   the rewrite (smaller diff), or keep it and describe it as wording only.
2. Design choice to keep in mind: a size Limit or MissingTag from a new, larger or differently laid-out body could be a
   case where a sample does help. The PR treats them as damage. That is defensible, but the PR body could say so.

Draft PR text: matches the diff. "Tests ... fail without the change" holds for the r3 delta (see revert checks), except
nit 1.

Out of scope: none.

Checks run (RUST_TEST_THREADS=2, CARGO_TARGET_DIR separate):
- cargo fmt --all --check: ok
- clippy -D warnings: lightcraft-engine --all-targets ok; lightcraft-ui-egui --lib ok
- engine lib tests filtered to sample (27), preview_only (9), probe (33), recheck (50), decode_failures (1): all pass
- ui-egui lib tests filtered to preview_only: 6 pass
- Revert 1 (Unreadable branch disabled in preview_only_cause): a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand
  and catalog_query_offers_no_sample_link_for_a_damaged_raw fail; ui-egui
  preview_only_notice_offers_a_sample_link_only_where_a_sample_helps fails ("no sample link: limit exceeded: ...").
- Revert 2 (preview_reason body restored to main): both engine tests still pass (nit 1).
Not run: full engine and ui-egui suites, i18n tests, xtask layers/assets/parity/wasm, e2e, Windows.
