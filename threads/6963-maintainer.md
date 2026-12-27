## REVIEW wanikhawar 2026-12-27T16:18:40Z dce747f59
Review against `storytold/lightcraft:main@d646a0da8f67` at head `dce747f59ed5`.

**Verdict: resolve the release-note conflict and verify CI. Existing nonblocking edge is confirmed by the predicates.** Draft. Head `dce747f59ed55fb8405cbda62827c536d102ce96`; both merge base and GitHub PR base `ed3b2c0ff95b4599bfe36e74b00b2ce11476bda2`. Three files. GitHub reports DIRTY, and the only actual conflict is `docs/whats-new.md`.

- **P3 — A default window exactly matching one axis can still overlap the work area.** [crates/ui-egui/src/window_place.rs:439](https://github.com/storytold/lightcraft/blob/dce747f59ed55fb8405cbda62827c536d102ce96/crates/ui-egui/src/window_place.rs#L427-L451). For a first launch with 1600 × 1000 client points on a 2048 × 1000 monitor, `larger` is false and the two-axis `covers` test is false. The client can consume all monitor height even though taskbar and frame take some of it. The same boundary exists for a width-matching window with a side dock. Smallest extension is an either-axis near-edge condition limited to first launch, keeping the remembered-size rule. Preexisting and explicitly acknowledged by author; reported as a gap in the fix by the existing unresolved thread. [Existing thread](https://github.com/storytold/lightcraft/pull/6963#discussion_r5064879072)

The actual #2472 1366 × 768 case takes the new branch under ordinary scaling, and the tests cover clamped size, persistence, scaling and maximization. At a sufficiently high scale the application minimum still limits the available margin, which the docs acknowledge. #2472 discussion says the earlier #2174 solution did not land. No real desktop or taskbar verification.

Exact-head Actions query returned zero runs. The exact-head check-runs API showed only skipped CodeRabbit, and the commit-status API returned no statuses. Author-reported checks are not independently verified.

<!-- reviewer:radialmonster:6963:dce747f59ed55fb8405cbda62827c536d102ce96 -->


