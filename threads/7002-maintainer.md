## REVIEW wanikhawar 2026-12-27T16:18:52Z f46161944
Review against `storytold/lightcraft:main@d646a0da8f67` at head `f46161944d86`.

Reviewed head `f46161944d867f55712bbf3d5e51f18d991a1a6a`. GitHub-associated `main` SHA `2c204b43b745c69bb77b34519983d86bd25c3932`.

**Ready on code review. Mergeable.** No finding. Cap attribution is recorded on the recursion's request origin and emitted to `ui.inspect` as place/path. The UI waits for actual discovery, suppresses repeat notices for the same request and retains Local notices during save recovery. The prior mask-notice join now updates the recovery record. Existing capped-slot retention after collapsing an already admitted folder is disclosed and tracked in #7128. Checked overlapping places, independent admission, dismiss/reopen and save recovery tests. [issue #6269](https://github.com/storytold/lightcraft/issues/6269) · [issue #7128](https://github.com/storytold/lightcraft/issues/7128) · [crates/ui-egui/src/panels/left/local.rs:562](https://github.com/storytold/lightcraft/blob/f46161944d867f55712bbf3d5e51f18d991a1a6a/crates/ui-egui/src/panels/left/local.rs#L562) · [crates/ui-egui/src/panels/left/local.rs:1033](https://github.com/storytold/lightcraft/blob/f46161944d867f55712bbf3d5e51f18d991a1a6a/crates/ui-egui/src/panels/left/local.rs#L1033) · [crates/ui-egui/src/app.rs:1210](https://github.com/storytold/lightcraft/blob/f46161944d867f55712bbf3d5e51f18d991a1a6a/crates/ui-egui/src/app.rs#L1210) · [crates/ui-egui/src/panels/left/local.rs:2452](https://github.com/storytold/lightcraft/blob/f46161944d867f55712bbf3d5e51f18d991a1a6a/crates/ui-egui/src/panels/left/local.rs#L2452) · [crates/ui-egui/src/panels/left/local.rs:1615](https://github.com/storytold/lightcraft/blob/f46161944d867f55712bbf3d5e51f18d991a1a6a/crates/ui-egui/src/panels/left/local.rs#L1615) · [discussion](https://github.com/storytold/lightcraft/pull/7002#discussion_r5064879584).

Linux and Windows lint and four shards passed for this head. Linux checkout was `3e9a9e1fa1f99f23fecab19d1eb88859bfc3de19` against `9ec9a60371e75a0b60c5f9bf82d1d057d0085b4e`. [Linux CI](https://github.com/storytold/lightcraft/actions/runs/52076504310) · [Windows CI](https://github.com/storytold/lightcraft/actions/runs/52076504283).

<!-- reviewer:radialmonster:7002:f46161944d867f55712bbf3d5e51f18d991a1a6a -->


## COMMENT wanikhawar 2026-12-27T16:25:58Z
@autocraftbot review and merge

## COMMENT autocraft-bot[bot] 2026-12-27T16:26:15Z
_Automated reply_

@wanikhawar Approved for merge by wanikhawar if the full review finds no blocker; AutoCraft makes its fixes and merges on green CI.

