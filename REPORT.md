# 7002-d8

Branch: claude/7002-d8, head f46161944, base claude/7002-d7 718b1a4a1 (one commit on top, no merge of main). PR merge base with upstream main: 2c204b43b.

## Root cause (finding 1)
Symptom: the new folder_branch_command doc, the budget test's name/doc and the linked-issue reply said folders the person collapsed inside an expansion use none of its budget. Why untrue: LocalExpandAdmitted::admit (local.rs:169-176) only inserts, and LocalAbove::allowed (local.rs:510-520) skips admission only for rows not yet admitted, so a row the expansion already opened keeps its slot (and its admitted children theirs) when collapsed later. Reviewer's probe showed it. This is main's budget rule and out of scope for this PR (per brief), so the cause here is the wording: it described the pre-admission order only. No other sentence carries the claim: docs/library-shortcuts.md says "opens up to 256 descendant folders per expansion" and "the ones past the cap stay closed" (true); ui.inspect localExpansion.capped and the descendantLimit reply say nothing about collapse; the toast "Only the first {count} subfolders were opened" is told when the cap is reached, when that many rows were opened by the expansion (true then; a later collapse does not unsay it).

## What changed
- left.rs folder_branch_command doc: "A folder the person collapsed before the expansion reached it uses none of that budget; one the expansion already opened keeps its slot when the person collapses it later."
- local.rs test renamed to a_later_place_and_the_folders_after_a_row_collapsed_before_the_expansion_keep_their_budget; doc says the same and that the after-opening case is not covered there.
- Cap toast (local.rs publish) and its test helper cap_notice built with tr_format! instead of tr(..).replace (nit 1). The string has no translations yet, so the English source arm formats it; same text.
- Nit 2 (told-once map never pruned): not changed; bounded by user actions, as the reviewer says.

## Neighbour list
- folder_branch_command doc: changed.
- Budget test name/doc: changed.
- Toast text: checked, true; build changed to tr_format! only.
- cap_notice test helper: changed to match.
- docs/library-shortcuts.md: checked, makes no collapse claim; not changed.
- ui.inspect localExpansion.capped, descendantLimit reply: checked, no collapse claim; not changed.
- LocalExpandAdmitted::admit / LocalAbove::allowed: not changed (main's rule, out of scope).
- Locale catalogs: no entry for this string; nothing to change.

## Tests
No behaviour change, so no new failing test; the renamed test is the same code. Ran: cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved mask_limit (RUST_TEST_THREADS=2): 45 passed, including the renamed test and the cap-notice tests that compare against tr_format!'s text.

## Checks
Run: the tests above; cargo fmt --all --check: clean; cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
Not run: clippy --all-targets, cargo xtask wasm (no shared code changed), cargo xtask ci, full ui-egui suite, e2e/MCP, windowed run.

## Follow-ups
- Budget kept by a row collapsed after the expansion opened it (LocalExpandAdmitted::admit local.rs:169-176, LocalAbove::allowed local.rs:510-520): expand a with limit 3 and a, b, c, d, settle, collapse a; d still does not open. Fix would drop a closed row and its admissions from its origin's set. Behaviour of main.
- Trash notSaved toasts (trash_run.rs:268, trash_files.rs:290) set no save entry; carried over.

## Thread lines
PRRT_kwDOU1ac_M7JPNP-: Fixed at the root: the toast's text and what a save keeps now change in one place (set_toast_text), and mask_limit_notice joins through it, so the recovery still knows the joined toast and keeps the Local notice. Covered by a_notice_around_a_failed_save_stays_unless_replaced (DuringTheFailure / MaskLimitJoins).
PRRT_kwDOU1ac_M7JQZFw: Settled in the d7 commit (718b1a4a1): the first failed-save warning joins a Local notice on screen instead of replacing it, and the notice stays after the save lands; a person's own new toast still replaces it. Covered by a_notice_around_a_failed_save_stays_unless_replaced.

## Linked-issue reply (corrected)
Main already keeps one budget per expansion (by_origin), and a folder the person collapsed before the expansion reaches it uses none of that budget; a folder the expansion already opened keeps its slot when collapsed later, as on main. A new test covers a later place after a large expansion and a row collapsed before the expansion reaches it. The folder.expandAll doc names the cap and says both cases. descendantLimit stays the cap value, as listings arrive after the reply.

REVIEW: The folder.expandAll doc, the budget test and the issue reply now say only what holds: a folder collapsed before the expansion reaches it uses no slot, one already opened keeps its slot; the cap toast uses tr_format!.

## Draft PR title and body
Title: Say when a recursive Local expand stops at its folder cap

Body:
A recursive expand in Local opens at most 256 folders per expansion, each expansion with a budget of its own. A folder the person collapsed before the expansion reached it uses none of that budget; one the expansion already opened keeps its slot when collapsed later, as before. When an expansion stops at the cap, a toast now says so and ui.inspect lists the expansion under localExpansion.capped as {place, path}. A notice is told once per expansion request, joins a toast still on screen instead of replacing it, and stays as long as an error toast. A notice that is on screen when saving first fails joins the save warning and stays after the library is saved; the person's own new toast still replaces it. The folder.expandAll doc and the Library shortcuts page describe the cap.

Part of #6269
