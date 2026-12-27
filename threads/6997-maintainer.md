## REVIEW wanikhawar 2026-12-27T16:18:48Z 2e77b66e1
Review against `storytold/lightcraft:main@d646a0da8f67` at head `2e77b66e1276`.

**Verdict.** Keep draft with the existing drag correction and conflict resolution.

- Head `2e77b66e1276d1d7e7a5a4dda5ae287621e31af1`. Base `main`, diff base `489f49f8bb39615c5d9ede8e7a6479fe72e65f4f`. Conflicts in engine `cmd/film_defects.rs`, `cmd/query.rs`, and `media/source.rs`. [PR #6997](https://github.com/storytold/lightcraft/pull/6997) [Issue #2556](https://github.com/storytold/lightcraft/issues/2556)
- **P3, new, two duplicate unresolved threads.** `crates/ui-egui/src/panels/detail/retouch.rs:153`. After a refused pin move, reverse the pointer to the last accepted location in one step. The combined movement is exactly zero and skips the assignment that clears `behind`. The next movement reuses the stale offset, so the pin can jump or an otherwise valid move can be refused. Keep the stationary-pointer check, but clear `behind` when a nonzero pointer step exactly cancels it. [Code](https://github.com/storytold/lightcraft/blob/2e77b66e1276d1d7e7a5a4dda5ae287621e31af1/crates/ui-egui/src/panels/detail/retouch.rs#L144) [CodeRabbit thread](https://github.com/storytold/lightcraft/pull/6997#discussion_r5064672974) [Maintainer duplicate](https://github.com/storytold/lightcraft/pull/6997#discussion_r5064879571)
- Area admission uses an ordered prefix and the catalog's dimensions and lens facts in the renderer and caller paths. Tests cover a different decoded lens, a web wire round trip and whole-or-none long film-defect additions. The point count per stroke remains unbounded as stated, and #2556's other mask/resource limits are outside this change. The current base is at render-cache 106, but #6941 and #7013 propose 107 too. Allocate a fresh value if either lands first. [Basis](https://github.com/storytold/lightcraft/blob/2e77b66e1276d1d7e7a5a4dda5ae287621e31af1/crates/pipeline/src/spots.rs#L772) [Render application](https://github.com/storytold/lightcraft/blob/2e77b66e1276d1d7e7a5a4dda5ae287621e31af1/crates/pipeline/src/lib.rs#L689) [Cache version](https://github.com/storytold/lightcraft/blob/2e77b66e1276d1d7e7a5a4dda5ae287621e31af1/crates/engine/src/media/source.rs#L29)
- **CI.** CodeRabbit succeeded. No pinned Actions workflow or other status upstream, and no pinned fork workflow. No GPU validation observed.

<!-- reviewer:radialmonster:6997:2e77b66e1276d1d7e7a5a4dda5ae287621e31af1 -->


