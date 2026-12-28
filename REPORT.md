# Report: issue-7189 (slot A, FIX)

Branch claude/7189-d1, head 20ea00654, base upstream/main bc6d81685. One commit. Result: Part of #7189 (the promotion_upgrade part); the sidecar paths are left, see "What is left".

Could not read the issue or its comments: this session has no GitHub API access to storytold/lightcraft (403), and the open-PR check was limited to `git ls-remote upstream` (no branch names 7189) and upstream/main history (no fix). Worked from the claims in BRIEFS.md, each checked below by test.

## Claims checked
- Claim 1 (current Smart Preview from the embedded preview stops fitting after Reload / Recheck): confirmed by the new test against main: photo.reload promotes, no sensor Smart Preview is built, status false offline. Relink (photo.relink) has the same gap; it goes through the same function. photo.readMetadataFromFile: not tested here (see What is left); by reading the code it promotes with every target "not held" (sidecar.rs `sidecar_op_reloading`, `targets = ... (p.id, false)`), so the claim holds by inspection.
- Claim 2 (promotion_upgrade ignores the preview identity of a non-ORF): confirmed, previews.rs:1870 on main built `old` only for ORF.
- Claim 3 (sidecar read never runs promotion_upgrade): confirmed by grep; its only callers are cmd/reload.rs (Reload, recheck) and cmd/missing.rs (Relink).

## Root cause
Symptom: after a promotion, an offline photo whose Smart Preview was made from the embedded preview has none that fits.
Why: the promoted photo's Smart Preview name includes its interpretation (smart.rs `file_name`, `raw-proxy-v1` + develops_raw), so the preview file no longer matches.
Why no replacement: promotion_upgrade decides `needs_replacement` from (a) files at the sensor identity's current name, (b) the photo's own identities only when it is an ORF, (c) else only a legacy content-only file without facts (`has_legacy_sensor_proxy`). A current preview-interpretation file of a non-ORF raw is in none of them.
Decision in code: the "what may stop fitting" set was a per-format special case (ORF = the only format that used to be preview-only). Since any raw this version could not decode can be preview-only, the special case is the cause.
Other symptoms of the same cause: the same miss for a legacy content-only file that already had preview facts (not "sensor legacy"), and for a facts-less file at the new content's legacy name. All three are covered by the one rule now.
Deeper: the sidecar paths promote without asking promotion_upgrade at all (a second, missing owner of the promotion decision). Not fixed here, see below.

Fix (one rule, code removed): needs_replacement = no usable sensor Smart Preview AND any file exists at the sensor identity's names or at the photo's own present names. The ORF special case, `PreviewPath::has_legacy_sensor_proxy` and `PreviewPath::current_candidates` are removed (no other users). The photo's own names are also added to the write fence for every raw, not only ORF.

