# 6988-r1: review comments on PR #6988 (Edit In from the Flatpak, #4609)

Branch claude/6988-r1, head 74f99ee5c, base 1bf9db208 (PR #6988 head), one commit, not rebased.

## Decisions

1. editors.rs:119 / :80, host-start acknowledgement: real. flatpak-spawn returns before the host runs the program, so a non-executable AppImage read as opened. Fixed in the lookup: every host `find` adds `-print ! -executable -print` (listed twice = can't run; `-executable` uses the system's access check, so noexec mounts count). Such a file gives "isn't executable. Make it executable (chmod +x)"; a PATH search skips it to the next. Both open branches use what the lookup found. Nothing waits for the editor. Every other start failure (a broken AppImage, a missing FUSE) behaves as a direct native spawn does, which also returns once the program starts.
2. editors.rs:246, PATH before desktop entries: real. The PATH is now asked first and `cat` runs only when the PATH has no PhotoCraft. This matches native order and saves one host call in the PATH case, and costs one more when the PATH has none.
3. editors.rs:269, failed AppImage search read as missing: real. The search now starts at `/` with `-path / -prune` (so / is listed but not looked into) and returns Err when `/` is absent. A missing folder still lists the other's files.
4. editors.rs:365, link into sandbox /tmp: real. host_command also checks the canonical target (std::fs::canonicalize in the sandbox) against /tmp, /var/tmp and /app; the path itself is still forwarded as given when its target is host-visible. An unresolvable path is judged as written.
5. masking.rs:1970, compare paths: accepted. The test now compares sorted recorded paths with the copies' paths (deduplicated, more than one) and with the two original paths, after clearing between the two actions. The lookup counts are kept.

## Tests (each fails without its fix: mutated the code, ran, restored)
- in_a_flatpak_a_file_that_is_not_executable_is_told: fails with the `-executable` part dropped (fake host now looks for the literal flag, not the shared constant).
- in_a_flatpak_the_path_is_asked_before_desktop_entries: fails with a `cat` before the PATH lookup.
- in_a_flatpak_a_failed_appimage_search_is_not_a_missing_editor: fails without the `/` check.
- a_link_into_the_sandbox_is_not_handed_out: fails with the canonical check removed.
- several_photos_look_for_the_editor_once (strengthened): passes. There was no code bug to revert, so it has no failing-without-fix run.

## Checks
Ran: cargo fmt --all --check (clean). cargo test -p lightcraft --bin lightcraft editors (21 pass). RUST_TEST_THREADS=2 cargo test -p lightcraft-ui-egui --lib several_photos_look_for_the_editor_once (pass). cargo clippy -p lightcraft --all-targets -D warnings (clean). cargo clippy -p lightcraft -p lightcraft-ui-egui --all-targets -D warnings: only the 20 known drop_non_drop errors in ui-egui test files not touched here; none in changed files.
Not run: cargo xtask ci --quick, full ui-egui suite (out of memory here), wasm check (no shared code changed), a real Flatpak run. The `find` expressions were checked by hand with GNU find on this machine: double listing, `/` pruned, missing folder.

## Follow-ups
- None found beyond the threads.

## Replies (one per thread)

editors.rs:119: Fixed in 74f99ee5c without waiting for the editor. Every host `find` now also asks `-executable`, so a file the user can't run is reported at lookup ("isn't executable… chmod +x"), and a PATH search moves past it. Both branches use that lookup. Other start failures now behave like a native spawn, which also returns once started.

editors.rs:246: Agreed, fixed in 74f99ee5c. The host PATH is asked first; desktop entries are read only when it has no PhotoCraft, matching the native order. Test: in_a_flatpak_the_path_is_asked_before_desktop_entries.

editors.rs:269: Agreed, fixed in 74f99ee5c. The AppImage search starts at `/` with `-path / -prune` and an answer without `/` is a host that couldn't be asked. A missing folder still lists the other folder's matches. Test: in_a_flatpak_a_failed_appimage_search_is_not_a_missing_editor.

editors.rs:365: Agreed, fixed in 74f99ee5c. The canonical target, resolved in the sandbox, is also checked against /tmp, /var/tmp and /app. A link to a host-visible folder is still forwarded as given. Test: a_link_into_the_sandbox_is_not_handed_out.

masking.rs:1970: Done in 74f99ee5c. Edit In compares the recorded paths with the returned copies' paths, and Open Original with the two originals, each exactly once; the lookup counts stay.

## PR body changes
- Add to the behaviour description: "An editor file outside the sandbox that the user can't execute (a downloaded AppImage not yet marked executable) is reported with what to do. The PATH lookup skips it, as a shell would. The editor is never waited for."
- Lookup order sentence: "PhotoCraft's Flatpak, then the host PATH, then (only if the PATH has none) its desktop entries, then an AppImage."
- Next to "A flatpak-spawn that fails outright is reported as a host that couldn't be asked": add "at every step, the AppImage search included".
- Next to the sandbox-only paths: "also when a link leads there".
- Tests list: add the four new editors tests; say the multi-photo test checks which files opened.
- What's New line now mentions non-executable editors (docs/whats-new.md).
