## REVIEW wanikhawar 2026-12-27T16:18:47Z 963e14358
Review against `storytold/lightcraft:main@d646a0da8f67` at head `963e143585df`.

**Verdict: no new code findings at the pinned head. Resolve the base conflict and rerun CI before merging.** Head `963e143585df2e6a6ab315141701ce86f8993379`; both merge base and GitHub PR base `47d9fef1ba0863ad34ed246e7f08b36e9cc82767`. Four files. GitHub reports DIRTY. Actual target simulation conflicts in `crates/engine/src/lightroom_catalog.rs`. The also-linked [#6885](https://github.com/storytold/lightcraft/pull/6885) is still open and modifies the same import area. It is additional coordination, separate from the actual target conflict.

Issue #6953's Exposure-then-Contrast case is covered by the shared edit predicate and staged state restoration. [edits_of_its_own and staged](https://github.com/storytold/lightcraft/blob/963e143585df2e6a6ab315141701ce86f8993379/crates/engine/src/lightroom_catalog.rs#L2373-L2447) · [Two edited rows against reimport](https://github.com/storytold/lightcraft/blob/963e143585df2e6a6ab315141701ce86f8993379/crates/engine/src/lightroom_catalog/tests.rs#L5441). Metadata still composes, the preset selection uses the record as made, and the camera fit occurs after packet metadata and before develop settings. The earlier rejected-profile issue has a specific regression test at tests.rs:5162 and the fix at lightroom_catalog.rs:1773–1781 and 2075–2101. The PR's settings-text policy counts nonempty malformed text as its own row, matching the existing library-photo behavior. The previously raised case is resolved and both fallback and no-fallback versions have coverage. The stated global-preset choice on a camera-unknown record is a design decision and is covered by tests, while the profile choice uses the later camera. No current unresolved threads.

CI on the pinned head: [Linux CI](https://github.com/storytold/lightcraft/actions/runs/52074441327), [Windows CI](https://github.com/storytold/lightcraft/actions/runs/52074441246) and [SonarCloud](https://github.com/storytold/lightcraft/actions/runs/52074441350) passed. Nightly macOS skipped. These runs predate the current conflicting integration.

<!-- reviewer:radialmonster:6980:963e143585df2e6a6ab315141701ce86f8993379 -->


