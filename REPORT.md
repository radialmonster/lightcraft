Reviewed: 718b1a4a1f2ddde03709ed66f640ad2f2958a37b
Verdict: NOT CLEAN

PR #7002 as a whole at claude/7002-d7 against merge base 2c204b43b (upstream main), newest commits 658489d81 and 718b1a4a1 read with care.

Neighbour list (mine, made before reading the author's report)
- Every writer of ui.toast: the joining ones (Local tell, mask_limit_notice at run_typed and apply_ai_mask_results) and the replacing ones (toast/toast_for/toast_error(_now), Edit In files.rs:345/371, cull label feedback app.rs:725, completed-command toasts, kept-profile, measurements, sky/subject advice, Trash say, paste.rs, docking.rs, map.rs, import task, lightroom_import).
- Expiry and dismissal (panels.rs:156, :188) leaving a stale entry.
- save_status: first failure, recovery, keeps-failing retry.
- ui.set carry-over of toast + entry (control.rs:749-753).
- Live region for screen readers (panels.rs toast_live_region) when the text changes under the same toast.
- Local expansion admission (LocalExpandAdmitted::admit, LocalAbove::allowed), told-once map, measuring passes, overlapping places, closed and reopened expansions, ui.inspect localExpansion.capped, folder.expandAll reply and its doc.
- i18n string with a placeholder, web (state only, no fs).
The author's list covers all of these; I found no missing neighbour on the toast side.

Findings
1. (minor, doc + reply line untrue) crates/ui-egui/src/panels/left.rs:440-441 (new doc of folder_branch_command) and the linked-issue reply say folders the person collapsed inside an expansion use none of its budget. That holds only for a row collapsed before it was admitted. In the ordinary order (expand, see the tree, collapse a big subfolder) the collapsed row and everything admitted under it keep their slots: LocalExpandAdmitted::admit (local.rs:169-176) only ever inserts, and LocalAbove::allowed (local.rs:510-520) only skips admission for rows not yet admitted. Probe (run, then removed): copy of a_later_place_and_the_folders_after_a_collapsed_row_keep_their_budget with limit 3 and a, b, c, d open; draw until settled (d/leaf hidden, cap reached), then collapse a and draw until settled again: d still does not open ("collapsing a after admission left its slot to d" fails). The new test only proves the pre-admission order, so it proves less than its name and doc say. The toast then also says "Only the first 256 subfolders were opened" while fewer are open. Fix at the cause: drop a row (and the admissions under it) from its origin's set when the person closes it, or count the budget per draw over rows the inherited instruction actually opens; and extend the test to collapse after the first settle. If that is out of scope for #6269, narrow the doc and the reply to "rows collapsed before they open use none; a row opened by the expansion keeps its slot when collapsed".

Root cause
- Thread (mask_limit_notice left the recovery entry naming old text) and the architecture finding (first save warning replaced a told-once cap notice). Cause I found before reading the author: the toast text and its save-recovery entry were two fields written independently, and the entry could not tell a notice from other text. The fix removes that cause rather than patching the one caller: set_toast_text (app.rs:1160-1178) is the only path that joins text, toast_kept (app.rs:1146-1152) checks the entry against the text on screen and its deadline at every read, so replacing writers are inert without having to be listed, and ToastOnceSaved.notices lets the warning and the recovery keep only the notices. Other paths I tried: grep of every ui.toast writer: only tell and mask_limit_notice join text, both through set_toast_text; dismissal/expiry and ui.set keep the pair consistent; Edit In sets both in one call. Not a symptom fix.
- Linked-issue budget point: see finding 1; the behaviour is main's, but the reply and new doc claim a rule the code does not have in the usual order.

Regression pass (whole diff vs main)
- save_status first failure: notice on screen -> warning joined with notices, deadline max; any other toast replaced as on main; a stale Edit In entry is now cleared (could not match on main either). Intended.
- save_status recovery: main put rest in place and kept the old deadline, then took the entry; now rest or "Library saved" plus notices, deadline at least TOAST_SECONDS, notices kept in the entry (rest dropped from the entry, as main dropped all). Without an entry: "Library saved" as main. Intended.
- mask_limit_notice: same texts and deadlines as main; join carries an entry when one describes the toast (main lost it); replace clears the entry (main left a stale, inert one). Equal-deadline edge (until == now) joins but carries nothing; negligible.
- Edit In both paths: same toast and entry as main.
- Local listing-error toast: main replaced any toast for TOAST_SECONDS; now joins a toast on screen and lasts ERROR_TOAST_SECONDS, dropping a label colour. Intended by the issue thread.
- Local cap: new toast and new ui.inspect field; exact-cap expansion not told (admit refuses only past the limit). Intended.
- docs/library-shortcuts.md: matches the code except finding 1's point is not claimed there.

Nits
- local.rs:1009 builds the cap text with tr(..).replace("{count}") rather than tr_format!; works, but differs from the rest of the crate.
- The told-once map (local.rs publish) is never pruned; bounded by user actions, harmless.

Out-of-scope follow-ups
- Trash notSaved toasts (trash_run.rs:268, trash_files.rs:290 on main) have no entry, so a landed save replaces them with "Library saved"; main behaves the same.

Checks run (head 718b1a4a1, RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib -- panels::left::local tests::unsaved edit_in once_saved mask_limit ui_set_preserves: 53 passed (plus my probe, which failed as described, then removed).
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: clean.
- cargo fmt --all --check: clean.
- CRLF, vendor names in added lines and commit messages: none.
Not run: clippy --all-targets, cargo xtask wasm, full ui-egui suite, xtask ci, e2e/MCP, windowed run. Reverting the toast change with its tests kept was not tried (the tests use the new type); the author's half-right variants were not re-run.
