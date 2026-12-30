Reviewed: fb04e0c7c01d36aa9423c2fe7a1fec5e3c383bb4
Verdict: NOT CLEAN

Branch claude/1401-w2 (one commit) against claude/main-1230. First review; no earlier review findings to settle.

Neighbour list (mine): the job's duplicate decision (by_hash, own_deleted path match, unhashed_duplicate),
library photos without a stored hash or with an outdated one, Move/Place vs Copy, sidecars, commit reconcile and
owners, Copy as DNG (dng_origin, imported_raw_hash), Recently Deleted Restore/Fresh, undo, later imports and scans,
Reload from Disk, relink (missing.rs file_changed), MCP and command params, wasm. The author's list misses the
records without a hash or with an outdated hash; that is finding 1.

Regression pass (without importAnyway): note_library/note_arrived return at once, chose() is false, lets_in false,
the Move How and the batch_sidecars `known` filter are as on main, commit's anyway set is empty. No input gives a
different result from main; no new disk read. MCP forwards importAnyway only when given.

## Findings
1. Import anyway imports a library photo's own file a second time when that photo's stored hash is missing or out
   of date (import/anyway.rs:58-60, lets_in; fed by note_library, anyway.rs:37-40).
   The identity check covers only photos whose STORED hash is the chosen file's content. A photo P whose record has
   no hash (header-probed records, e.g. from a catalog import) or an outdated one (file saved over outside the app)
   is never compared. Steps: library has A (lib/a.png) and P (other/p.png); P's file now has A's bytes (edited
   outside, or P has no hash). The person imports other/p.png through a linked folder (link -> other), or another
   mount, and ticks it. Main refuses it as a duplicate of A. This branch imports it: two photos of one file, one XMP
   sidecar (link/p.xmp is other/p.xmp), so each photo's metadata writes overwrite the other's, and removing the new
   photo's file from disk removes P's file. Proved with scratch tests (not committed): stale hash -> imported [3];
   no hash (SetContent content_hash None) -> imported [3]; both "duplicate of 1" without importAnyway.
   For the no-hash case main is strictly safer: unhashed_duplicate (job.rs:2112) would name P and refuse it.
   Fix at the cause: the rule "never a library photo's file under another name" must not depend on the stored hash.
   When something is chosen, also compare identity with (a) the library photos with no stored hash (the job's
   `unhashed` candidates of the same size already exist) and (b) the library photos whose file has the same file
   name (case-insensitive; a linked folder, mount or other spelling keeps the name), and refuse a chosen file that
   has more than one hard link (`has_multiple_links`, on main) unless every library photo with that name/size is
   proved different. No whole-library disk read; only same-name photos are stat'ed. Add a test per case (stale hash
   through a linked folder, no hash, hard link to a stale record).

## Root cause
The PR's cause analysis is right: nothing in the job or the commit could carry "import this content duplicate", and
skipping reconcile plus the `:dup<id>` hash in commit_batch removes that cause rather than patching a caller. But its
safety rule finds "the same file" through the catalog's stored content hash, which is not a property of the file: a
record without a hash or with an outdated one escapes it. The fix is to find candidate records by what does not change
with the content (name, size, hard-link count) and decide with same_file_identity, as finding 1 says.

## Author's open point (settled by scratch test)
Reload from Disk (photo.reload) of an import-anyway photo replaces `<hash>:dup2` with the plain hash
(cmd/convert.rs:755 content_facts_op compares without stored_hash). The next import of another copy then names the
reloaded photo (existing 2) instead of the original (1). Main has the same for Photo > Duplicate (dup 3 -> plain hash,
next import names 3). Harm: the wrong photo is named as the match; no file or edit lost. Not a finding (main's code);
new issue below.

## New issues
- Reload from Disk drops a Duplicate's own content key. Photo > Duplicate, then Reload from Disk on the copy, then
  import another copy of the file: the import names the Duplicate, not the original. Should keep `:dup<id>` when the
  file's bytes equal the base hash. cmd/convert.rs:755 (and file_changed :1345, used by relink missing.rs:122/312/329,
  where a Duplicate's own file never counts as "unchanged"). Main has it.
- In a Move, a ticked file whose match is an earlier file of the same import that was already moved is refused
  (same_file_identity of the moved source is None) with no reason given. anyway.rs:59, job.rs prepare_files.
  By reading, not run. Safe; this branch only.
- A ticked file refused because a library photo's file is offline or unreadable (identity None) is reported as a
  plain duplicate, with no reason. Safe; this branch only.

## Notes
- PR text: true as far as checked, except the sentence "a file that is the library photo's own file under another
  name ... is never imported a second time" (and the same in whats-new.md, types.rs:105, specs.rs, the MCP
  description): false for records without a hash or with an outdated one until finding 1 is fixed.
- Copy as DNG: imported_raw_hash keeps first-wins (job.rs:1336), so a later raw import still names the original.
  Not tested with a raw.

## Checks
- cargo test -p lightcraft-engine --lib import (656 ok, 1 ignored), incl. the branch's 8 import_anyway tests.
- cargo test -p lightcraft-mcp --lib import_tool (3 ok).
- cargo fmt --check: ok. clippy +stable (rustc 1.101.0) -D warnings --all-targets on lightcraft-engine and
  lightcraft-mcp: clean.
- Scratch tests (3, removed before clippy, not committed): stale sibling, unhashed sibling, reload of `:dup`.
- Not run: the app's clippy, ui-egui tests (not changed), the wasm check, sync/missing/restore filters, Windows/macOS.
