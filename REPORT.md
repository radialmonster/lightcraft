Independent review: claude/6885-r2 (36808beab), range 81ae9a4d7..36808beab, PR #6885

Verdict: CLEAN

The change moves a Local record's browse baseline along with SetAsShotWb / SetSourceWb when the record was still at its baseline (Photo::following_baseline, crates/catalog/src/local.rs:112, used at crates/catalog/src/lib.rs:1456 and :1464). It runs inside Catalog::apply, and Catalog::replay goes through apply (lib.rs:1774), so live state and journal replay agree.

What I checked and found sound:
- Undo and redo: the inverse op is the same kind and goes through the same rule. Probe (scratch test, not committed): read, then undo, then redo all stay untouched. A batch [SetSourceWb, SetRating] makes the record touched, and undoing the batch brings it back to untouched.
- A person's change can't look untouched. The baseline moves only when the fingerprint equals the baseline before the op, and the op changes only as_shot_wb / source_relative_wb, which no person command sets directly. Reload, Relink and DNG repair put their WB op in a batch with SetContent / Relink / SetMeta. Whatever the order, those ops leave the record touched, as before.
- A record whose baseline is already stale stays touched. That is the conservative direction: it is kept, never forgotten.
- Old journals: replay now moves the baseline for SetAsShotWb entries still in the journal, which heals them. A snapshot or a new journal read by an older build makes it either untouched (the stored baseline) or touched (no follow). Both are safe, so no format bump is needed.
- Cost: two fingerprints (a clone plus serde_json) per WB op, only for records that have a baseline. is_some_and short-circuits for the rest. It runs once per decode-learn or reload, not on the render path.

Findings: none.

Nits:
1. Records already marked touched by this bug are not healed. That covers every browsed raw shown before this change whose learn op is now in a snapshot rather than the journal. The same history therefore ends untouched or touched depending on whether a snapshot was taken. It fails safe (the record is kept), but a release note shouldn't promise that existing browsed raws become forgettable again.
2. After a read lands while the person had a change, undoing that change leaves the record touched (rate 4, the decode learns a WB, undo the rating: still touched). Also conservative.
3. Catalog::pin_legacy_denoise (crates/catalog/src/lib.rs:877-884) does the same check, change and re-baseline by hand. It could call following_baseline so there is one copy of the rule.
4. crates/catalog/src/local.rs:22-24: the module doc now breaks "Records without a fingerprint" onto a short line of its own. Reflow it.

Could it be simpler? Not really. Leaving the WB fields out of the fingerprint would change every stored baseline's hash and mark every browsed record touched. Re-baselining in the engine after the learn op would not replay. Doing it in Catalog::apply is the smallest change that also replays.

Out-of-scope follow-ups:
- Automatic lens lookup on browsed raws, crates/engine/src/cmd/lens_refresh.rs:470 (apply_system of SetEmbeddedLens and, for unedited photos, a "Lens Corrections" SetDevelop from convert.rs:962-967). It is likely the same class of bug: a fact the app learns from the file (embedded_lens is in the fingerprint) would mark a browsed record touched. I did not verify that the sweep reaches Local records.

Checks run (worktree at 36808beab):
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -D warnings: ok
- RUST_TEST_THREADS=2 cargo test -p lightcraft-catalog --lib: 598 passed
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib: 4063 passed
- cargo check -p lightcraft-catalog --target wasm32-unknown-unknown: ok
- Revert check: with lib.rs restored to 81ae9a4d7, both new tests (tests_local::an_as_shot_white_read_from_the_file_leaves_an_untouched_record_untouched and media::tests::a_decode_learning_the_as_shot_white_leaves_a_browsed_raw_untouched) FAIL; with the change they pass.
- Undo, redo and batch probe as described above.
- No CRLF and no scratch files. The commit message names no other vendor.
Not run: the full cargo xtask ci, the ui-egui, mcp and cli suites, the full xtask wasm build, and the Windows and macOS legs.
