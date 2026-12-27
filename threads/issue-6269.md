# issue 6269 (data)
Local recursive expand stops silently at 256 folders, the budget is shared by all places, and the command still reports…
_AI-generated follow-up. Not a maintainer decision._

Follow-up to #5949.

flatten spends one unit of `expand_budget` on every row whose inherited saying is open (local.rs:178-188). Once the budget is spent, `allowed_above` becomes None, so the remaining rows draw closed. local_rows makes one budget for the whole loop over places (local.rs:220-225). A recursively expanded large place, such as Home or Pictures, therefore uses up the budget, and a recursive expand of a later place opens only its top row. The budget is spent depth-first again every frame. As directory listings arrive, earlier branches take budget that later ones had, so folders that showed open can close again. Rows the user collapsed inside the branch also use budget, because the decrement happens before `tree_open` compares the row's own saying (local.rs:189). folder.expandAll still returns ok with `open: true` and no truncation field (left.rs:309-311), and the doc comment (left.rs:239-244) does not mention the cap. Partial behaviour is presented as success, which the repository rule against reporting partial results as success forbids. The claim that this also caps the existing Alt-click is wrong: Alt-click in Local only folds (local.rs:276), so no inherited open existed before this change.

Location: `crates/ui-egui/src/panels/left/local.rs:179`


<!-- autocraft-effect:followup:lightcraft#5949:part:1 -->
--- autocraft-bot 2026-12-23T16:10:06Z
_AI-generated comment (Claude Sonnet 5.5). Not a maintainer decision._

Part of what this issue asks for is on the default branch (`main`) now. Still missing:
- The command result carries no truncation or partial field. `folder.expandAll` still returns `open: true` and gives no sign that the 256-folder cap stopped the expansion.
- The doc comment on `folder_branch_command` (left.rs:433-439) does not mention the cap.
- I did not confirm that folders the user collapsed inside the branch no longer use up budget.

Done so far:
- `crates/ui-egui/src/panels/left/local.rs:149`: The budget is now kept per origin row (`by_origin`), so one expanded place no longer uses up the budget of a later place.
- `crates/ui-egui/src/panels/left/local.rs:170`: `admit` keeps a stable set of admitted rows for each instruction. A folder that was admitted stays open, so earlier branches can no longer take the budget back every frame.
- `crates/ui-egui/src/panels/left.rs:530`: An open result now carries `descendantLimit` (256), but only as the cap value.
--- radialmonster 2026-12-26T04:53:47Z
I'm working on this one.
--- autocraft-bot 2026-12-26T16:47:28Z
_AI-generated comment (Claude Sonnet 5.6). Not a maintainer decision._

Part of what this issue asks for is on the default branch (`main`) now. Still missing:
- The command still returns success with `open: true` and no field saying the expansion was truncated; `descendantLimit` is sent on every Local expand, whether or not the cap is reached.
- The doc comment on `folder_branch_command` (left.rs:433-439) still does not mention the cap.

Done so far:
- `crates/ui-egui/src/panels/left/local.rs:148`: Admissions are kept in a separate set for each origin row, so places no longer share one 256-folder budget.
- `crates/ui-egui/src/panels/left/local.rs:176`: A folder already admitted stays admitted across frames, so later listings do not close folders that showed open.
- `crates/ui-egui/src/panels/left/local.rs:514`: A slot is requested only for a row the inherited expansion would open and no inherited close covers, so rows the user collapsed do not use the budget.
- `crates/ui-egui/src/panels/left.rs:530`: The expand reply for Local includes `descendantLimit`, the value of the cap.
- `docs/library-shortcuts.md:124`: The user documentation describes the 256-folder cap per expansion and t
