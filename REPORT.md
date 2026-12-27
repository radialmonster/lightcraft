Reviewed: d6ee3ecd607e21129b8d635907d20bc2f897265c
Verdict: CLEAN

Review of pull request #7030 at claude/7030-d12 (FINISH NOW scope). d11 head 68650eb5a was judged CLEAN
(claude/report-7030-d11-review). New here: d6ee3ecd6 only, docs-only (docs/whats-new.md, 6+/6-).

Neighbour list (what the changed sentences describe): the import dialog's start
(crates/ui-egui/src/dialogs/import/task.rs:502), the import tick that keeps app.import alive until the
moved originals are done (task.rs:604-725), Synchronize Folder's can_run (crates/ui-egui/src/sync.rs:340),
the drop and control-channel refusals (app/input.rs:104, control.rs:634-642), the CLI/automation Move
path (inline removal, unchanged sentence), and the What's New readers (dialogs.rs:53, :2840-2863 block tests,
i18n/tests.rs:669 and :1543).

Sentences checked against the code:
- "An import with Move started in the window compares ... in the background": true; only the window's
  ImportTask hands originals to the Move worker (task.rs:687-690); the command line/automation path removes
  them before it answers, as the unchanged last sentence says.
- "A second import from the window and Synchronize Folder wait until the originals are done, as they do for
  any import": true. tick() puts the task back in app.import while !moves_done (task.rs:721-724), so start()
  refuses with "An import is running" (task.rs:512-513) and can_run refuses with "Wait for the import to
  finish" (sync.rs:345-346), the same refusals as during any import.
- The removed claim "other imports and Synchronize Folder included, goes ahead at once" was false of the code
  above; its removal corrects the page.
- "if any of them was seen to be replaced, changed or removed": a weaker, accurate wording of the re-check.

Root cause
The page claimed that other imports and Synchronize Folder go ahead at once while a Move removes its
originals, but the window keeps the import running until that work is done, so both are refused.
The commit fixes the cause, the wrong sentence itself, by stating what the code does (task.rs:721, sync.rs:345).
No code changed, so there is no symptom-versus-cause question about behaviour in this round.

Findings: none.

Notes (do not block):
- "wait" means the second import and Synchronize Folder are refused with a message and must be started again,
  not queued; "can't start until" would be exacter. A folder browsed meanwhile does queue (task.rs:607-613).
- Lines 11, 23 and 26 of docs/whats-new.md now run past 120 characters; nothing checks the width and the
  dialog joins wrapped lines, so it is cosmetic. Bullet and heading structure is unchanged, so the block tests
  at dialogs.rs:2840-2863 keep their counts.

New issues: none.

Checks run: read the diff and the code it describes at the head. Not run (docs-only commit; the brief said no
build is needed): fmt, clippy, the ui-egui What's New and i18n tests, wasm check.
