Reviewed: 02a0e33826f54cf3d3f6faf7d1d09a605f056a94
Verdict: CLEAN

Scope: commit 02a0e3382 on e107e2515 (PR #7341), against finding 1 of claude/report-7341-w1-review.

Neighbour list (mine, before the author's): Reload (reload.rs:367 file_upgrades -> promotion_upgrade -> plan; commit in
read_ops reload.rs:111, keep_unhashed true), photo.reload over CLI/MCP/control (same path), Recheck Preview-Only and
the opening recheck (recheck.rs:99 -> recheck_upgrades -> same plan; commit via item.read_ops recheck.rs:147),
Relink (missing.rs:250 promotion_needs_replacement, relink=true; commit records the probed hash), virtual copies
(organize.rs:129 clones the Photo, so header_probe_source and the missing hash come along; each copy gets its own
PromotionCheck with its own photo), import promotion (commit.rs:804 reload_ops_held, keep_unhashed false, not
reached by PromotionCheck), sidecar.rs:509 (reads the rule only), wasm32 (PromotionCheck is cfg(not wasm32)).
The author's list matches; nothing missing with a real scenario.

Findings: none.

Regression pass (old e107e2515 vs new, previews.rs:1891-1898): the only changed value is held.content_hash, set to
None when !relink and unchanged_unhashed_source(photo, held facts). That needs photo.content_hash None and a
header-probe record, so every hashed photo gets exactly e107e2515's identities (cover point 1). Hashless photos
without a header-probe record, or whose path, stamp, size, dimensions, kind or format changed: rule false, same as
e107e2515 and same as the commit (it records the hash). Hashless, unchanged, Reload/Recheck: now finds the path-keyed
Smart Preview, so it is replaced before promotion (fix). Relink: unchanged by the guard.

Same rule, same facts: the plan calls unchanged_unhashed_source with facts_for(info, photo, true); the commit calls it
with facts_for(info, c, held) (convert.rs:1241-1244). They differ only when the photo is promoted (held false), where
info.preview_only is None and the rule is false, so the commit records the hash and the photo's Smart Preview is the
sensor one at `path` (hash key), which is what the plan builds. When the build fails the photo is held, the commit
keeps the path key, and the plan asked about exactly that key. The plan reads the dispatch-time photo, the commit the
current one; a photo changed in between is covered by e107e2515's evidence rule (superseded read / held), not by
this commit. Copies: same function per photo, so a copy and its original get the same answer for the same file.

Root cause
The plan decided which Smart Preview is "the photo's after the commit" by its own guess (the probed hash), while
the commit has a second rule that keeps an unchanged header-probed file's path key; two statements of one rule
diverged. The commit removes the divergence by calling the commit's own function (unchanged_unhashed_source) with
the held facts, so the question is asked about the key the commit actually leaves, not by special-casing hashless
photos at a caller. I tried other paths (copies, Relink of a hashless photo, a hashless photo whose facts changed,
promotion vs hold) and each gives the same key in plan and commit.

New issues (not blocking; main has them)
- Title: Reload drops the offline Smart Preview of a hashless raw that has no header-probe record or whose file facts
  changed. A person opens a library added headers-only before catalog format 37 (or whose raw was touched, resized or
  re-dimensioned since Add), has Smart Previews built, and Reloads or rechecks it (e.g. after an update that decodes
  the camera). What happens: Reload records the content hash, the Smart Preview stays stored under "file:path:size"
  (media/quick.rs:221 content_key), so the photo has no usable Smart Preview offline and nothing says so. Expected: the
  Smart Preview follows the photo to its new key (rename or rebuild), or the person is told. Where:
  crates/engine/src/cmd/convert.rs:1242 (keep_unhashed branch) and content_op convert.rs:718 on main. Main: yes, read
  on upstream main 117486167 (same keep_unhashed rule; any other hashless Reload records the hash). Whether #7235
  already covers it: not checked; this session cannot read issues of storytold/lightcraft (API refused).
- Still open from w1 review: Recheck's deferred list (recheck.rs Checked.deferred) omits photos held by hold_unchecked.

Notes
- PR sentence and reply 5076848136: "an unchanged file added without a content hash" is true only for photos with a
  header-probe record (catalog format 37 and later). Suggest "an unchanged file added headers-only (with its
  header-probe record)".
- previews.rs:1896 is a long single line; cargo fmt accepts it.
- Reply texts 5076848148 and 5076848161 match the code (unchanged by this commit).

Checks run
- cargo fmt -p lightcraft-engine --check: ok.
- engine lib tests filtered smart_interpretation|reload|recheck|relink, RUST_TEST_THREADS=2, rustc 1.98.1: 191 passed.
- previews.rs reverted to e107e2515, tests kept: promotion_replaces_a_current_preview_smart_preview_on_reload_and_recheck
  FAILS (smart_interpretation.rs:1345, hashless case); relink_to_other_content_... passes (hashless Relink is not
  affected by this commit, as the author says).
- cargo +stable clippy (rustc 1.101.0, after rustup update stable) -p lightcraft-engine -p lightcraft --all-targets
  -D warnings: clean.
Not run: whole engine suite, ui-egui and mcp suites, wasm check (the changed code is cfg(not wasm32)), Windows/macOS
builds. No cfg(windows)/macos/wasm32 uses of PromotionCheck, unchanged_unhashed_source or facts_for (searched).
