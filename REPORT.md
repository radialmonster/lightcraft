# PR 6931, review round c1

Branch: claude/6931-c1
Head: 42ef4e76b (one commit on the PR head)
Base: 1cefe84ba6f0495a64562471c8d6e582b93854e9 (PR head, fix/issue-4182, not rebased, main not merged)

## What was decided
All three threads are real. They share one root cause: the PR made every metadata target of a read take the names its
file states (NameRule::File). That is right for an explicit, current Reload, but the same path also serves reads that
must not replace names: a superseded Reload result, the automatic preview-only recheck, and import promotion with a
probe from preparation time. Fix: name replacement is now tied to explicit current reads.
- convert.rs: fill_missing_meta_for takes `take_names`. fill_missing_meta(.., current) only replaces names when the
  probe is current, so the superseded branch in reload.rs (which passes false) only fills gaps again. A new
  Member::Fills (a metadata target whose names are only filled) is used by the recheck and by promotion.
- reload.rs: with keep_names (the recheck), metadata targets are Fills, other members Keeps.
- import/commit.rs: promotion calls reload_ops_held with the browsed photo as Fills and its copies as Keeps (as on main
  before the PR). reload_ops is now test-only (its last production caller moved).
Looked over the whole PR diff for the same mistake: Relink takes File names only for a different file (an explicit
current read) and Empty for the same bytes, which is fine. No other caller.

## Tests (RUST_TEST_THREADS=2)
New, each fails without the fix (fix files reverted, tests run, all 3 FAILED; restored, all pass):
- tests::recheck::recheck_keeps_camera_and_lens_names_for_a_later_reload (replaces recheck_keeps_a_copys_camera_and_lens_names):
  recheck, then Reload of only the original, with a shared copy and an independent copy. Without the fix the recheck
  moved the original's names.
- tests::import::an_older_reload_does_not_replace_a_copys_own_names: copy Reload and original Reload in both completion
  orders. Without the fix the superseded read gave the copy "New Body" over "My Body".
- tests::import::promotion_keeps_the_names_of_a_reload_since_the_import_was_prepared: prepare import of a changed
  browsed DNG, change the file again and Reload, then commit. Without the fix the promotion restored the older name.

## Checks
Ran: cargo fmt --all; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); cargo test -p
lightcraft-engine --lib (4126 passed, 0 failed, 12 ignored).
Not run: wasm check (no wasm32 target in this container; the change has no target-specific code), cargo xtask ci,
tests of other crates (only lightcraft-engine changed).

## Thread replies
- PRRT_kwDOU1ac_M7JDhA8: Fixed. The recheck now only fills empty camera and lens names, on the original too, so the family keeps sharing its names and a later Reload of the original moves the shared copy along while an independent copy keeps its own. Test: recheck_keeps_camera_and_lens_names_for_a_later_reload.
- PRRT_kwDOU1ac_M7JDhA9: Fixed. Only a current probe replaces names now; the superseded branch fills gaps only, as before this PR. Test: an_older_reload_does_not_replace_a_copys_own_names, both completion orders.
- PRRT_kwDOU1ac_M7JDhBB: Fixed. Promotion only fills names the browsed photo lacks, and its copies keep theirs, so an intervening Reload's names stay. Test: promotion_keeps_the_names_of_a_reload_since_the_import_was_prepared.

## PR title/body
Title unchanged. If the body says the preview-only recheck gives the original the file's names, replace that with:
"The automatic preview-only recheck and an import that promotes a browsed photo only fill camera and lens names a
photo lacks; only Reload from Disk replaces names the catalog has."

## Follow-ups
None found.
