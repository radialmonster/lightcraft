Reviewed: 0ded4ddb9bee7cb1fb0154b38b3b9b090c10def1
Verdict: CLEAN

Review of pull request #6885 (issue #3434), FINISH NOW scope: the one commit since the d11 review (f497c527d -> 0ded4ddb9, "choosing a lens profile always adds a History step"), the finding it answers (d11 review finding 1), and the direct callers of the changed lines. Read-only.

Neighbour list (own, before the author's report)
- Callers of lens_choice::ops_for: choose_from (photo.chooseLensProfile from the Optics picker, CLI, control channel, MCP) and tests. Signature unchanged.
- Readers of the new step: settings_by / edited_here (model.rs:861), stored_edited and preserved in the catalogue import, Duplicate, Clear History (develop.rs:2212, keeps a "Cleared History" step for a Person photo, so it stays Person), sidecar writer.
- PushHistory semantics (catalog lib.rs:1253): repeated Import step skipped; from an earlier History step a new step drops the later ones, as any edit does. Undo: all ops are in one Batch.
- Sidecar auto-write (sidecar.rs:1867 op_photos): PushHistory and SetEmbeddedLens don't trigger a write. When the correction is already on and the Lens field already names the profile, no sidecar is rewritten. Nothing the sidecar carries changed (it carries neither the chosen lens nor History), so this loses nothing; not a finding.
- cfg(windows) / macos / wasm32: no type, field or signature changed.

Findings
None.

Root cause
- The d11 finding's cause was in the writer: ops_for tied the History step to a develop field changing, while every reader relies on "a person's change = a History step". The commit removes that cause: the photo and each virtual copy it changes always get the Import step (when History is empty) and a "Lens Profile" step; only the SetDevelop stays conditional on the correction being off.
- I looked for the same fault by another path: correction off (unchanged behaviour, label now "Lens Profile"), copies with their own file or deleted (excluded as before), choice made from an earlier History step, Clear History after the choice, undo. None leaves a person's choice reading as nobody's. No special case was added to settings_by, so the d11 copied-lens fix stays intact.

Regression pass (this commit vs d11)
- Correction off: same ops; step and SetDevelop label "Lens Corrections" -> "Lens Profile". Intended.
- Correction on: now adds History steps (Import when empty, then "Lens Profile" with unchanged settings); the record reads Person; no edit time is set. Intended by the finding.
- History cursor at an earlier step: the choice now truncates later steps when the correction was on, as every edit does. Consistent with any other edit.
- Choosing the same profile again adds another identical step (author's note; harmless).

Nits / notes
- With the correction on and the Lens field already naming the profile, the sidecar is not rewritten (see above). Harmless today since the sidecar doesn't carry the chosen lens; if the lens choice ever goes into the sidecar, PushHistory or SetEmbeddedLens must trigger the write.

Checks run
- cargo fmt --all --check: ok. git diff --check over the commit: ok.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters lens_choice lightroom_catalog history: 252 passed, 0 failed.
- Reverted lens_choice.rs to d11 and ran the new test: fails with "photo 1: a person chose the lens: [] NoOne". Restored.
- rustup update stable -> rustc 1.101.0; cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings: ok.
Not run: catalog suite (no catalog change), full engine suite, ui-egui, desktop app clippy (no change outside engine), wasm check, mcp e2e, Windows/macOS builds.
