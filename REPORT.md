Reviewed: a60493b3fa119744f666061ad6e6526e2c04d8d3
Verdict: NOT CLEAN

Regression pass over the whole diff of #7002 (claude/7002-d5, 7 commits) against its merge base 2c204b43b with upstream main. Earlier review of the newest commits (report-7002-d5-review) not repeated.

Neighbour list (own): the failed-save toast and its recovery (app.rs:1103-1128), toast_once_saved and every writer (Edit In, menus/files.rs:345 and :372; ui.set carry-over, control.rs:752); toast / toast_for / toast_error durations (TOAST_SECONDS 1.4, ERROR_TOAST_SECONDS 6); the colour-label third toast field; other "keep after" toasts that compare text (kept_wb_toast, metadata_failed_toast); Local listing errors toast; LocalExpandAdmitted budget (admit) and LocalAbove::allowed; flatten per draw; LocalListings reset to pending in the expand command (local.rs:462); ui.inspect localExpansion (control.rs:199, left.rs:344); folder.expandAll descendantLimit reply (left.rs:530); one folder under two places; close and reopen; refresh adding folders.

Inputs whose result differs from main:
1. Save fails, then lands while the warning is still on screen, no other toast in between: main showed "Library saved" for 1.4 s; now the warning's text becomes "Library saved" and keeps the warning's deadline, up to 6 s after the failure (measured 5.88 s left). Not intended: finding 1.
2. Save fails, the warning expires or another toast replaces it, then the save lands: "Library saved" for 1.4 s, as main.
3. Edit In with a save problem, toast still up when the save lands: text becomes the rest, as main; its deadline is now at least 1.4 s from the recovery (main kept the original deadline, which could be a frame away). Intended (commit 192636b3c).
4. Edit In pair set, then the app's failed-save branch: pair overwritten by the save warning's; main kept a pair that no longer matched. Visible result the same ("Library saved").
5. Local listing error with nothing on screen: same text, now 6 s instead of 1.4 s. Intended (notice told as long as an error).
6. Local listing error while another toast is up: main replaced it; now joined after it as a sentence, deadline max(its own, now + 6 s), colour-label styling dropped. Intended (commits 2eb7bcfb8, 192636b3c). A toast that already contains the notice text is left as it is (join_notice).
7. Local listing error or cap notice while a save is failing: the notice now survives the save landing ("Library saved. <notice>"); main replaced it with "Library saved". Intended.
8. Recursive expansion of more than 256 folders: a toast and localExpansion.capped entry; exactly 256 or fewer: nothing, as main (admit refuses only on budget, local.rs:169-177). Expansion admission and which rows open: unchanged (the closure returns admit's result as main).
9. ui.inspect localExpansion gains a "capped" array; pending and errors unchanged. No consumer compares the whole object.
10. Same request closed and reopened, refresh, other place: told once per place, path and request. New behaviour only.

Findings
1. Low. crates/ui-egui/src/app.rs:1112 (self.keep_after_save(text.clone(), None) in the failed-save branch) with app.rs:1122 (*until = until.max(now + TOAST_SECONDS)). Scenario: a library on a flaky disk; a save fails and the warning shows for its 6 s; the retry lands 0.3 s later; "Library saved" now stays about 5.7 s, four times as long as every other success toast and as on main. Confirmed with a throwaway test (flaky_app, fail, recover, two steps: 5.88 s left; main's path gives 1.4 s). Root cause: the plain save warning is registered as a pair whose rest is only "Library saved", so the recovery takes the keep-the-rest branch meant for a toast that still says more. That registration is not needed for the notice either: keep_notice_after_save (app.rs:1144) already builds "Library saved. <notice>" from unsaved_seen when no pair matches. Fix: drop the line at app.rs:1112. Checked locally (not pushed): with it removed the probe gives 1.35 s and all 46 targeted tests pass, including a_cap_joining_the_failed_save_toast_stays_after_the_save_recovers and the expired-warning case. Add a test asserting the plain recovery's "Library saved" ends within TOAST_SECONDS of the recovery.

Nits
- local.rs tell(): an expired toast is take()n and dropped before toast_for; harmless, but toast_once_saved is also take()n in keep_notice_after_save when nothing matches and no save is failing, dropping a stale Edit In pair earlier than main did. No visible difference found.

Out-of-scope follow-ups: none.

Checks run: cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved edit_in once_saved at a60493b3f (46 passed; a 47th throwaway probe failed as described in finding 1, then passed with app.rs:1112 removed; both changes discarded); cargo fmt --all --check (clean); git diff --check (clean); commit messages and new prose checked for other vendors' names (none).
Not run: clippy, wasm check (ui-egui only, not shared with web worker code), the full ui-egui suite, MCP/e2e tests, a windowed run.
