# 6935-w5 report

Branch claude/6935-w5, head 15ceb3c17, base df3125fc52f453aede286ddf3c296526ae7ea78a (PR head; no merge of main).

## Finding (PRRT_kwDOU1ac_M7J6VU7, disk.rs:519): confirmed
Test a_chosen_folder_replaced_after_its_look_is_not_read: look proves the chosen folder ours, then another library's folder (same key inside) is put at the path with no look in between. At df3125fc, `get` returned the replacement's picture (fails at tests.rs:2254).

## Root cause
- Symptom: a background read after a drive swap returns a thumbnail from the replacement.
- Why: `read`/`dims` gate only on `shut` (disk.rs:519, 590 at base).
- Why: `shut` (disk.rs:124 at base) is one bool meaning "the last look found the folder at this PATH ours"; it does not say WHICH folder was proven, so nothing can tell a read that the folder changed since.
- Root: the ownership proof was bound to the path, not to the folder. Same cause, other symptom: `dims` (size read, also used by the loupe's view_render_kept) reads the replacement the same way; fixed by the same change. Writes, prunes, clears and transfers were already not affected: they run a fresh look per change (`writable`, `may_go_on`).
- Earlier rounds fixed the change side by re-looking before each file; this round makes the read side impossible to get wrong without a per-read look: no proven identity means nothing is read, so the separate `shut` flag is removed rather than adding a check beside it.

## What changed (crates/preview/src/disk.rs)
- `Seen.proven: Option<(FolderId, created)>` replaces `shut: AtomicBool`. A look stores the folder identity read before and after the owner-file check (only when both match and the look found it Usable); otherwise None.
- `read` and `dims` take the proven identity, open the file, then check `identity(dir)` still equals it (`still_proven`); a mismatch is a miss. Library's own folder: unchanged, no check.
- `readable()` = own folder, or a proven identity exists (same meaning as before).
- Cost: per hit in a chosen folder, one identity read of the folder after the file is opened (folder_id + creation time: two metadata calls of the same path on Unix, canonicalize + metadata on Windows; normally answered from the attribute cache). Nothing on a miss, nothing for the library's own folder. Each look gains two identity reads. No lock is held across file-system work; no new work on the UI thread except as noted under New issues.

## Neighbour list
- get (read) / dims: changed. Old-name (.jpg) path: library folder only, not affected.
- look / make_claim: changed (stores identity); claim logic unchanged.
- writable, put, prune, size, clear, move_all/remove_all, take_over_old: not affected, they look per change.
- readable() callers: engine tests import.rs:4394, 11025 expect false before a look: still false (no proven identity).
- `shut` field: only in disk.rs (grepped whole repo, cfg(windows)/macos/wasm included); no signature changed. identity/folder_id have unix and non-unix arms, both unchanged.
- CLI/MCP/control/web worker: all reach the cache through the same DiskCache methods.

## Tests
- New: a_chosen_folder_replaced_after_its_look_is_not_read (replacement after a successful look, before the read; get and dims miss; folder put back is read again).
- Reverted disk.rs: fails (tests.rs:2254). Half-right (check in `read` only, not `dims`): fails (tests.rs:2255). Not tried as a test: a replacement between the two identity reads inside a look (no hook there).

## Checks
- cargo test -p lightcraft-preview --lib (RUST_TEST_THREADS=2): 72 passed.
- cargo fmt --check -p lightcraft-preview: ok.
- cargo +stable clippy -p lightcraft-preview --all-targets --all-features -D warnings, rustc 1.101.0: clean.
- cargo check -p lightcraft-preview --target wasm32-unknown-unknown: ok (one existing warning, pool.rs DROP_WAIT unused, also on base).
- Not run: engine/ui-egui tests and desktop clippy (only lightcraft-preview changed; its public API is unchanged), cargo xtask ci.

## Replies
PRRT_kwDOU1ac_M7J6VU7: A look now records the identity of the folder it proved ours, and every read or size read of a chosen folder checks, right after opening the file, that the folder at the path is still that one; a replacement is a miss. The new test swaps the folder after a successful look and before the first read.
PRRT_kwDOU1ac_M7Jf9kL: not part of this step (belongs to resolving the conflict with main); unchanged.

## PR text
No sentence of the PR body, docs or What's New becomes wrong.

## New issues
- Changes between a look and the file operation (get's unreadable-file removal and date touch, put): the look proves the path just before, but the change itself is not bound to that identity, so a swap in that small window could still touch the replacement. disk.rs get/put; main has no chosen folders.
- dims runs on the UI thread from the loupe each frame (ui-egui panels/detail.rs:1412 via session.rs:805): a file open and header read per frame on the cache drive, existing before this PR; this change adds one folder metadata look on a hit in a chosen folder.
