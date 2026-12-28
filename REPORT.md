# 7341-w2 (PR #7341, part of #7189)

Branch claude/7341-w2: head 02a0e33826f54cf3d3f6faf7d1d09a605f056a94, base e107e251588ea53abd4f8ab3f356bf949c0113be
(claude/7341-w1) plus one commit. No merge of main. Answers finding 1 of claude/report-7341-w1-review.

## Root cause
Symptom: a preview-only raw added headers-only (no content hash) is promoted by Reload or Recheck without its
sensor Smart Preview, so it has no usable Smart Preview offline.
Why: PromotionCheck::plan said needs_replacement = false (previews.rs plan). Why: it looked for the photo's Smart
Preview under an identity built with the probed content hash, while this photo's file is stored under its
path-and-size key (media/quick.rs content_key: "file:path:size" when there is no hash). Why: e107e2515 restated
"the identity the photo has after the commit" as "the probed facts", but the commit itself has a second rule:
Reload and Recheck keep an unchanged header-probed file's path key (convert.rs reload_ops_for_targets, the
keep_unhashed branch, via unchanged_unhashed_source convert.rs:1289; read_ops passes keep_unhashed: true). Two
statements of one rule diverged. Fix: plan applies the commit's own rule, the same function with the same held
facts (missing.rs facts_for), so the question is asked about exactly the key the commit leaves. One place, no new
state. Other symptom of the same cause, fixed with it: a Recheck (same commit path) of such a photo.

How "same content" is known in each case (the photo's own Smart Preview is looked for only when the commit keeps
the key it is stored under):
- hash equal: the probed identity's key is the hash, the photo's key; found, replaced (or held if the build fails).
- no hash, same path (Reload, Recheck): unchanged_unhashed_source (recorded header-probe path, modification stamp,
  size, dimensions, kind, format) says the file is the one read at Add; the path key is kept, found, replaced.
- no hash, Relink to another path: Relink always records the probed hash (content_op, no keep_unhashed), so after
  the commit the old path-keyed file is not the photo's either way; not held, and the next Reload (photo now hashed,
  nothing under the hash) also finds nothing: they agree. Guarded by !self.relink to state Relink's rule exactly.
- hash differs (Relink, or Reload of a changed file): probed identity; a Smart Preview of the old content does not
  hold. A hashless file changed since Add (stamp or size differs) is treated the same way, as the commit records
  its hash.

## Neighbour list
- Reload in the app, photo.reload (CLI, MCP, control channel): changed, via promotion_upgrade -> plan.
- Recheck Preview-Only Photos and the opening recheck: changed, same path.
- Relink (missing.rs held_back -> promotion_needs_replacement): not affected, relink guard; its hashless case tested.
- reload::apply without a promotion step, sidecar.rs:509 and convert.rs uses of unchanged_unhashed_source: not
  affected, only read here.
- wasm32: not affected, PromotionCheck is cfg(not wasm32).
- cfg(windows)/cfg(target_os = "macos"): plain search for PromotionCheck, unchanged_unhashed_source, facts_for: no
  uses there. No signature changed.
- Undo, folder change, stop after decode: untouched (e107e2515's evidence rule unchanged).

## What changed
crates/engine/src/cmd/previews.rs (plan): the held identity drops the content hash when the commit would keep the
unchanged header-probed key. Comment rewritten.
crates/engine/src/tests/smart_interpretation.rs: Lib::make_header_probed (a real header-probe record, no hash);
promotion_replaces_a_current_preview_smart_preview_on_reload_and_recheck now runs hashless too (current and legacy
Smart Preview, Reload and Recheck); relink_to_other_content_is_not_held_by_the_old_contents_smart_preview runs
hashless too.

## Tests, and half-right versions tried (ran)
- Hashless half removed (no hash drop): promotion_replaces_... FAILS (the failed build no longer holds the hashless
  photo: it is promoted without its replacement).
- Other-content half removed (always the photo's own identity, as before e107e2515): relink_to_other_content_...
  FAILS; promotion_replaces_... passes.
- The hash-equal half cannot be told apart by a test: with equal hashes the probed and own keys are the same file.
- !self.relink removed: not observable either (held.source is the destination, so the path key differs anyway);
  kept because it states Relink's commit rule.

## Checks
Ran: cargo fmt -p lightcraft-engine --check (ok); whole engine lib suite, RUST_TEST_THREADS=2, rustc 1.98:
4497 passed, 13 ignored; cargo +stable clippy (rustc 1.101.0) -p lightcraft-engine -p lightcraft --all-targets
-D warnings: clean; cargo xtask wasm: passes (after adding the wasm32 target; its warnings are in ui-egui, none in previews.rs).
Not run: cargo xtask ci --quick, ui-egui and mcp suites, Windows and macOS builds.

## Replies (corrected, true for photos without a hash)
5076848148 (stop after decode): Fixed: the worker checks the stop again after the decode and writes nothing; the
photo stays preview-only with a warning.
5076848136 (Relink identity): Fixed: the hold question is asked about the key the commit leaves the photo, by the
commit's own rule: the probed file's for Relink and for changed content, the photo's own path key for an unchanged
file added without a hash. A Smart Preview of other content no longer holds, and Relink and the next Reload agree.
5076848161 (folder check before apply): Fixed at one cause: a promotion is committed only on the promotion step's
evidence for that photo in the still-active folder; a copy made after dispatch and everything after a folder change
are held for the next Reload or Recheck.

## PR text: sentences that change
Replace "Relink asks about the file it now points at: a Smart Preview of the file it leaves does not hold the photo."
with "The question is asked about the identity the photo keeps after the change: Relink asks about the file it now
points at, so a Smart Preview of the file it leaves does not hold the photo, and Reload of an unchanged file added
without a content hash finds that photo's Smart Preview and replaces it too."

## New issues
- A hashless preview-only raw with no header-probe record (catalogs from before format 37) or whose file's stamp
  changed: Reload records its hash, so its path-keyed Smart Preview is no longer found, held or promoted; the
  promotion is not held and the photo has no offline Smart Preview until one is built. Steps: such a photo with a
  Smart Preview, Reload after an update that decodes it; status offline=false. Expected: the Smart Preview
  replaced. convert.rs:1289 / reload_ops_for_targets. Main: yes, any Reload there drops the path key the same way.
- From the review, still open: Recheck's deferred list omits photos held by hold_unchecked (recheck.rs Checked).
