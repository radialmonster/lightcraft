# 5593-w5: Edit In reuses an edit copy by name and bytes alone (convert.rs:734)

Branch claude/5593-w5, head d31f87249, base 797527eef25c104a44f4c5397d58a3427b0fb97b (the PR head plus one commit; main not merged).

## Confirmed
New test external_edit_never_reuses_another_original_s_copy_with_the_same_name_and_bytes: beach.png and beach.tif
(same pixels) in one folder. On 797527eef it fails: Edit In on beach.tif returns beach.png's copy (id 3,
beach-Edit.tif) and stacks it on beach.tif.

## Root cause
Symptom: Edit In on beach.tif opens beach.png's copy and joins their stacks.
Why: own_copy (convert.rs:779) picks any record whose file holds the render's bytes.
Why does a record of the other photo get there: edit_copy_records (convert.rs:718) gives a record an owner
when its name is spelled as this photo's export name; two originals with one stem and different extensions
have one export name (beach-Edit.tif), so the name proves nothing about which original made it.
Why nothing better: the catalog and the copy file record no link from a copy to its original. The only
record is the stack Edit In puts the copy in (stack_on_top). A deleted copy leaves its stack.
Decision fixed: "spelled as this photo's export name" was treated as provenance. Now provenance is the
stack; without it, the name only counts when no other photo in the folder has that export name.
Other symptoms of the same cause, also fixed: a beach.png copy in Recently Deleted restored for beach.tif;
an export naming template ({title}-Edit etc.) giving two photos with different stems one name.
Earlier rounds (c1..w1) narrowed the same rule (bytes, then case-folded names, then exact spelling); each was a
name/bytes test. This change stops reading the name as ownership when the name is shared. Nothing new is stored:
a stored source reference (a field on Photo) would be the cleaner design but is a catalog format change, beyond
this round.

## What changed
- convert.rs edit_copy: after edit_copy_records, an owner is kept only if the copy is in this photo's stack, or
  no other photo in the folder renders to the same export name (new shares_export_name: any photo in the
  library or Recently Deleted, other than this one or virtual copies of its file, whose file_name_for folds
  to the same name, in the same folder by spelling or same-file). Records still hold their names either way,
  so the new render goes to a free name (beach-Edit-2.tif) and never joins stacks.
- Legacy copies made before this change: still stacked on their original -> reused; out of the stack, reused
  when only one original can have made them; otherwise a new copy is written.
- docs/whats-new.md: one bullet under "Edit In works again after your editor saved over the copy".

## Neighbour list
- edit_copy_records: unchanged, its other caller is its unit test (convert.rs:1591) -> covered, passes.
- own_copy / reused_copy: get the filtered owners -> changed by input only.
- Case-sensitive Beach.png/beach.png test: now also "shared"; copies are stacked -> still reused, passes.
- Virtual copies of the original: share its source, not counted as another original -> covered by the test.
- Batch Edit In (several ids, one undo): per photo, unaffected. Demo photos (dir param): same code path.
- CLI / control / MCP: all dispatch photo.editExternal -> same code. Web/wasm: compiles, no fs there.
- cfg(windows/macos/wasm32): no signature, type or field changed; nothing to search.
- Catalogs from older versions: nothing stored or read differently.

## Tests
- New test fails on 797527eef (left != right, the first photo's copy handed over); passes with the fix.
- Half-right versions tried: stack only (no shared-name fallback) -> 3 existing legacy tests fail; shared-name
  only (no stack exemption) -> new test and the case test fail; counting the photo's own virtual copies as
  another original -> new test fails (solo.png part, added for this).
## Checks run
- cargo fmt --check (engine): ok.
- clippy -D warnings --all-targets -p lightcraft-engine on rustc 1.101.0 stable: ok.
- cargo test -p lightcraft-engine --lib external_edit edit_copy: 23 passed.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok.
Not run: full engine/workspace test suite, cargo xtask ci, clippy for other crates (none changed).

## Reply (thread PRRT_kwDOU1ac_M7J6VKF, convert.rs:734)
Fixed: a copy is reused only when it is in this photo's stack, or, out of a stack, when no other photo in the
folder renders to the same edit copy name. beach.png and beach.tif now each get their own copy and their stacks
stay apart; the test external_edit_never_reuses_another_original_s_copy_with_the_same_name_and_bytes covers it,
including a legacy unstacked copy that is still reused when only one original can have made it.

## PR text that changes
Add: "Two photos in one folder whose edit copies get the same name (beach.png and beach.tif) each keep their own
copy: Edit In on one never opens the other's, even when the renders are identical, and never joins their stacks."

## New issues
- Edit copies record no link to their original (catalog field or file metadata). A deleted copy of one of two
  same-name originals is never reused again (a new copy is written). Main has no such link either.
  convert.rs edit_copy; expected: reuse via a stored source reference.
