# 6988-r2: second review round on PR #6988 (Edit In from the Flatpak, #4609)

Branch claude/6988-r2, head 90bccfa3b, base 74f99ee5c (claude/6988-r1, itself on PR head 1bf9db208). One commit, not rebased.

## Root cause (Windows CI, thread PRRT_kwDOU1ac_M7JDhVZ)
The lookup outside the sandbox built host paths with Path::join, which uses `\` when built for Windows. The host is always Linux, so on Windows the fake host was asked for `/usr/bin\photocraft` and `/home/sam/.local/share\applications\...`. The fault wasn't only in the two tests named: every host join had it (PATH folders, desktop-entry folders, AppImage folders).

## What changed (apps/lightcraft/src/editors.rs only)
- Host paths are now Strings joined and split at `/` only: new host_join and host_file_name. on_host_path, first_host_file, find_photocraft_on_host, OnHost and Launcher::HostProgram use them. desktop_entry_dirs returns POSIX strings (XDG is POSIX; the native caller joins the file name with Path as before).
- is_photocraft_appimage_name(&str) is split out so the host search judges names without Path.
- Tests made POSIX, not skipped: the fake host asserts no argument contains `\` and finds AppImage folders by splitting at `/`. The desktop-entry test compares strings (with a HOME that ends in a slash). The link test builds its sandbox target with a string, not Path::join.

## Tests
- Fail without the fix: there's no Windows machine here, so the Windows failure itself could not be reproduced. As a proxy, host_join was mutated to join with `\` (what Path::join gave on Windows): 6 tests fail (desktop_entries_give_their_program, in_a_flatpak_the_other_installs_are_found_on_the_host, in_a_flatpak_the_path_is_asked_before_desktop_entries, in_a_flatpak_a_file_that_is_not_executable_is_told, in_a_flatpak_other_editors_are_found_on_the_host, in_a_flatpak_a_failed_appimage_search_is_not_a_missing_editor). Restored: all pass.
- Review of 1bf9db208..74f99ee5c: no other mistakes found beyond the separator fault above. Re-read: the find expressions, the `/` answer mark, the canonical-target check and the stronger multi-photo test.

## Checks
Ran: cargo fmt --all --check (clean); cargo clippy -p lightcraft --all-targets -D warnings (clean); cargo test -p lightcraft --bin lightcraft at RUST_TEST_THREADS=2 (206 pass, 21 of them editors tests).
Not run: Windows tests (no Windows here; PR CI will run them), cargo xtask ci --quick, the ui-egui suite (not touched this round), the wasm check (no shared code changed), a real Flatpak portal round trip (no Flatpak here).

## Follow-ups
- A host whose `find` lacks `-executable` (busybox find) would read as "couldn't be asked" instead of as a missing editor: apps/lightcraft/src/editors.rs, LIST_TWICE_IF_NOT_EXECUTABLE. Unlikely on Flatpak hosts.
- The real portal round trip (thread PRRT_kwDOU1ac_M7JDhVa) still needs a manual run on a machine with both Flatpaks.

## Replies (one per thread)

PRRT_kwDOU1ac_M7JDJIn (editors.rs:119): Fixed in 74f99ee5c without waiting for the editor. Every host `find` also asks `-executable`, so a file the user can't run is reported at lookup ("isn't executable… chmod +x"), and a PATH search moves past it. Both open branches use that lookup.

PRRT_kwDOU1ac_M7JDJIo (editors.rs:246): Agreed, fixed in 74f99ee5c. The host PATH is asked first; desktop entries are read only when it has no PhotoCraft, matching the native order. Test: in_a_flatpak_the_path_is_asked_before_desktop_entries.

PRRT_kwDOU1ac_M7JDJIp (editors.rs:269): Agreed, fixed in 74f99ee5c. The AppImage search starts at `/` with `-path / -prune`; an answer without `/` is a host that couldn't be asked. A missing folder still lists the other's matches. Test: in_a_flatpak_a_failed_appimage_search_is_not_a_missing_editor.

PRRT_kwDOU1ac_M7JDJIr (editors.rs:365): Agreed, fixed in 74f99ee5c. The canonical target, resolved in the sandbox, is also checked against /tmp, /var/tmp and /app; a link to a host-visible folder is still forwarded as given. Test: a_link_into_the_sandbox_is_not_handed_out.

PRRT_kwDOU1ac_M7JDJIs (masking.rs:1970): Done in 74f99ee5c. Edit In compares the recorded paths with the returned copies' paths, and Open Original with the two originals, each exactly once; the lookup counts stay.

PRRT_kwDOU1ac_M7JDhVZ (editors.rs:729): Fixed in 90bccfa3b, not gated: the host is always Linux, so host paths are now strings joined at `/` on every system (PATH, desktop-entry and AppImage folders). The fake host rejects any `\`, and every test in the file was made POSIX.

PRRT_kwDOU1ac_M7JDhVa (editors.rs:721): Not run. No Flatpak was available, so the portal round trip (document-portal source, name with spaces, saved change seen) is untested; the tests check only the forwarding arguments. The PR text now says so, and a manual run is still needed.

## New PR body (full)

Fixes #4609

When LightCraft runs as a Flatpak, Edit in PhotoCraft always said PhotoCraft isn't installed. It looked on the sandbox's own PATH, desktop entries and home folders and ran `flatpak info` inside the sandbox, which has none of them.

What changes:
- LightCraft asks the computer outside its sandbox with `flatpak-spawn --host` (granted through org.freedesktop.Flatpak in both Flatpak manifests). Lookup order: PhotoCraft's Flatpak (user or system installation), then the host PATH, then (only if the PATH has none) its desktop entries, then an AppImage in ~/Applications or ~/.local/bin, the newest by version.
- PhotoCraft's Flatpak is started outside with the photo forwarded into its sandbox (`flatpak run --file-forwarding … @@ files @@`); any other program is started with the files as arguments. Arguments only, never a shell.
- The editor set in Settings ▸ External Editing and Open Original in Other Editor go the same way. A relative path there is refused; a name is looked up on the host PATH.
- An editor file outside the sandbox that the user can't execute (a downloaded AppImage not yet marked executable) is reported with what to do. The PATH lookup skips it, as a shell would. The editor is never waited for.
- The editor check hands what it found to the opening, so one Edit In or Open Original looks for the editor once, however many photos it opens; nothing is kept after the action.
- That lookup has a 3 second limit and stops at the first unanswered question. Lookups run with `--watch-bus`, so a host program killed at the limit ends outside too. A flatpak-spawn that fails outright is reported as a host that couldn't be asked, at every step including the AppImage search, never as a missing editor.
- Paths only the sandbox has (/tmp, /var/tmp, /app) are refused with why, also when a link leads there.
- Host paths are built with `/` on every system, since the host is always Linux.
- Nothing changes outside a Flatpak.

Tests:
- apps/lightcraft/src/editors.rs, against a fake host:
  - PhotoCraft's Flatpak is found with one question.
  - The PATH, desktop-entry and AppImage installs are found, and the PATH is asked before desktop entries.
  - A non-executable file is reported, and a PATH search skips it.
  - A failed AppImage search isn't read as a missing editor, and an unreachable host is reported without waiting.
  - Other editors are found by name and by path, and a failed flatpak-spawn is reported.
  - Sandbox-only files, and links into the sandbox, are refused.
  - A hanging host command is given up.
  - The fake host rejects any path that isn't POSIX.
- crates/ui-egui/src/tests/masking.rs: several photos look for the editor once, and the test checks which files opened, each exactly once.

Not tested: a real Flatpak round trip, that is, editing a copy in the PhotoCraft Flatpak from a packaged LightCraft Flatpak and seeing the saved change, with a document-portal source and a file name with spaces. No Flatpak was available; the tests check only the forwarding arguments.

Docs: What's New line; install guide note.
