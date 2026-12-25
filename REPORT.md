Independent review: claude/6896-smart-folder at 8fd61a26b (on upstream main cc9751147), for a new PR "Fixes #6896"

Verdict: NOT CLEAN

The core fix is right and its tests are good: the folder in use chosen again by another name now only saves the name,
and migrate never removes a preview that is its own destination. The three new engine tests fail on main (run
reverted, below). One addition goes beyond the issue and takes away something main does safely.

Findings, most severe first

1. crates/engine/src/cmd/previews.rs:1981-1987 (the `within` refusal). A folder inside the one in use is now refused,
   which also refuses "Use Library Folder" whenever the folder in use holds `<library>/Smart Previews`.
   Scenario (run here, a scratch test on both trees): choose the library folder itself as the Smart Previews folder
   (accepted, 2 previews moved), then click Use Library Folder: the branch answers "<library>/Smart Previews is
   inside the smart previews folder in use (<library>): choose a folder outside it", so the reset button always
   fails. Choosing a subfolder of the folder in use (`<in use>/sub`, or one named like a shard, `<in use>/ab`) is
   refused the same way. On main all four steps kept every preview byte for byte (sub, ab, library folder, reset).
   migrate lists the files before it moves any, and with this branch's same_file guard a preview that is its own
   destination is kept, so nothing is left for the refusal to protect.
   Fix: drop the refusal and `folder::within`. The test smart_previews_folder_inside_the_one_in_use_is_refused,
   the whats-new line and the draft PR bullet would go too. It fails on main only because main does not refuse;
   main loses nothing there.

2. crates/engine/src/cmd/previews.rs:1970-1978 (the rename-only branch). It saves the new name before
   check_writable runs. same_file matches device and inode, so a read-only name for the folder in use (Linux
   `mount --bind -o ro <in use> /mnt/ro`) is accepted and saved. After that, every Build Smart Previews fails to
   write. On main, check_writable refused that path with "is not writable". Fix: run
   crate::smart::check_writable(&new_dir) before saving the name. I found this by reading the code; I could not
   make a bind mount here to run it.

3. crates/preview/src/folder.rs:28-37 duplicates lightcraft_catalog::safe_file::same_file (catalog
   safe_file.rs:1018). The engine already uses catalog's safe_file in migrate. The catalog function is also
   stronger on Windows: it compares the volume serial number and file index, where the new one compares
   canonical paths only, so a hard-linked .lcsp is "not the same" there. The data survives as the other link,
   but the result is wrong. Fix: use the catalog function, and keep only the probe for the second-mount case,
   next to its single caller in engine/smart.rs. The module doc's "the thumbnail cache can share it" names no
   current user.

Could the same result be had more simply: yes. The whole fix is three pieces: compare the two folders by identity
(catalog same_file, plus the probe for a second mount) and only save the name when they match; treat the library's
own folder by another name as the default; and skip a src that same_file says is its dst in migrate. No new
module, no `within`, no refusal.

Nits
- folder.rs:39-41: the doc says the probe is made "when the numbers differ", but the code probes whenever same_file
  is false, even on one device where a different inode already proves two folders. That means up to 3 probe-file
  create/delete pairs in user folders per change. On Unix, skip the probe when the st_dev values are equal.
- With a linked shard and Move, migrate counts the previews as moved (handled 2), so the toast says "moved 2"
  although nothing moved.
- Draft PR text vs diff: it matches the diff, except that "choosing a folder that holds the one in use moves the
  previews up" is presented as new; main already did that. The draft lists junctions and second mounts among
  the fixed cases, but the tests cover links, a link to the library, `..` and a linked shard only. The letter-case
  case is untested on Linux.

Out-of-scope follow-ups
- None found. No other command moves a user-chosen folder's contents (grep of cmd/*.rs for location commands).

Checks run (in a worktree of the branch, RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-preview -p lightcraft-engine --all-targets -D warnings: ok.
- cargo test -p lightcraft-preview --lib: 44 passed. cargo test -p lightcraft-engine --lib: 4076 passed, 0 failed,
  12 ignored.
- Revert check: with engine cmd/previews.rs and smart.rs reset to main, the three new engine tests fail. Two lose
  the previews (smart_bytes empty); the inside test fails because main does not refuse.
- Scratch test, removed afterwards: subfolder, shard-named subfolder, library folder, then reset. Main keeps every
  preview and accepts all four; the branch refuses the subfolders and the reset.
- cargo xtask layers, roots, assets, parity: ok.
- cargo xtask wasm: ok (after adding the wasm32 target; its warnings are older ones, none in the changed files).
- No CRLF; no other vendors' names in new prose or the commit message.
Not run: ui-egui, mcp and cli tests; Windows and macOS legs; a real second mount or bind mount (needs privileges
not used here); full `cargo xtask ci`.
