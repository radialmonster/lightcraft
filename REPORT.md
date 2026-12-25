Independent review: claude/6896-r2 (b63da2d77, one commit on 64758ee2a), for "Fixes #6896"

Verdict: NOT CLEAN (one medium finding; the Unix cases the PR tests are fixed)

Findings

1. Medium: a second name of the folder in use that same_file cannot see still deletes every preview, on Windows always and on Unix when the probe misses.
   crates/engine/src/cmd/previews.rs:1946-1970 (same_folder), crates/engine/src/smart.rs:823-838 (migrate).
   Scenario (Windows): previews kept in \\nas\photos\Previews; the user picks the same folder as \\192.168.1.5\photos\Previews (or \\nas.local\..., or a mapped letter where canonicalize does not return the same UNC spelling). same_file on non-Unix compares canonicalized paths, which differ; the probe is #[cfg(unix)] only, so same_folder is false. migrate then runs: for Move, dst is the preview itself, is_valid(dst) is true and src is removed; for Discard src is removed outright. Every preview is gone and counted as moved/deleted, exactly the #6896 failure.
   Scenario (Linux): the same NFS export mounted twice with nosharecache (different device numbers); the probe created through one mount can be hidden from the other by the directory attribute cache (acdirmin), so seen is false and the same loss follows.
   Root cause: migrate still treats "a complete file at dst" as "a second copy exists" and deletes src on the strength of an identity test that cannot be complete across platforms and mounts. Root-cause fix: make migrate prove the copy is separate without identity: rename src aside to a unique name inside `from`, then check dst (is_valid for Move, existence for Discard); if dst vanished it was the same file, so rename back and skip; otherwise delete the aside file (or move it). That covers links, case, `..`, UNC aliases and second mounts on every OS, and would let the probe in same_folder go (handled 0 then also tells the command it was the same folder).
   The PR body says the probe handles "a second mount" without saying it is Unix-only; it should say so if this stays.

Nits
- previews.rs:2001-2011: on the same-folder path an invalid `existing` (e.g. "foo") is accepted silently; main rejected it ("existing must be move, leave or discard"). Parse `existing` before the early return.
- previews.rs:1991: a link to (or `..` spelling of) the library's own Smart Previews folder is now saved as the default (custom false), not as the name the person chose. If they meant the link (to retarget it later), the setting no longer follows it, and it now follows the library if the library moves. Defensible, but it is a behaviour change main did not have; worth one sentence in the PR body.
- same_folder leaves a ".lightcraft-same-folder-*" file behind if the process dies between create and remove, and creates one in every chosen folder on another device (the common external-drive case), twice per change (against the default and against the current folder).

Questions the task asked
- Any way left to lose a complete smart preview: yes, finding 1 (Windows share aliases, Unix second mounts the probe misses). Links, hard links, letter case on case-insensitive volumes, `..`, bind mounts and linked shards are covered on Unix; links/junctions and case on Windows are covered through canonicalize.
- A folder choice main accepts that this refuses or handles worse: none refused. check_writable runs on both paths as on main; nested folders (library folder then Use Library Folder, a subfolder of the folder in use, one named like a shard) behave as on main (the nested test passes on main too). Handled differently: the two nits above (invalid `existing` accepted; a link to the default saved as the default).
- Could it be simpler: yes. The rename-aside check in migrate alone (about 15 lines, no cfg(unix), no probe) covers every alias, including the Discard case, and makes same_folder unnecessary; the command can keep a plain same_file test only to skip SMART_WRITE and the epoch bump.
- Merge with current upstream main (ee3ec8a06): merges cleanly (git merge-tree); smart_location and migrate are unchanged on main since 64758ee2a.

Other checks against the review list
- Callers/caches: no cache is keyed by the folder path in a way the rename-only path breaks; smart_availability re-probes; in-flight writers using the old name write into the same folder, so skipping the epoch bump there is safe. The settings toast with handled 0 reads "Smart previews folder changed", fine.
- Undo/sidecars/catalog/sync/MCP/CLI: not involved (a preference). Command help text updated. No new UI.
- Version numbers: none touched.
- Hygiene: no CRLF, no scratch files, no other vendors' names in new prose; whats-new entry present; commit message matches the diff.
- Tests assert relations (bytes kept, handled 0, custom flag); temp dirs are tag- and pid-named, no shared globals, ran at RUST_TEST_THREADS=2.

Out-of-scope follow-ups
- None beyond finding 1.

Checks run
- cargo fmt --check: ok.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: ok.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4087 passed, 0 failed, 12 ignored.
- Revert check: with previews.rs and smart.rs reset to 64758ee2a and the new tests kept, smart_previews_folder_chosen_again_by_another_name_keeps_its_previews and smart_previews_reached_through_a_link_are_never_removed fail (import.rs:3912); the nested test passes on main, as the PR says.
- cargo xtask wasm: ok (warnings only in files this branch does not touch).
- git merge-tree against upstream/main ee3ec8a06: clean.
Not run: full cargo xtask ci, ui-egui/mcp/cli suites, Windows and macOS legs (finding 1 is from reading safe_file::same_file's non-Unix branch, not from a Windows run), a real second-mount test.
