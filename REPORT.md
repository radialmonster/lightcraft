# docs-6979-6996-7001 (c2)

## PR 6979: claude/6979-c2
Head 59b5a57d9, a merge commit of upstream/main (ed55d2f8db8de307cd97dbfdbf71604045f237b2) into the PR head b2c94e96f. The only conflict was docs/whats-new.md (Unreleased): both entries kept, the PR's catalog-crop entry first, then main's two camera-import entries; crates/engine/src/lightroom_catalog.rs auto-merged.
Checks on the merged tree: cargo fmt --all --check ok; cargo clippy -p lightcraft-engine --all-targets -D warnings ok; cargo test -p lightcraft-engine --lib: 4169 passed, 0 failed, 12 ignored. Not run: the full ci, other crates' tests, wasm, Windows/macOS legs.
Reply PRRT_kwDOU1ac_M7JE1tc: Merged main into the branch as a merge commit and kept both Unreleased entries (the catalog-crop one and main's camera-import ones). On the merged tree fmt, engine clippy and all engine lib tests (4169) pass; CI will verify the platform legs.

## PR 6996: claude/6996-c2
Head c13e1213b, one commit on db272d4e1 (docs and doc comments only). The code decides it like this: the chromaticity sigma is max(1, 0.004 x px_per_long), and px_per_long is output width / crop width x the oriented frame's long edge (geometry::px_per_long), i.e. the uncropped frame's long edge at the render's scale. The weighting is on when blur::radii_for(sigma/8) has a radius above 0, which starts at a luminance sigma of about 0.58 px, so a scale of about 1 155 px. docs/process-versions.md now says the cutoff is on the uncropped frame at the render's scale, the same as the output size only for an uncropped render, with the reviewer's crop example; the two local.rs doc comments (chroma_weighted, chroma_luma_sigma) say the same.
Checks: fmt ok; cargo clippy -p lightcraft-pipeline --lib -D warnings ok. No tests: no code changed.
Reply PRRT_kwDOU1ac_M7JE1t3: Right: the sigma follows output pixels per unit of the uncropped frame's long edge, not the crop's size. The note now puts the cutoff on the uncropped frame at the render's scale (about 1 160 px), says that equals the output size only uncropped, and gives your 800 px half-width crop (scale 1 600, weighted). Code comments match.

## PR 7001: claude/7001-c2
Head 1b663b0cd, one commit on 7ed7c6580. docs/control-protocol.md: the app.exportPrevious reply follows the folder check (at once without a folder or in a headless host) and carries what app.export returns: a foreground export's {files}, or for a background export (settings from the Export dialog) only its acceptance, {background: true, total} plus warning, with queued when another export runs or waits (export_task.rs:92); the export then reports through ui.inspect -> export, and export.last is the most recent export to finish, not necessarily this one. What's New entry says the same and no longer implies export.last holds this request's files. The code comment above the reply in menus/run.rs no longer says the answer waits for the export.
Checks: fmt ok. Not run: ui-egui build or tests (comment and docs only).
Reply PRRT_kwDOU1ac_M7JE1tm: Fixed in the protocol doc and release note: the reply follows the folder check and carries either the foreground result or a background export's acceptance ({background, total}, with queued when another export runs or waits), before files exist. Both now say export.last is the most recent export to finish and can't be tied to one request.

## PR body changes
None needed for 6979 or 6996. 7001: if the body says the reply waits for the export or that export.last lists this export's files, change it to: "The reply follows the folder check: a foreground export's files, the Export dialog, the error, or a background export's acceptance ({background: true, total}, with queued when it waits); follow a background export in ui.inspect -> export."

## Follow-ups
None found.
