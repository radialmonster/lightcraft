# 7002-d7

Branch: claude/7002-d7, head 718b1a4a1, base claude/7002-d6 658489d81 (one commit on top, no merge of main). PR merge base with upstream main: 2c204b43b.

## Root cause
The toast's text (ui.toast) and what of it survives a save (ui.toast_once_saved) were written in separate places, so every writer that joined text to the toast had to remember the pair. Two did not: mask_limit_notice (the open thread: it changed the text and left the pair naming the old text, so the recovery replaced a Local notice with "Library saved"), and the first failed-save warning (the architecture finding: it replaced the toast, so a Local notice told just before the failure was seen was cut short and, already recorded as told, never repeated). The pair also could not say which part was a notice, so the warning had no way to keep only the notice.

## What changed
- state.rs: toast_once_saved is now a ToastOnceSaved {shown, rest, notices}: the toast text it describes, what Edit In's toast keeps after a save (empty: "Library saved"), and the notices told into the toast.
- app.rs set_toast_text(text, until, label, joins, notice): the one place that changes the toast text and the entry together. joins: the entry carries over if it described the toast on screen; otherwise it is dropped. notice: added to the entry's notices.
- First failed-save warning: if the toast on screen (not expired) carries notices, the warning joins them ("<warning>. <notice>", deadline max of both) and the entry keeps them; otherwise the warning replaces the toast as on main, with no entry.
- Recovery: "<rest or Library saved>. <notices>", deadline at least TOAST_SECONDS from now; the notices stay in the entry, so a save that fails again while the toast is up joins them again. Without notices it is as d6.
- tell (Local) and mask_limit_notice (both callers: run_typed and apply_ai_mask_results) go through set_toast_text. Edit In goes through toast_error_until_saved, which sets toast and entry in one call. keep_after_save and keep_notice_after_save are gone; a notice no longer needs unsaved_seen to get an entry.
- left.rs: folder_branch_command's doc now names the per-expansion cap (descendantLimit), that collapsed rows use none of it, and how the cap is reported (toast, localExpansion.capped).

