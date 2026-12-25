PR #6885 (fix/issue-3434), round 2: the review bot's as-shot white balance finding

Branch: claude/6885-r2, a fast-forward of 81ae9a4d7. Head: 36808beab. No main merge.

The claim holds
A browse catalogues a raw as a Local record with a fingerprint of its whole state (local_baseline). Showing the photo
decodes the file, and learn_as_shot_wb (crates/engine/src/media/session.rs:940) records the as-shot white the decode
read through Op::SetAsShotWb. as_shot_wb is part of the fingerprint (crates/catalog/src/local.rs:84-98) and the
baseline was not moved, so untouched_local() turned false for a photo the person never changed. Both places #3434
relies on read untouched_local(): the catalog import's stored_edited (crates/engine/src/lightroom_catalog.rs:1788) then
keeps the browse settings as preserved edits, and promoted_untouched (crates/engine/src/import/commit.rs:986) treats the
record as holding something of the person's. Forgetting old Local records keeps it too.
Proved by a test that fails without the fix (see Tests).

Deeper cause: what else the app writes to a browsed record after the baseline
- as-shot white balance read by a decode (session.rs:940) -> Op::SetAsShotWb. The finding.
- Reload / relink / recheck source facts (crates/engine/src/cmd/convert.rs:996-999) -> Op::SetSourceWb or
  Op::SetAsShotWb, the same field set from the same kind of read. Reload is the person's own action, and a changed file
  also writes SetContent, which still counts (the module docs say file content keeps a record).
- Lens lookups: their bookkeeping (lens_checked) is already left out of the fingerprint (local.rs:84), and the automatic
  lookup skips Local records (crates/engine/src/cmd/lens_refresh.rs:421). A manual refresh is the person's own action.
- Face scan and focus scan only write library photos (in_library excludes Local: face_recognize.rs:133,
  focus_scan.rs:186, 275).
- Recheck after an update reaches Local records only for ORF files (crates/engine/src/cmd/recheck.rs:34, 147). Not
  examined further: ORF work is out of this lane's scope.
- The legacy denoise pin already moves the baseline of a record at its baseline (crates/catalog/src/lib.rs:877-884).
So the one remaining app-derived write that reaches untouched browsed records is the as-shot white balance, through
two op kinds.

Why not leave the field out of the fingerprint
Every stored baseline was hashed with as_shot_wb in it. Dropping it from the hash would make every browsed record in
an existing library miss its baseline: all of them would count as changed, catalog imports would keep their browse
settings as preserved edits (the #3434 bug, on every older library) and nothing would ever be forgotten. Not safe.
Why not in apply_system (the engine's one place for bookkeeping ops)
The journal does not record that an op came from apply_system, so a baseline moved there would differ after a reopen
replays the journal, unless a new journaled op carried it (a format change). A rule inside Catalog::apply replays the
same way live and from the journal.

What changed (small)
- crates/catalog/src/local.rs: Photo::following_baseline(change): a record at its baseline before the change gets its
  baseline moved after it; a record the person changed stays changed (its baseline is left as it was). Module docs say
  so.
- crates/catalog/src/lib.rs: Op::SetAsShotWb and Op::SetSourceWb apply through it. Undo of either is symmetric (the
  inverse op moves the baseline back the same way). No new field, op or journal version; snapshots store the same
  things. Cost: one fingerprint (a serialisation of the photo) per such op on a record that has a baseline, once per
  decode that learns something.
- Limit: a record whose baseline already went stale before this change, and whose snapshot already holds it, stays
  counted as changed (kept), the safe direction. Journal ops after the last snapshot replay with the new rule.

Tests
- crates/catalog/src/tests_local.rs an_as_shot_white_read_from_the_file_leaves_an_untouched_record_untouched: for both
  op kinds, a browsed record stays untouched and is forgotten like any untouched record, while a rated one stays changed.
- crates/engine/src/media/tests.rs a_decode_learning_the_as_shot_white_leaves_a_browsed_raw_untouched: the bot's
  path end to end: a Local ARW is decoded, the render is accepted, the catalog learns the as-shot white, the record is
  still untouched.
Revert check: with crates/catalog/src/lib.rs and local.rs set back to 81ae9a4d7, both fail (tests_local.rs:371
"a fact of the file is no change of the person's"; media/tests.rs:446 "what the app learned from the file is no change
of the person's"). With the change both pass.

Checks
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib (RUST_TEST_THREADS=2): 598 passed, 0 failed, 3 ignored.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4063 passed, 0 failed, 12 ignored.
- cargo xtask wasm: passes (catalog is shared code). It first failed because the wasm32 target was not installed
  here; after rustup target add wasm32-unknown-unknown it ran and exited 0.

Not run: cargo xtask ci (full), the full lightcraft-ui-egui suite, MCP/CLI e2e, Windows/macOS legs.

Follow-ups
- None that need their own issue. ORF Local recheck (recheck.rs:34) also writes source facts to Local records; out of
  this lane's scope.

Reply for the bot's thread
Confirmed: a decode records the as-shot white (SetAsShotWb) on a browsed raw and the browse fingerprint moved away from
the baseline, so an untouched photo counted as changed. A new test reproduced it. Fixed in the catalog rather than in
learn_as_shot_wb: SetAsShotWb and SetSourceWb now move the baseline along when the record was still at it, so the
journal replays to the same result and Reload's white-balance read is covered too. A photo the person changed stays
changed. Leaving the field out of the fingerprint would have invalidated every baseline already stored. Lens lookups,
face scan and focus scan were checked: they either skip Local records or are already left out of the fingerprint.

Draft PR body text to add
A browsed raw that is only looked at also stays untouched when showing it reads its as-shot white balance from the
file: the app's own reading of the file moves the browse baseline with it, so a catalog import does not keep that
photo's settings as edits. A photo the person changed is still counted as changed.
