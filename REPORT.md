# 1401-w3: import anyway also compares with library photos that have no stored hash

Branch claude/1401-w3, head 1491e2bbc0f146dd9fe5aa5beeadca09692207b3 = fb04e0c7c01d36aa9423c2fe7a1fec5e3c383bb4 plus
one commit. Base of the pull request: claude/main-1230 (13f7f1613). No merge of main.

## Root cause
Symptom (review of 1401-w2, finding 1): a library photo P whose record has no content hash, and whose file now has
photo A's bytes, is imported a second time when its file is chosen through a linked folder (two photos, one file,
one sidecar).
Why: `Anyway::lets_in` (import/anyway.rs) compared the chosen file by `same_file_identity` only with the files in
`Anyway::library`, which `note_library` fills from the STORED hash. A record with no hash is never in any content
group, so no rule could compare it. The safety rule depended on a catalog fact (the stored hash) instead of covering
every record that can hold this content. For records with no hash, the job already has the right set: `unhashed`
(job.rs, filled in `look_up_library`, used by `unhashed_duplicate`), originals with no hash by file size, capped at
MAX_UNHASHED_SAME_SIZE. A file can only be P's file if its size is P's recorded size (for a correct record), so that
list is exactly the candidates.
Fix: `lets_in` takes those same-size files (`ImportJob::unhashed_files`) and requires `Some(false)` against each,
as for the hashed group. A group over the cap (`None`: the list may be cut short, the same limit
`unhashed_duplicate` uses) refuses the chosen file: safe, it stays a duplicate. wasm: an empty list (identity is
`None` there anyway, so nothing is let in).
Not fixed, as decided: a record with an OUTDATED hash (or outdated size) is the accepted limit, as on main without
any tick (#6158). Said once in each of whats-new, types.rs, specs.rs and the MCP description.
Other symptoms of the same cause: the same file reached by another spelling or mount, or a hard link, to an
unhashed record: all go through the same list now. The case where the chosen file matches P itself via
`unhashed_duplicate` was already refused (P is in no content group, so `matched` is false); unchanged.

## What changed (non-test: 35 added, 16 removed; test 30)
- import/anyway.rs: `lets_in(.., unhashed: Option<&[(PhotoId, String)]>)`; `None` refuses; the list joins the files
  compared by identity.
- import/job.rs: `unhashed_files(size)` reads the existing `unhashed` map (no new state, no new disk read: identity
  is only stat'ed for chosen files, as before); the one caller passes it.
- Wording in docs/whats-new.md, import/types.rs, cmd/library/specs.rs, mcp/tools.rs: "a library photo's own file under
  another name stays a duplicate, unless the library's record of that photo is out of date".
- The refused file's duplicate entry still gives no extra reason (would cost more than two lines: left out).
Neighbours: `lets_in` has one caller (job.rs). No cfg(windows/macos) code; the wasm path is cfg'd and checked. Without
`importAnyway`, `chose` is false before anything is read, so nothing differs from main or from w2.

## Test
tests/import_anyway.rs `a_library_photos_file_with_no_stored_hash_stays_a_duplicate_under_another_name` (unix): P's
record gets content_hash None and A's bytes; `link/p.png` (link -> other) chosen, add and move: not imported, duplicate
of A, P's file stays; a real copy of that size is still imported. Without the change (the unhashed list ignored) it
fails at the "imported 0" assert (imported a second time). Not tested: the over-cap refusal (17 unhashed files of one
size).

## Checks
- cargo +stable test (rustc 1.101.0) -p lightcraft-engine -p lightcraft-mcp --lib import: engine 654 ok (1 ignored),
  mcp 7 ok. Reverted run: the new test fails, the other 8 import_anyway tests pass.
- cargo +stable clippy -p lightcraft-engine -p lightcraft-mcp -p lightcraft --all-targets -D warnings: clean.
- cargo fmt --check: ok. cargo xtask wasm: ok (existing dead-code warnings only, none in the changed lines).
- Not run: full xtask ci, ui-egui tests (not changed), sync/missing/restore filters, Windows/macOS builds.

## Pull request text (both commits)
Title: Import a file anyway although the library has its content (engine, automation)

Part of #1401.

When a file's content is already in the library, import skips it as a duplicate, and there was no way to import it on
purpose. `library.import` and the MCP import tool now take `importAnyway`, a list of files to import anyway:
- each becomes a photo of its own, stored the way Photo > Duplicate stores a duplicate, so later imports still name the
  photo the library had;
- a Move copies such a file and keeps the original, and says so in `kept`;
- a file that is a library photo's own file under another name (a hard or symbolic link, a linked folder, another
  spelling of its path), or one that can't be told apart from it, stays a duplicate. This includes library photos
  that have no stored content hash, compared with the chosen file when their size matches. It is not caught when the
  library's record of that photo is out of date (its file was changed outside the app), as import without this
  option doesn't catch it either (#6158);
- a match in Recently Deleted follows the Recently Deleted choice as before.
Without `importAnyway` nothing changes, and no file is read for it. The import review's tick for this comes in a later
pull request.

Checks: clippy -D warnings --all-targets (Rust 1.101) on engine, mcp and the app; engine tests for import, sync, missing
and restore (sync, missing and restore on the first commit only); mcp tests; fmt; the wasm check. Not run: the full CI
and Windows/macOS builds.
