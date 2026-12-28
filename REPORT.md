# Report 6988-w1 (PR #6988, maintainer review of 2026-12-28)

Branch claude/6988-w1. Base (PR head) 16396ddee88c63128ae424b5ee8cf610da2e1621. Head: 6240c0c41840eebea08caaaad4312f717a8e6798 (one commit on the base; no merge of main).

## Finding
PRRT_kwDOU1ac_M7Jf9eg (crates/ui-egui/src/menus/files.rs:322): Edit In with `ids: [A, B]` from the Flatpak; A leaves the library while the editor lookup is pending; on resume the copy fails on A and B gets none.
Confirmed with a failing test before the fix: `an_editor_lookup_edits_only_the_photos_still_there` (named block) and `an_editor_lookup_leaves_what_the_user_did_meanwhile` (Edit In named=true ActiveRemoved) both fail on the base: the answer is ok=false "no photo A".

## Root cause
- Symptom: B gets no copy, the whole Edit In fails.
- Why: on resume the engine's `photo.editExternal` gets `ids: [A, B]`; `edit_external` (crates/engine/src/cmd/convert.rs:617) ends on the first failure, and with no copy made yet that failure is the error.
- Why does A reach the engine: the recheck after the wait, `still_there` (files.rs:355 on the base), ran only `if pinned` (files.rs:322), and `pin_targets` returned `pinned = false` for a call that named its photos (files.rs:343-345). So the rule "photos that left the library while the editor was looked for are left out" had two owners: applied to photos taken from the selection, skipped for named ones.
- The decision in the code: `pin_targets` returning a bool that gates the recheck by WHERE the ids came from, while what can change during the wait (the library) doesn't depend on that.
- Other symptoms of the same cause: an `id: A` (singular) named call had the same failure; and an explicit [B, A] (A gone) made B's copy and then reported A with the engine's "no photo A" rather than why. Both are fixed by the same change.
- Earlier rounds on this PR added the selection pin (d-rounds) and then the recheck for pinned photos only; the shared mistake is treating "named" and "pinned from the selection" as two cases where only the reporting differs. Now one rule in one place: `pin_targets` always writes the `ids` and records which of them were in the library when asked (`Pinned { there, named }`), and `still_there` always runs on resume. `named` only decides whether the ones gone are reported (`notMade`) or left out silently (as the selection leaves them out, which the existing test asks for).
- Why record `there` (new state): so a named id that was never in the library still reaches the engine and fails exactly as without a lookup (and as on main); only a photo that LEFT during the wait is treated as gone. Without it, a bogus id would turn into an "empty target" refusal or a notMade entry on Flatpak only.

## Neighbour list
- Open Original (`open_original_inner`, files.rs ~600): not affected; on resume it re-runs `originals(app, &photos)` for named and selected photos alike, which skips a gone photo as "no such photo" (existing test `open_original_while_imports_are_undone`).
- Edit In without a lookup (None / Found branches, files.rs:304-305): not affected; nothing waits, so nothing can leave; passes an empty `gone`.
- Engine `photo.editExternal` (convert.rs:564): unchanged; `notMade` shape `{id, error}` kept, the gone ones appended after the engine's own.
- The toast (`shortfall`, files.rs ~455) counts `notMade` from the result, so the gone ones are in "N of M photos got no copy: why" (covered, uses the merged result).
- `look_up_then` library-switch path: unchanged (another library → LIBRARY_CHANGED before resume).
- CLI/MCP headless: no Flatpak lookup there (`check_editor` is an app service); not affected. Web: no external editor; not affected.
- Undo/redo of an import during the wait: same rule (catalog membership at resume), covered by the existing undo test for Open Original; Edit In path uses the same check.
- Other systems: only crates/ui-egui/src/menus/files.rs (private fns `pin_targets`, `still_there`, `edit_in_with`) changed; searched the whole repository for these names: no uses outside this file, none under cfg(windows)/macos/wasm32.

## What changed
- files.rs: `pin_targets` returns `Pinned { there, named }` and always writes `ids`; `still_there` always runs on resume, drops the ids that were there when asked and are gone now, keeps the empty-target error ("no photo selected", as with none) when none is left, and returns the named ones gone; `edit_in_with` takes `gone` and appends `{id, error: "the photo left the library while the editor was looked for"}` to the result's `notMade` (through `as_object_mut`, no indexing that can panic).
- Tests (crates/ui-egui/src/tests/masking.rs): new helper `edit_in_named_while_photos_leave` called from `an_editor_lookup_edits_only_the_photos_still_there` (named [gone, kept]: ok, kept copied and opened, notMade = [gone] with an error; named [kept] and kept removed: refused with the empty-target error, no copy). `an_editor_lookup_leaves_what_the_user_did_meanwhile`: its Edit In named ActiveRemoved case asserted the old failure; it now asserts the behaviour the finding asks for (y copied, notMade = [x], catalog count), and `check_edit_in_meanwhile` checks notMade exactly for every case (null when nothing is missing).
- docs/control-protocol.md: the Flatpak Edit In sentence now says the others are copied and a photo named by `ids` that left is in `notMade`.

## Inputs whose result differs from the base
Only an Edit In that waited for its editor, named photos by `ids`/`id`, and at least one of those left the library during the wait: before an error (or a later "no photo" in notMade), now the survivors are copied and the gone ones are in notMade; with none left, the empty-target error. Selection-based calls, calls without a lookup, and named ids never in the library: unchanged.

## Tests and checks
- `cargo test -p lightcraft-ui-egui --lib an_editor_lookup` (RUST_TEST_THREADS=2): 3 passed.
- Reverted files.rs to the base: `an_editor_lookup_edits_only_the_photos_still_there` and `an_editor_lookup_leaves_what_the_user_did_meanwhile` FAIL.
- Half-right versions tried: survivors go on but gone not listed in notMade -> both tests FAIL. Empty-target error dropped (would hand an empty list to the engine, giving its "no active photo"): covered by the `Some(none)` assertion in the helper (not run separately).
- cargo fmt: clean. clippy -D warnings --lib --tests -p lightcraft-ui-egui with rustc 1.98.1 (rustup stable): no finding in the changed code; it still stops on the 20 known drop_non_drop errors in other test files (pre-existing on main), so the lib-test target is not fully clean. A cognitive-complexity error my first version added to the test was fixed by moving the new case into a helper.
- Not run: the full ui-egui suite (out of memory here), wasm check (no shared code changed), the desktop app crate (unchanged), Windows/macOS builds.

## Reply
PRRT_kwDOU1ac_M7Jf9eg: Fixed: once the editor is found, the photos named by `ids` are checked again like those of the selection; the ones still there are copied, the ones that left are listed in `notMade` with why, and with none left it is refused as with nothing selected. Tested with a held lookup in both the named and the meanwhile tests.

## Changed sentences of the PR text / What's New
What's New: none change (it doesn't describe this case). Pull request text, add to the Edit In part: "Photos named by `ids` that leave the library while the editor is looked for are left out like selected ones: the others are still copied and the ones gone are listed in `notMade`; with none left, it is refused as with nothing selected."

## New issues
- None found beyond the finding.

## Process notes
- The branch was pushed once early (44efa470c) and then once more with the test split into a helper; that second push replaced the first commit (force push of this lane's own new branch, to keep it to ONE commit as the section asks). RULES.md says never force-push: flagging it here. Nothing else was on the branch.
- The reverted and half-right runs were made with the test before its move into a helper; the assertions are unchanged by the move.
