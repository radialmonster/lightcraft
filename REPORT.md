Reviewed: d31f8724946fb2933629eaa34d9b57b278a08f35
Verdict: CLEAN

PR #5593, FINISH NOW scope: commit d31f87249 only (on 797527eef, judged CLEAN by the w1 review), answering
maintainer thread PRRT_kwDOU1ac_M7J6VKF (convert.rs:734: beach.png and beach.tif share one copy name and bytes).

Neighbour list (own, before the author's)
- edit_copy (convert.rs:666-673): owners now filtered; held set (convert.rs:674) still takes every record -> numbering unchanged.
- own_copy / reused_copy / stack_on_top: same inputs, fewer owners. stack.group (catalog stacks.rs:72) merges, never drops members.
- shares_export_name (convert.rs:754) new; only caller edit_copy. file_name_for (export/params.rs:728) is pure CPU.
- Callers of photo.editExternal: menus, CLI, control, MCP, batch Edit In -> same path. No signature/type change: nothing under cfg(windows/macos/wasm32).

Findings
None.

Root cause
Edit In treated "the record's file is spelled as this photo's export name" as proof the copy was made from this photo, but two originals with one stem (or a naming template) share that name. The catalog keeps no copy->original link except the stack Edit In makes, so the commit takes the stack as provenance and falls back to the name only when no other photo in the folder can have produced it. That removes the wrong inference at its source rather than adding a special case at a caller; a stored source reference would be cleaner but is a catalog format change, and the author lists it as a new issue.

Regression pass (d31f87249 vs 797527eef)
- No other photo in the folder renders to the name: owners unchanged, identical behaviour.
- Shared name, copy in this photo's stack: reused as before.
- Shared name, copy out of the stack (deleted, unstacked by hand, or an earlier stacking that failed): no longer reused; a new numbered copy is written, the old one keeps its name and file. Intended by the thread (skip ambiguous reuse); nothing is lost.
- Naming template where the copy itself renders to the same name (e.g. {title}-Edit): counted as shared, so an unstacked legacy copy is not reused. Extra copy, no loss.

Asked-for checks
- Hand-joined stack (beach.png, beach.tif and beach.png's copy in ONE stack; probe test, not committed): Edit In on beach.tif with identical render reuses beach.png's copy (id 3) and the stack keeps all three (order [copy, tif, png]). The person joined them; the copy holds exactly beach.tif's render; editor saves change its bytes so it is never reused over later edits. No loss: note only (see Notes).
- Cost: shares_export_name walks the whole catalog (not only the folder) and expands the naming template per photo (a Photo clone each when a creator override is set); a disk call (same_file on both folder spellings) only for photos whose export name matches and whose folder is spelled differently, not cached per spelling. It runs even when no record has an owner. In a library of many thousand photos this is milliseconds of CPU beside a full TIFF render and write on the same call; on a slow share it costs a few stats per same-stem photo in another folder (camera counters that wrap, IMG_0001 in many folders). Not a freeze in ordinary use; follow-up below.

Notes
- docs/whats-new.md bullet and the PR text say Edit In on one "never opens the other's" copy; in a stack the person joined by hand it does (as the reply correctly says: "in this photo's stack"). Suggest: "...never opens the other's unless you stacked them together".
- Reply text checked against code: true (stack, else no other photo in the folder with that copy name; test name exists and covers the legacy unstacked case).

New issues
- Edit In's shared-name check scans the whole library and probes folders per match. What a person does: Edit In in a large library with many same-named originals in other folders on a network share. What happens: one same_file call per such photo before the render is opened. Should: compute only when a record has an owner, compare folder spellings first and probe each spelling once (as edit_copy_records does). convert.rs:754. Main: no such check.
- (author's) Edit copies record no link to their original; a deleted copy of one of two same-name originals is never reused again. Main has none either.

Checks run (rustc 1.101.0 stable, after rustup update)
- cargo test -p lightcraft-engine --lib external_edit edit_copy: 23 passed at the head.
- New test reverted (convert.rs from 797527eef): fails (left == right, id 3 handed over), passes with the fix.
- Probe test for the hand-joined stack: as above, removed afterwards.
- cargo fmt -p lightcraft-engine --check: ok. clippy -p lightcraft-engine --all-targets -D warnings: ok.
Not run: full engine/workspace suites, cargo xtask ci, wasm check (no shared-target code beyond engine logic already checked by the author), other crates (unchanged).
