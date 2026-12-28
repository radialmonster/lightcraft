Reviewed: 6240c0c41840eebea08caaaad4312f717a8e6798
Verdict: CLEAN

# Review 6988-w1 (PR #6988, one commit 6240c0c41 on 16396ddee)

Judged only commit 6240c0c41 against thread PRRT_kwDOU1ac_M7Jf9eg (files.rs:322, explicit Edit In ids not checked again after a pending editor lookup).

## Root cause
On resume after the editor lookup, the "left the library meanwhile" check (`still_there`) ran only for ids taken from the selection, because `pin_targets` returned `pinned = false` for named calls, so a named id that left reached `photo.editExternal`, which stops at the first failure and, with no copy made yet, fails the whole call. The commit removes that gate: `pin_targets` always writes `ids` and records which were in the catalog when asked (`Pinned.there`), and `still_there` always runs, dropping only ids that were there then and are gone now (files.rs:344-378). That is the cause, not a symptom: one rule for both sources, and `named` only decides whether the dropped ids are reported in `notMade`; ids never in the library still reach the engine and fail as on the base.

## Neighbour list (mine)
- Selection-based Edit In with lookup: `Session::selected()` (engine lib.rs:3920) already filters to catalog photos, so `there` == all ids; result identical to the base.
- Singular `id`: `ids` now written next to it; engine `targets` reads `ids` first (lib.rs:3906), same photo. Gone -> empty-target refusal (no notMade), as the docs say.
- Named ids never in the library: kept in `left`, engine fails "no photo N" as before.
- Duplicate named ids: `left` filters all copies of a gone id, engine dedupes, gone list deduped (HashSet) -> counted once.
- Engine notMade (failure + unattempted `{id}` entries) merged; gone appended after (files.rs:452-460). Toast `shortfall` (files.rs:467) uses the merged list: total = copies + notMade, first `error` wins (engine's if any). Correct counts.
- Engine error on the first survivor: Err returned, gone not mentioned. Same as other errors; acceptable.
- Lookup failed / library switched: `still_there` not reached (and_then / LIBRARY_CHANGED in look_up_then, files.rs:417). Unchanged.
- No lookup (None/Found): empty `gone`, unchanged.
- Undo of a removal during the wait: photo back in the catalog -> copied. Fine.
- Other systems: private fns in one file; grep finds no other uses, none under cfg(windows/macos/wasm32). Web/CLI/MCP headless have no lookup.

## Regression pass (this commit vs its base)
Differs only for an Edit In that waited for its editor, named photos, and at least one named photo left the library during the wait: base = error "no photo A" (or a later notMade "no photo"), now survivors copied + gone in notMade, none left -> "no photo selected" refusal. Intended by the thread. Selection calls, calls without lookup, never-existing ids: same result.

## Findings
None.

## Reply text check
The reply for PRRT_kwDOU1ac_M7Jf9eg is true of the code (survivors copied, gone in notMade with a reason, none left -> refused as with none). The docs sentence (control-protocol.md:61) is accurate: only `ids` can yield a notMade entry; a single `id` gone is the refusal.

## Notes
- The new reason string "the photo left the library while the editor was looked for" (files.rs:456) is shown in the toast through `{e}`; like the engine's own errors it is not an i18n key. Not blocking.
- `left` uses `gone.contains` (O(n*m)); n is capped at 50 by the engine afterwards only, but m (gone) is tiny in practice. Not blocking.
- The author reports a force push of their own new lane branch (to keep it one commit); process note only.

## New issues
None.

## Checks
- cargo fmt --all --check (rustc 1.101.0 toolchain): clean.
- cargo +stable (1.101.0) clippy -p lightcraft-ui-egui --all-targets -D warnings: clean, exit 0 (the author's 1.98.1 drop_non_drop errors do not appear on 1.101.0; no base comparison needed).
- RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib -- an_editor_lookup edit_in open_original: 13 passed.
- files.rs reverted to 16396ddee: an_editor_lookup_edits_only_the_photos_still_there and an_editor_lookup_leaves_what_the_user_did_meanwhile FAIL (masking.rs:2395, 2810); restored.
- Diff hygiene: no CRLF, no vendor names.
- Not run: full ui-egui suite (OOM here), engine tests (engine unchanged), wasm check (no shared code changed), desktop app clippy (crate unchanged), Windows/macOS builds.
