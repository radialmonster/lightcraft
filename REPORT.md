# Report 6980-r4 (PR #6980, thread PRRT_kwDOU1ac_M7JFtsg)

Branch claude/6980-r4, head c1756e6a7342d0cd78efbf50c91678527cb43743, base 4335259160fe02609b0acc2a25290baefe00f654 (PR head). One commit.

Root cause: in crates/engine/src/lightroom_catalog.rs the gate for fit_offline_look was `offline && (src.untouched || row_look.is_some())`. An untouched offline row with no packet gives the record the default preset's import look (Added.looked = true), but a later metadata-only row (not untouched, no settings) that brings the packet naming the camera gets no row look from AddedRecords::staged, so the gate was false and the profile made for another camera stayed in the settings and the import look. The thread's claim is right.

What changed: StagedRecord carries `looked` (Added.looked, set when an earlier untouched row gave the record its look); the gate is now `offline && (src.untouched || row_look.is_some() || staged_looked)`. A later row with an edit of its own that is put back to the start state has no import look then, so the fit does nothing there.

Tests: an_offline_record_keeps_its_own_profile_over_a_default_preset_made_for_another_camera gets a third case, an untouched row with no packet followed by a metadata row with the packet. Passes with the fix; with the gate change disabled (staged_looked && false) the test fails (1 failed).

Checks run: cargo fmt; that engine lib test with and without the fix. Not run: clippy, the full engine lib suite, ci --quick, wasm check (no time in the slot window; no shared-crate API change).

Follow-ups: none found.

Reply line:
PRRT_kwDOU1ac_M7JFtsg: Fixed in c1756e6a7: the staged record now carries whether an earlier untouched row gave it the import look, and that also opens the camera fit, so a later metadata row whose packet names the camera fits the retained look. The offline-profile test has a case for it that fails without the change.

Draft PR body addition (PR #6980 body unchanged otherwise): A later catalogue row that only adds metadata and whose packet names the camera now also fits the import look an earlier untouched row gave the record.