## Neighbour list
- Reload (photo.reload, app reload worker ui-egui/src/reload.rs:71 via upgrade_job): changed (same function), tested.
- Recheck preview-only (library.recheckPreviewOnly, recheck.rs:99): changed, tested.
- Relink (photo.relink, missing.rs:249): changed, tested.
- convert.rs:1382 (upgrade_job for conversion reloads): changed by the same rule, covered by existing tests.
- ORF: unchanged in behaviour (it already used the photo's identities); orf_adoption tests pass.
- Disconnected chosen folder (custom dir unreadable): not affected, kept deliberately; existing test a_disconnected_smart_previews_folder_does_not_hold_a_dng... decides a non-ORF is promoted there. Follow-up below.
- Read Metadata from File, folder read, Synchronize Folder: not affected by this change; still promote without a replacement (What is left).
- Opening refresh / Build Smart Previews / Discard / Undo-retention (retained_for_undo, file_path): not affected, they don't use the removed functions; old files are never deleted by the promotion (tests check the bytes stay).
- wasm: promotion_upgrade and the removed functions are cfg(not wasm32); wasm check shows the same 18 warnings as main, none in changed files.
- cfg(windows)/macos search: grep for promotion_upgrade, has_legacy_sensor_proxy, current_candidates over the whole repo: no other uses. Signatures unchanged.
- Failure / cancel: unchanged path; a failed or cancelled build returns Err, the photo is held preview-only (tested with a failing loader).

## Tests
- New: smart_interpretation::promotion_replaces_a_current_preview_smart_preview_on_reload_recheck_and_relink. For Reload, Recheck and Relink, with a current preview Smart Preview (facts, preview interpretation) and with an old one without facts: a failing sensor read keeps the photo preview-only with its Smart Preview as it was; then the promotion builds a sensor Smart Preview that loads offline with raw facts; the old file stays byte-identical.
  Fails without the fix (reverted previews.rs + smart.rs): panics at the first command, photo.reload, "promoted without a fitting Smart Preview".
- Half-right versions tried: (1) add the photo's identities but keep the old sensor-legacy check: passes my test but a_held_back_promotion_still_takes_the_files_other_facts... fails (changed content: the facts-less file is at the new content's name); hence path.any_file_exists(). (2) The first attempt kept only current_candidates + old: same failure. (3) Only the current-identity case: the facts-less iteration of the new test still covers legacy.
- Changed existing test: relink_ignores_wrong_destination_pixels_and_preserves_undo_files asserted `!x.status()` right after a promoting Relink, i.e. the bug's behaviour. It now asserts the Smart Preview fits after Relink; the next checks (explicit Build, the file holds sensor facts, undo/redo) are unchanged.
- Inputs that now differ from main: a preview-only non-ORF raw with any unusable file at its present names (preview facts, any legacy) now gets a sensor build before promotion (and is held if that fails); before it was promoted without one. Nothing else.

## Checks
- Ran: cargo fmt; cargo +stable clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.101.0 (clean); cargo test -p lightcraft-engine --lib at RUST_TEST_THREADS=2: 4493 passed, 0 failed; cargo check -p lightcraft-engine --target wasm32-unknown-unknown (ok).
- Not run: cargo xtask ci, ui-egui and desktop app clippy/tests (not touched; no public API changed), e2e tests, layers/assets/parity.

## What is left (why Part of)
Read Metadata from File (cmd/xmp.rs read_plan/read_files/read_apply, also the app's worker), the folder read (cmd/folder_metadata.rs read_sidecar: paced worker fetch_on_worker AND a non-paced path that reads on the session's thread) and Synchronize Folder (sync.rs apply_sidecars, its reloads from its own worker) all build ops through sidecar.rs sidecar_op_reloading, which passes every target as not held. To use the same rule each of the three pipelines needs: prepare promotion_upgrade jobs on the session thread (it captures references only), run them on its worker after its probe, carry a held set into sidecar_op_reloading (a new parameter replacing the hard-coded false) and report the held reason as a warning. Three separate worker pipelines plus the non-paced folder read, which has no worker to run a build on (it would need one, or to hold the promotion); judged too large to do cleanly in this round.

## Follow-ups (New issues)
- Disconnected chosen Smart Previews folder: a non-ORF raw is still promoted without a replacement (previews.rs:1853), so a current preview Smart Preview there stops fitting when the drive returns. Steps: preview-only DNG with a Smart Preview in a chosen folder, disconnect, Reload. Expected: held like an ORF. Main has it too. Existing test decides the opposite, so it needs a decision.

## Body
Title: Smart Previews: a promotion builds the sensor Smart Preview before dropping the preview one

When a raw this version could not decode is preview-only and has a Smart Preview made from its embedded preview, Reload, Recheck Preview-Only Photos and Relink now build the sensor Smart Preview before promoting the photo. Before, only ORF photos got this: another raw was promoted and lost its fitting Smart Preview, so its offline edit had nothing to show.

The check is now one rule for every raw: when the photo has no usable sensor Smart Preview and any file sits at its present names or at the sensor name, a verified replacement is built first. If that build fails or is stopped, the photo stays preview-only with its Smart Preview as it was, and the reason is shown as a warning. The old file is kept for Undo.

Read Metadata from File, the folder read and Synchronize Folder still promote without this check; they need the replacement built on their own workers and are left for a follow-up.

Tests: a new test covers Reload, Recheck and Relink with a current and an old Smart Preview, and a failed build that leaves the photo unchanged. One existing Relink test expected no fitting Smart Preview right after the promotion and now expects one.

Part of #7189