## Writers of ui.toast and toast_once_saved (item 1)
- tell (Local listing error, cap notice): joins, through set_toast_text with a notice. The notice is kept.
- mask_limit_notice at both callers: joins (through set_toast_text, entry carried) or replaces an expired toast (entry dropped). A Local notice in the toast stays a kept notice; the mask sentence itself is not kept, as on main.
- First save warning: joins notices only (above); any other toast is replaced as on main.
- Recovery ("Library saved"): keeps, through set_toast_text; its fallback toast() replaces.
- Edit In (files.rs:345, :371): replaces, and sets its entry in the same call (toast_error_until_saved). A Local notice on screen is replaced, as on main (the person's own toast). Edit In's plain toast()/toast_error() paths replace.
- Import toast (dialogs/import/task.rs, via toast/toast_error), Trash (trash_run.rs say, :121), plain toast()/toast_for/toast_error/toast_error_now, legacy sky/subject notices, kept-profile notice, paste.rs, docking.rs, map.rs: replace. The entry is left but does nothing: it names the text it describes, and every reader (toast_kept) requires that text still on screen and not expired.
- panels.rs:156/188 (expired toast cleared): the entry does nothing for the same reason.
- ui.set (control.rs:749-752): keeps, copying toast and entry together.
No writer now changes the text of a toast an entry describes without going through set_toast_text.

## Linked-issue remark (item 3)
Main already gives each expansion its own budget (LocalExpandAdmitted.by_origin, local.rs:148-175, one admission set per origin row) and a row the person collapsed asks for no slot (LocalAbove::allowed, local.rs:510-516: admit is called only when the inherited instruction would open the row). The existing test expanding_other_local_trees_does_not_reset_a_live_expansion_budget covers the per-origin budget only at the admit() level; nothing covered a later place after a large one through the drawn tree, nor a collapsed row inside a branch. Added a_later_place_and_the_folders_after_a_collapsed_row_keep_their_budget (drawn Local tree, two places, a collapsed row). The reply's descendantLimit is the cap value, sent on every Local expand; it does not say whether the cap was reached, because listings arrive later (docs/library-shortcuts.md says so). The doc comment now says this too.

## Neighbour list
- Failed-save warning (app.rs save_status): changed.
- Recovery branch: changed (notices kept in the entry); otherwise as d6.
- Edit In both paths (files.rs:345, :371): changed to one call; behaviour as d6.
- mask_limit_notice, run_typed caller (app.rs:486) and apply_ai_mask_results (app.rs:1399): changed.
- tell, listing error and cap notice: changed to set_toast_text; behaviour as d6 plus an entry when no save failed.
- ui.set carry-over (control.rs:752): covered, copies the struct; its test updated.
- Other replacing writers (listed above): not affected, because the entry is inert once its text is gone.
- Colour-label toasts: a notice joined to one drops the label as before; the recovery keeps the label of the toast on screen as before.
- Expired toasts: toast_kept requires until > now, as the recovery did before.
- Local expansion budget (by_origin, admit, allowed): not changed; covered by the new test.
- ui.inspect localExpansion and folder.expandAll reply: not changed; doc only.
- CPU/GPU, web worker, caches, CLI, MCP, catalog files, undo: not affected; this is UI toast state only, never saved.
- docs/library-shortcuts.md: says nothing about the save warning; still true.

## Tests (panels::left::local)
- a_notice_around_a_failed_save_stays_unless_replaced: table over when the notice is told (before the failure is seen, during it, after a recovery before the next failure, before a recovery that is followed by a second failure) x what reaches the toast meanwhile (nothing, a mask-limit sentence joining, the person's own toast). Notices must be in the warning and in "Library saved. <notice>" with more than a confirmation's time left; the person's own toast must leave plain "Library saved". It collects every failing case.
- a_later_place_and_the_folders_after_a_collapsed_row_keep_their_budget: passes on d6 and with this change (the behaviour is on main already); it guards it.
- Updated: a_cap_joining_a_toast_a_save_will_trim_stays_after_the_save and control.rs ui_set_preserves_the_save_toast_state, for the struct.
Half-right versions tried (each fails the table test in the cases named):
- Warning still replaces (d6's warning): Before/Nothing, Before/MaskLimit, AfterARecovery x2, BeforeASecondFailure x2 fail.
- mask_limit_notice writing the toast directly (the thread's bug, d6's code): every MaskLimitJoins case fails, including DuringTheFailure ("Library saved" alone).
- Recovery dropping the notices from the entry: both BeforeASecondFailure cases fail.
- Warning joining an entry's notices without checking that the entry still describes the toast on screen: the three OwnToast cases that reach a warning after the own toast fail.
- Budget: rows the person collapsed asking for a slot (the allowed() line removed): the budget test fails ("left its slot to d"). A first version of this test with three siblings still passed this variant, so it was made stricter (four siblings, budget 3). One budget shared by all places: the budget test fails (Later reported capped), as do two existing tests.
Reverting the whole change is not possible with the tests kept, as they use the new type; the first two half-right versions together are d6's behaviour.

## Regression pass (inputs whose result differs from d6)
1. Notice on screen when a save first fails: "<warning>. <notice>" instead of the warning alone; after the save lands "Library saved. <notice>". Intended (finding).
2. Mask-limit sentence joining a toast with an entry: the recovery keeps the entry's rest and notices instead of "Library saved" alone. Intended (thread). The mask sentence itself drops at recovery, as other non-notice text does.
3. A save that lands, then fails again while "Library saved. <notice>" is up: the second warning joins the notice. Intended, same rule.
4. A notice told while saving works now leaves an entry; it has no effect unless a save fails while it is still on screen (case 1).
5. A stale Edit In entry is now cleared by the plain warning instead of left; it could not match either way.
Unchanged: plain warning and recovery ("Library saved" for 1.4 s), Edit In alone, a person's own toast replacing a notice, label toasts, Trash, import.
Outside reader's pass: no work on the UI thread added; no success message after partial work (the toast still says "Library saved" only after a save lands); the entry is checked against the text on screen at every use; folder.expandAll's reply is unchanged and built as before; no delayed cleanup or background job added. The new table test uses the existing fail_saves/recover helpers (two frames after a request, on the headless simulated clock): deterministic, as the save result is known when the request returns. The budget test waits for listings with a 5 s deadline, like its neighbours.

## Checks
Run (at 718b1a4a1, RUST_TEST_THREADS=2, local rustc):
- cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved edit_in once_saved mask_limit ui_set_preserves: 53 passed.
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo fmt --all --check: clean.
- cargo xtask wasm: passed (after installing the wasm32 target, which this container lacked). Its 13 warnings are all in code this change does not touch.
Not run: clippy --all-targets (d6 saw 20 drop_non_drop errors in untouched test files under this toolchain), cargo xtask ci --quick, the full ui-egui suite, MCP/e2e tests, a windowed run.

## Follow-ups
- Trash notSaved toasts (trash_run.rs:268, trash_files.rs:290) set no entry, so a save that lands replaces their text with "Library saved"; carried over from d5.

## Thread reply (PRRT_kwDOU1ac_M7JPNP-)
Fixed at the root: the toast's text and what a save keeps now change in one place (set_toast_text), and mask_limit_notice joins through it, so the recovery still knows the joined toast and keeps the Local notice. Covered by a_notice_around_a_failed_save_stays_unless_replaced (DuringTheFailure / MaskLimitJoins).

REVIEW: A Local notice on screen when a save first fails now joins the save warning and stays after the save lands; a person's own new toast still replaces it, as before. On the linked issue: main already keeps one budget per expansion (by_origin) and collapsed rows ask for none; a new test covers a later place after a large one and a collapsed row inside a branch, and the folder.expandAll doc names the cap. descendantLimit stays the cap value, as listings arrive after the reply.

PR body sentence to add: "A notice that is on screen when saving first fails joins the save warning and stays after the library is saved; the person's own new toast still replaces it."

## Draft PR title and body
Title: Say when a recursive Local expand stops at its folder cap

Body:
A recursive expand in Local opens at most 256 folders per expansion. When it stops at that cap, a toast now says so and ui.inspect lists the expansion under localExpansion.capped as {place, path}. A notice is told once per expansion request, joins a toast still on screen instead of replacing it, and stays as long as an error toast. A notice that is on screen when saving first fails joins the save warning and stays after the library is saved; the person's own new toast still replaces it. The folder.expandAll doc and the Library shortcuts page describe the cap.

Part of #6269
