# Review of claude/4609-flatpak (7bcf45797, on main 86c879155) for #4609

Verdict: NOT CLEAN (one real defect: the interface stall grows with the number of photos).

## Findings

1. Edit In repeats the whole host lookup once per photo, on the UI thread.
   apps/lightcraft/src/editors.rs:40 (open_with calls launcher(app)) and :145-148 (each launcher()
   call starts a fresh 3 s budget); caller crates/ui-egui/src/menus/files.rs:290 (check) and :326
   (open_with once per copy), all synchronous in the UI command.
   Scenario: LightCraft Flatpak, 50 photos selected, Edit in PhotoCraft. The lookup runs 51 times:
   51 sequential `flatpak-spawn --host flatpak info` round trips with the PhotoCraft Flatpak
   installed, 5 x 51 = 255 (flatpak info, printenv, cat, find, find) with a PhotoCraft AppImage,
   2 x 51 for an editor named by bare name. On an ordinary host each round trip is a D-Bus call plus
   a process start on the host (flatpak info loads the installations), so the window freezes for
   seconds to tens of seconds; on a slow host the bound is 51 x 3 s (about 2.5 min), not the 3 s the
   commit, whats-new and draft PR promise. Natively find_photocraft is only file checks, so this
   cost is new. One photo: 2 lookups (check, then open_with), up to 6 s.
   Fix: resolve the launcher once per action (check returns it, or Edit In passes all copies to
   open_all_with, which already builds one host command for many paths), and/or run the lookup off
   the UI thread.

## Nits

- editors.rs:317 kills flatpak-spawn with SIGKILL, which flatpak-spawn cannot forward, and the
  command is spawned without --watch-bus, so the host-side program (e.g. a `find -L` stuck on a dead
  mount) lives on after the time limit; the reader thread then waits on it too. Send SIGTERM first
  (flatpak-spawn forwards it) or pass --watch-bus for lookups (not for the editor launch).
- editors.rs:274 ignores find's exit status by design, so a flatpak-spawn that fails outright (talk
  permission removed by an override) reports an absolute-path editor as "wasn't found on this
  computer" rather than "couldn't be asked". The PhotoCraft and bare-name paths do report it.
- Host PATH comes from `printenv` under the session helper (systemd user environment), which may lack
  a login shell's ~/.local/bin; non-UTF-8 PATH entries are lost through from_utf8_lossy. The paths
  themselves were already &str before this change.
- New tests name other vendors' products in fixture paths (/opt/dxo/photolab, gimp); use neutral names.

## What holds up (checked by reading)

- Flatpak vs others: /.flatpak-info exists only in Flatpak sandboxes, not Snap or toolbox/podman; the
  branch is cfg-gated to Linux/FreeBSD, so macOS and Windows and non-Flatpak Linux take the old path
  unchanged (all_command returns None only for the new variants, which only the Flatpak branch makes).
- Command lines: `flatpak-spawn --host --directory=/ CMD ARGS` and
  `flatpak run --file-forwarding ID @@ FILES @@` match the documented forms; arguments, no shell;
  copies are absolute (open_path::openable), so no leading dash and never a bare "@@"; spaces and
  ; are single arguments (tested). `flatpak info ID` checks all installations; exit status and stdout
  are kept apart.
- Paths: the manifests share only xdg-pictures plus portal grants; those paths and
  /run/user/UID/doc/ID/... are the same outside, and sandbox-only /tmp, /var/tmp, /app are refused.
  A drive or folder outside Pictures is only reachable through the portal. Whether `flatpak run
  --file-forwarding` re-exports a path that is already a document-portal path, and whether an atomic
  save from PhotoCraft lands back on the file LightCraft re-reads, is the same as the existing native
  Flatpak launcher and was not tested. If it doesn't come back, the -Edit copy simply stays unchanged
  (no data loss; LightCraft re-reads on focus).
- Settings/desktop entries: Edit In's `app` param is limited to the configured editor or PhotoCraft
  (files.rs:260), so the control channel/MCP cannot pick a host program; a settings file or desktop
  entry can now name a host program run outside the sandbox, but the manifest already grants
  org.freedesktop.Flatpak (arbitrary host commands), so the boundary was already gone; the install
  doc and manifest comments say so.

## Draft PR vs diff

Matches the diff, except "The lookup has a 3 s budget": it is per lookup and repeats per photo
(finding 1). `Fixes #4609` is not yet fair: no real LightCraft Flatpak, no PhotoCraft Flatpak
receiving a forwarded file and no portal path were tried. Use "Refs #4609" until one manual run in
a real sandbox, or keep Fixes with that run in the PR.

## Out of scope

None new.

## Checks

Ran (worktree at 7bcf45797): cargo fmt --check: ok. cargo clippy -p lightcraft --all-targets -D
warnings: ok. RUST_TEST_THREADS=2 cargo test -p lightcraft --bins: 201 passed. The editors tests
(16, incl. the 6 new) ten times at 2 threads: all passed every time. cargo xtask layers, assets,
roots, parity: ok. No CRLF; no scratch files.
Mutations (each restored after): dropping the /tmp refusal, ignoring `flatpak info`, taking the first
candidate without checking, and dropping the deadline kill each fail a new test. Removing the
in_flatpak branch in launcher() fails no test (wiring, acceptable under rule 27).
Not run: a real Flatpak sandbox (no flatpak, flatpak-spawn or bwrap here), the wasm check (no shared
code changed), the ui-egui suite (not changed), Windows/macOS builds (cfg-gated code, read only).
