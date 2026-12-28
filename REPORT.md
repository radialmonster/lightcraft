Reviewed: e107e251588ea53abd4f8ab3f356bf949c0113be
Verdict: NOT CLEAN

Scope: the last commit e107e2515 (on top of b698a83c4, reviewed before), against threads 5076848136 (Relink identity),
5076848148 (stop after decode), 5076848161 (folder check before apply) and the 2026-12-28 bot review.

Neighbour list (mine): desktop Reload (ui-egui/src/reload.rs -> upgrade_job), photo.reload command (convert.rs:1382,
CLI/MCP/control), Recheck Preview-Only and the opening recheck (recheck.rs:99 probe_job -> recheck_upgrades),
Relink (missing.rs:250 -> promotion_needs_replacement -> PromotionCheck::plan), reload::apply callers without a
promotion step (promotion None: unchanged), virtual copies (include_same_file_copies), folder retire points
(smart location change, library switch/close, finish_headless_previews), Undo, hashless header-probed photos
(headers-only Add, catalog migration). Missing from the author's list: hashless photos (finding 1).

Findings
1. Regression from this commit: a hashless preview-only raw loses its offline Smart Preview on promotion.
   crates/engine/src/cmd/previews.rs:1891-1895 (PromotionCheck::plan). The "old" identity is now built with the
   probed content hash. A photo with no content hash (added headers-only, e.g. a migrated catalog) keeps its
   Smart Preview under the path-based key (content_key "file:path:size"); the probe has a hash, so the plan no
   longer sees that file, needs_replacement is false, and Reload/Recheck promote without building the sensor one.
   Steps: migrate/add a raw headers-only from a camera this build shows only from its embedded preview, build its
   Smart Preview, then Reload (or the recheck after an update that decodes it). Result: promoted, no usable Smart
   Preview offline. b698a83c4 built the replacement. Probe (written and run here): hashless photo + current
   preview-interpretation proxy, photo.reload -> develops_raw=true, status offline=false at e107e2515; with only
   the 3-line identity change reverted -> status offline=true. (Main lacks the replacement anyway, so not worse than
   main, but it undoes this PR's own guarantee.)
   Cause: plan guesses the post-commit identity instead of the content the photo has; the guess is wrong when the
   content is the same but unhashed. Fix: keep the photo's own identity in "old" when the probed content is the
   photo's (relink false and photo.content_hash is None or equal to info.content_hash), and use the probed identity
   only when the content differs (Relink to other content, thread 5076848136). Add the hashless case to
   promotion_replaces_a_current_preview_smart_preview_on_reload_and_recheck.

Root cause
Threads 1 and 3 are fixed at the cause: read_ops now promotes only on positive evidence (Promotion: folder epoch +
cleared ids) instead of on the absence of a recorded failure, which covers copies made after dispatch, a retired
folder and a stop after the decode at one place. Thread 2 is fixed by changing which identity the hold question is
asked about, but the new identity is a guess that diverges from the photo's real key for hashless photos (finding
1); the cause is that "same content" must be judged by content, not by substituting the probed hash.

Checked, no finding: normal Reload, folder never changed: every preview-only target at dispatch gets a job
(PromotionCheck::new is Some whenever smart_dir is Some), Ok(None)/Ok(()) clears it, so all promote as before;
photo without a Smart Preview: plan Some, needs_replacement false, cleared; ORF on Reload: Ok(None), cleared, as
before; several photos of one file: copies at dispatch are in file_upgrades, each cleared; folder changed then a
second Reload: new epoch captured, promotes; smart_dir None: hold_unchecked returns early; Undo during the read
makes a photo preview-only again: held once with a warning, next Reload promotes (intended); Relink: promotion None,
unaffected by hold_unchecked; stop after decode returns Err before the lock, nothing written. Epoch advances only on
location change and library switch/close, so ordinary work never holds. Reply texts 1-3 match the code; reply 2's
"the identity the photo has after the commit" is not true for hashless photos (finding 1).
Known finding 4 (held photo with a current stamp waits for a manual Reload): the person still has visible ways on,
Reload and Recheck Preview-Only Photos, and Relink shows its warning, so not blocking.

New issues
- Recheck's deferred list (recheck.rs Checked.deferred) omits photos held at apply by hold_unchecked; their warning
  only reaches Reloaded.warnings. Main: not applicable. (Author listed it too.)
- Same-folder location change by another name (previews.rs:2483) retires the epoch, so a Reload in flight holds
  everything with "folder changed. Try again." Rare; next Reload promotes.

Notes
- The commit message and PR sentence "Relink and Reload ask ... about the identity the photo has after the commit"
  should be qualified once finding 1 is fixed.

Checks run: cargo fmt -p lightcraft-engine --check (ok); engine lib tests filtered smart_interpretation|reload::|
recheck, RUST_TEST_THREADS=2: 100 passed; cargo clippy -p lightcraft-engine --all-targets -D warnings with rustc
1.98.1 (ok); probe test above (fails at head, passes with the identity line reverted).
Not run: rustup newest stable clippy, desktop app clippy, ui-egui/mcp suites, wasm check, Windows/macOS builds.
