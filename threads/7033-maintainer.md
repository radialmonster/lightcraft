## REVIEW wanikhawar 2026-12-27T16:19:06Z 43bb6fc09
Review against `storytold/lightcraft:main@d646a0da8f67` at head `43bb6fc0954f`.

**Verdict: changes needed.** Draft. Head `43bb6fc0954fbfdd1c20f79b52abffc1ab005cf1`; both merge base and GitHub PR base `3d58ba6530d94379efc4750a19fd0c86127da81d`. Nine files. GitHub reports DIRTY, with actual conflicts in `crates/ui-egui/src/panels/detail.rs`, `crates/ui-egui/src/panels/grid.rs` and `crates/ui-egui/src/shortcuts.rs`.

- **P2 — Tab followed by Right in the same input pass loses Right when entering the grid.** [crates/ui-egui/src/shortcuts.rs:433](https://github.com/storytold/lightcraft/blob/43bb6fc0954fbfdd1c20f79b52abffc1ab005cf1/crates/ui-egui/src/shortcuts.rs#L431-L447). Start with focus on the preceding control after opening the grid, before a photo has populated `PhotoFocus`. Tab moves to the registered cell and Craft routes the subsequent arrow as a move. `select_tab_entry` updates the selection but does not mark `PhotoFocus`. The guard returns early before the grid later calls `mark_photo_focus`, leaving the arrow with a cell that has no move handler. If the raw key is still present, `keyboard_owned` likewise treats its new owner as a non-photo stop until the cell is drawn. Recognize the registered photo stop during key routing when it first gains focus, and test Tab and Right in one batch starting outside the grid. The new arrow-and-rating test starts already focused. This failure of newly promised navigation arises in the new routing, and the base's missing focused-photo navigation is the issue being addressed. Both existing unresolved threads identify the same finding. [First thread](https://github.com/storytold/lightcraft/pull/7033#discussion_r5062525979) · [Duplicate thread](https://github.com/storytold/lightcraft/pull/7033#discussion_r5064885335) · [Grid focus record](https://github.com/storytold/lightcraft/blob/43bb6fc0954fbfdd1c20f79b52abffc1ab005cf1/crates/ui-egui/src/panels/grid.rs#L1209-L1256)

Read #5713 and #5837, followed the shortcut pass, Craft's focus and movement routing at the pinned dependency, the grid cell and Detail focus paths, and the keyboard/AccessKit and scrolling tests. #5837's Shift+Tab with no focus is explicitly left open. No human screen-reader or native-window verification.

CI on pinned head: [Linux gate](https://github.com/storytold/lightcraft/actions/runs/52000915072) and [SonarCloud](https://github.com/storytold/lightcraft/actions/runs/52000915017) passed. The [Windows workflow](https://github.com/storytold/lightcraft/actions/runs/52000915023) succeeded at scope selection and skipped the actual Windows gate. Nightly macOS skipped.

<!-- reviewer:radialmonster:7033:43bb6fc0954fbfdd1c20f79b52abffc1ab005cf1 -->


