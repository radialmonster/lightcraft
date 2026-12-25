# #6896 r3: Smart Previews never removed until a second copy is proved

Branch: claude/6896-r3, head 2fe2c81ac973226178cabfd1019c6df9ae465849 (one commit)
Base: upstream/main 9f3f661980947282fc26f6501bff57c204e2c236. Built on claude/6896-r2 (b63da2d77), cherry-picked clean, then reworked.

Root cause
smart::migrate took "a complete file at the destination" as "a second copy exists" and removed the source (Move),
or removed the source outright (Delete). When the new folder is the folder in use under another name, the file at
the destination is the preview itself. r2 guarded this with identity tests (same_file plus a Unix-only probe), which
can't recognise every second name (a share under another host name, a second mount, attribute caches).

What changed
- smart.rs: migrate removes a preview only through remove_if_second_copy: if no file exists at the destination
  (for Delete also at the path where the old folder's own layout would show it in the new one), a plain delete; else
  rename the preview to <name>.aside in its own folder, open each destination path again (an open asks the server,
  where a cached status may not), and if one is gone it was the same file: rename back, keep, don't count. Otherwise
  delete the aside file (if that fails, rename back and report). A failed rename keeps the preview and is reported
  as before. The copy-then-delete fallback (rename across drives failed) goes through the same check. No identity
  test, no cfg(unix).
- Crash between steps: *.lcsp.aside is not counted by files()/stats (neither layout matches), no clean-up deletes it,
  and migrate's own scan renames it back when its name is free (cheap: same directory walk).
- Cost: the extra rename+open runs only where a file exists at the destination (and for every file in the cross-drive
  copy fallback, which already reads and writes the whole file). Move to an empty folder and Delete with nothing at
  the destination cost one or two extra stats per file.
- cmd/previews.rs: probe file and same_folder removed; plain safe_file::same_file kept to skip migrate, the lock and
  the epoch bump when it recognises the folder. An invalid existing is refused before that return. The library's own
  folder by another name is saved by the chosen name (custom true), as on main; safe now that migrate can't lose it.
  Help text updated.
- docs/whats-new.md entry reworded.

Tests
- smart/tests.rs migrate_to_the_same_folder_by_another_name_keeps_every_preview (all platforms): migrate called
  directly with the folder as from/sub/.. (no identity test involved), Discard then Move, a valid sharded preview, a
  cut-short sharded one and a legacy one: count and bytes unchanged, sharded files byte for byte, nothing left aside.
- smart/tests.rs a_preview_left_aside_is_recovered_and_second_copies_still_go: an aside file isn't counted and is
  renamed back; a real second copy (separate folder) is still removed for Move, plain Delete still works.
- r2's three command tests kept; the "library folder by another name is the default" asserts changed to main's
  behaviour (custom true, chosen name).
- With remove_if_second_copy reduced to a plain delete (point 1 reverted), the alias test fails (smart/tests.rs:103)
  and smart_previews_reached_through_a_link_are_never_removed fails (import.rs:3993, linked shards); the rest pass
  (the other command tests are now covered by the same_file early return).

PR #6895 (b05df3d32)
git merge-tree with this head: no conflicts. Read the merged smart_location: the same_file return comes before the
per-folder locks; migrate runs under both locks. The merged tree was not compiled or tested.

Checks (RUST_TEST_THREADS=2)
Ran and passed: cargo fmt --all --check; cargo clippy -p lightcraft-engine --all-targets -D warnings; cargo test -p
lightcraft-engine --lib (4113 passed, 12 ignored); cargo xtask layers; cargo xtask wasm (after rustup target add
wasm32-unknown-unknown; warnings only in files not touched).
Not run: xtask ci --quick, roots, assets, parity; ui-egui, mcp, cli tests; Windows and macOS legs; a real network
share or second mount (the share case is covered only by the  alias test and by reading).

Follow-ups
- An aside file whose name was taken again (preview rebuilt after a crash) is left in place, uncounted; harmless.
- Earlier ones unchanged: import/job.rs:681 and import/commit.rs:262 (backup folder compared by path, a bind mount
  of the destination passes as a separate backup); cmd/browse.rs:352 (case-only rename is a string test).

Draft PR
Title: Smart Previews folder: never delete a preview the new folder holds only under another name

Body:
Fixes #6896

Choosing the Smart Previews folder already in use under another name (a link to it or to the library, a `..`
spelling, a share under another server name) deleted its previews: with Move them each preview found itself at the
destination and was removed as "already moved"; with Delete them the folder that stays in use was emptied.

- `smart::migrate` removes a preview from the old folder only once it has shown that the destination holds a
  separate copy, without testing folder identity: it renames the preview aside in its own folder and opens the
  destination again; if that is gone too, it was the same file, so it is renamed back and kept (not counted). The
  extra step runs only where a file exists at the destination. A failed rename keeps the preview and is reported. A
  preview a crash leaves aside (`*.lcsp.aside`) is not counted and is put back by the next folder change.
- `library.smartPreviewsLocation` still skips the move when the system recognises the same folder, and refuses an
  invalid `existing` first. The chosen name is saved as before.

Tested: migrate into the folder in use under a `..` name (Move and Delete, sharded, legacy and damaged previews: all
kept); a crash-left aside file is recovered; a real second copy is still removed; the command with a link to the
folder or the library, a `..` spelling, shards of a new folder linked to the ones in use, and nested folders. The
alias and linked-shard tests fail without the change in migrate.

Merges with #6895 without conflicts (not compiled merged).

Checks: fmt, clippy -D warnings --all-targets for lightcraft-engine, engine lib tests, xtask layers and wasm. Not run:
ui-egui, mcp and cli tests, the Windows and macOS legs, a real network share.
