# 7341-w1 (PR #7341, part of #7189)

Branch claude/7341-w1: head e107e251588ea53abd4f8ab3f356bf949c0113be, base b698a83c453afd5be0c4fbd57741395581696865 (the PR head) plus one commit. No merge of main.

## Root cause
Findings 1 and 3 share one cause: Reload and Recheck committed a promotion from the per-photo FAILURES the worker
recorded (`Item::held`), so any photo the worker did not fail was promoted, whatever the worker actually checked.
A photo it never checked (a virtual copy added at completion by `include_same_file_copies`, reload.rs), a check made
in a folder retired since (the epoch is checked at write time only, previews.rs `check_proxy_write`), and a write
that went ahead after a stop (the cancel flag was read only before the decode, previews.rs ~1937) all looked like
success. Fix: the rule is inverted into one place. The promotion step leaves positive evidence (`Promotion`: the
folder epoch it captured and the photos it cleared); `Item::hold_unchecked`, called from `Item::read_ops` (the one
commit path for Reload and Recheck), holds every preview-only photo the probe would promote unless it is cleared and
the folder epoch is unchanged. The worker no longer writes after a stop (Err, so not cleared).
Finding 2: `PromotionCheck::plan` built the "old" identity from the photo as it is before the commit; Relink and a
Reload of changed content record the probed content, so the question was asked about an identity the photo no
longer has after the commit. It now uses the post-commit identity (the probed file's, still preview-only), so Relink
and the next Reload give the same answer. Other symptom of the same cause, now fixed too: a Reload of a file whose
content changed held/rebuilt for the old content's Smart Preview.

## Neighbour list
- Reload in the app (ui-egui/src/reload.rs), photo.reload command (convert.rs reload; CLI, MCP, control channel): changed, via upgrade_job + read_ops.
- Recheck Preview-Only Photos and the opening recheck (recheck.rs probe_job -> recheck_upgrades, recheck::apply -> read_ops): changed.
- Relink (missing.rs held_back -> promotion_needs_replacement -> plan): changed (finding 2).
- reload::apply called without a promotion step (tests in convert.rs, persist.rs, lens_refresh.rs, recheck.rs, ui-egui tests/recheck.rs): not affected, `promotion` is None.
- wasm32: not affected; upgrade_job is a no-op there and `Promotion`/`hold_unchecked` are cfg'd to native (no Smart Previews on disk).
- Library switch during the read: not affected, `current_representative` already drops the item.
- Undo: not affected; a held photo keeps its stamp through the existing keep_stamp.
- Smart Preview builds and refresh_stale: not affected, they promote nothing.
- cfg(windows)/cfg(target_os = "macos") code: plain-text search for Item, held, promotion_upgrade, file_upgrades, promotion_needs_replacement found no uses there.

## Replies
1. Fixed: the worker checks the stop again after the decode and writes nothing; the photo stays preview-only with a warning.
2. Fixed: the question is asked about the identity the photo has after the commit, so a Smart Preview of the file Relink leaves no longer holds it, and Relink and the next Reload answer alike.
3. Fixed at the one cause: a promotion is committed only on the promotion step's evidence for that photo in the still-active folder; (a) a copy made after dispatch and (b) everything after a folder change are held for the next Reload or Recheck.
4. Both are true, for different photos. A held photo whose stamp is from another version (or has none) is rechecked at the next open; one whose stamp is already this version's is skipped (Photo::preview_only_stale, catalog model.rs:681). Steps: import a raw this build can only show from its embedded preview (e.g. a damaged copy; stamp = this version), build its Smart Preview, Relink it to a good copy: Relink holds it with a warning, keep_stamp (missing.rs:269) keeps the current stamp, and reopening the library does not recheck it; it waits for a manual Reload or Recheck Preview-Only Photos. Not changed: keep_stamp is main's code, not this PR's, and is shared with Reload. See New issues.

## Tests (crates/engine/src/tests/smart_interpretation.rs)
- a_reload_stopped_during_the_replacement_decode_keeps_the_photo_preview_only (finding 1)
- relink_to_other_content_is_not_held_by_the_old_contents_smart_preview (finding 2)
- reload_promotes_only_photos_its_check_covers_in_the_active_folder (finding 3, copy and folder cases)
All three fail with the code changes reverted (ran). Half-right tried: folder-epoch check disabled while keeping the cleared set: the folder case fails (ran). The copy case failed on the copy itself in the full revert (the original was held, the copy promoted).

## Checks
Ran: cargo fmt -p lightcraft-engine; the whole engine lib suite (RUST_TEST_THREADS=2, rustc 1.98 default): 4497 passed, 13 ignored; cargo +stable clippy (rustc 1.101.0) -p lightcraft-engine -p lightcraft --all-targets -D warnings: clean; cargo xtask wasm: passes (its warnings in engine are all in files this change does not touch).
Not run: cargo xtask ci --quick, ui-egui and mcp suites, the Windows and macOS builds.

## Changed behaviour vs this PR's head
- A preview-only photo the promotion step did not clear (new virtual copy; one that became preview-only again, e.g. by Undo, during the read) or any photo after a folder change is now held instead of promoted.
- Reload of a file with new content no longer rebuilds for the old content's Smart Preview.

## New issues
- Relink-held photo with a current stamp is never rechecked by itself (finding 4 steps above). Expected: the next library open promotes it. missing.rs:269 keep_stamp; main has keep_stamp, but only this PR makes Relink hold for a Smart Preview.
- Recheck's `deferred` list (recheck.rs Checked) does not include photos held at completion by the new rule; their warning reaches Reloaded/held but not that list. Main: not applicable.

## PR text: sentences that change
Replace "The promotion waits (the photo stays preview-only) if that build fails, or if the Smart Previews folder was changed meanwhile." with "The promotion waits (the photo stays preview-only) if that build fails or is stopped, if the Smart Previews folder was changed meanwhile, or for a virtual copy made while the file was read."
Add: "Relink asks about the file it now points at: a Smart Preview of the file it leaves does not hold the photo."
