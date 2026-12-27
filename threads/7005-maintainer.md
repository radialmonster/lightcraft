## REVIEW wanikhawar 2026-12-27T16:18:54Z 3025035c9
Review against `storytold/lightcraft:main@d646a0da8f67` at head `3025035c9acf`.

Reviewed head `3025035c9acfd89ecc9e19364e8924468e9b0b2d`. GitHub-associated `main` SHA `93897c0cc83f3e20bd945591b3db792fff13d60b`.

**Ready on code review. Mergeable.** No current code finding. The earlier replacement-by-label issue is addressed by the per-photo mark written by the mask commands and read after Undo/Redo. The panel no longer trusts labels supplied to `develop.merge`. A drag accumulates whether its masks changed, including a replacement that ends with identical values, while an exposure-only drag preserves the mark. The position-shift and same-value recreation regressions from the earlier review are covered at this head. Auto Sync marks only the edited photo. Existing fold callers are import, sync and duplicate paths. [issue #6954](https://github.com/storytold/lightcraft/issues/6954) · [crates/ui-egui/src/panels/masking.rs:2424](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/ui-egui/src/panels/masking.rs#L2424) · [crates/engine/src/lib.rs:2498](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/engine/src/lib.rs#L2498) · [crates/engine/src/lib.rs:2821](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/engine/src/lib.rs#L2821) · [crates/ui-egui/src/tests/masking.rs:3699](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/ui-egui/src/tests/masking.rs#L3699) · [crates/ui-egui/src/tests/masking.rs:5764](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/ui-egui/src/tests/masking.rs#L5764) · [crates/ui-egui/src/tests/masking.rs:5813](https://github.com/storytold/lightcraft/blob/3025035c9acfd89ecc9e19364e8924468e9b0b2d/crates/ui-egui/src/tests/masking.rs#L5813).

GitHub's Files API lists 55 files using associated base `93897c0cc83f3e20bd945591b3db792fff13d60b`. I reproduced its complete path list and diff in `7005.github-snapshot.diff`. The live-main merge base is `51efa7e9b7cbe2e69a5a95d62014c6578d3c7dce` and the complete live-main PR diff is 10 files. The other 45 entered via upstream commits that are ancestors of live main. The nine non-merge commits unique to the PR are mask changes. This is a presentation difference caused by the base association, with no evidence of unrelated changes landing from the PR.

Exact-head CI is green on the historical generated merge checkout `9fa4929bcf722143eacf884f123f73b16917315c` against `5c895eda86239b2ffa5a8e7fd047f662e0b93899`. Linux lint and four shards passed. The Windows workflow completed with the Windows gate skipped. [Linux CI](https://github.com/storytold/lightcraft/actions/runs/52118771886) · [Windows scope](https://github.com/storytold/lightcraft/actions/runs/52118771773).

<!-- reviewer:radialmonster:7005:3025035c9acfd89ecc9e19364e8924468e9b0b2d -->


## COMMENT wanikhawar 2026-12-27T16:25:58Z
@autocraftbot review and merge

## COMMENT autocraft-bot[bot] 2026-12-27T16:26:20Z
_Automated reply_

@wanikhawar Approved for merge by wanikhawar if the full review finds no blocker; AutoCraft makes its fixes and merges on green CI.

