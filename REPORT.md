# #4609 report: Edit in PhotoCraft from the Flatpak

Branch claude/4609-flatpak, head 7bcf45797fe9a8fc4a884808b19f0e57ee091038, base upstream/main 86c879155efef27fc447d9636fcc93b71ad2043e. One commit.

## Root cause
find_photocraft (apps/lightcraft/src/editors.rs) looks on PATH, in XDG desktop-entry folders, in ~/Applications and
~/.local/bin, then runs `flatpak info`. Inside LightCraft's Flatpak all of these are the sandbox's own: PATH is
/app/bin:/usr/bin, XDG_DATA_HOME/XDG_DATA_DIRS point into the sandbox, home is not mounted, and there is no `flatpak`
program, so the spawn fails. The lookup can never succeed in the Flatpak, whatever way PhotoCraft is installed.
Which setups work today: LightCraft from .deb, .rpm, tarball or AppImage finds PhotoCraft installed any way
(PATH, desktop entry, AppImage, Flatpak via host `flatpak info`), which explains the Mint user it works for.
LightCraft as a Flatpak never finds it. The same applies to the editor set in Settings: Command::new("gimp") runs
inside the sandbox, where it doesn't exist.

Both manifests (source and the release bundle.yml, which packaging-lint keeps identical) grant
--talk-name=org.freedesktop.Flatpak, so flatpak-spawn --host is permitted. The release workflow builds the bundle
from bundle.yml (via craft-common-actions); it writes no other permissions.

## What changed
- In a Flatpak (/.flatpak-info exists), launcher() asks the host through `flatpak-spawn --host --directory=/`:
  `flatpak info ai.storyteller.photocraft` first (both installations; one call in the common case), then the host's
  `printenv`, `cat` of PhotoCraft's desktop entries in the host's XDG dirs, `find -L <candidates> -maxdepth 0 -type f`
  for the PATH and Exec programs, and `find` for AppImages in ~/Applications and ~/.local/bin (newest by version).
  All arguments, no shell; every find operand is an absolute path so none reads as an option.
- PhotoCraft's Flatpak is started as `flatpak-spawn --host flatpak run --file-forwarding ai.storyteller.photocraft @@ files @@`;
  host programs as `flatpak-spawn --host /abs/program files`.
- Settings editors and Open Original also go to the host, resolved there by name or absolute path; one that isn't found
  is an error (a relative path is refused).
- The edit copy is written next to the original (photo.editExternal). In the Flatpak that is Pictures, a
  document-portal folder (/run/user/UID/doc/...), or elsewhere in home: same path on the host, and `--file-forwarding`
  hands it to PhotoCraft's sandbox through the document portal. Paths only the sandbox has (/tmp, /var/tmp, /app) are
  refused with a message instead of starting an editor that can't open them.
- The whole host lookup has a 3 s budget; a host command still running is killed and the lookup reports that the
  computer couldn't be asked, stopping at the first unanswered question.
- Outside a Flatpak nothing changes (the new branch is taken only when /.flatpak-info exists).
- Docs: What's New entry, parity row LR-EXP-PSD, manifest comments and install.md now say Edit In uses the permission too.

## Tests
New in apps/lightcraft/src/editors.rs, with a fake host runner (files, env, desktop entries; records commands):
in_a_flatpak_photocraft_is_found_outside_the_sandbox, in_a_flatpak_the_other_installs_are_found_on_the_host,
an_unreachable_host_is_reported_not_waited_on, in_a_flatpak_other_editors_are_found_on_the_host,
a_file_inside_the_sandbox_is_not_handed_out, a_host_command_that_hangs_is_given_up (real `sleep`, killed at deadline).
Against the old code they don't compile (the host lookup didn't exist). Mutation check: starting via `flatpak` instead of
`flatpak-spawn --host`, dropping the /tmp refusal, and stopping after `flatpak info` made 3 tests fail; restored, all pass.

Real flatpak-spawn: flatpak 1.14.6 and flatpak-xdg-utils installed here; under a D-Bus session with the real
flatpak-session-helper, a temporary (uncommitted) test ran the real run_on_host: it found a PhotoCraft AppImage in
~/Applications, resolved and started /usr/bin/touch with a file name containing spaces and &, reported a missing editor,
and gave up on a hanging `sleep 30` after 0.5 s. This ran flatpak-spawn on the host, not inside a sandbox: Flathub is
blocked here, so no runtime could be installed, and the following were NOT tried: running inside a real LightCraft
Flatpak, flatpak-spawn being present in org.freedesktop.Platform 25.08 (expected from freedesktop-sdk's
flatpak-xdg-utils, and the shared updater already relies on it, but not checked), `flatpak run --file-forwarding`
with a real PhotoCraft Flatpak, and forwarding a document-portal path to it.

## Checks
Ran and passed: cargo fmt --all --check; cargo clippy -p lightcraft --all-targets -D warnings; cargo test -p lightcraft
--bin lightcraft at RUST_TEST_THREADS=2 (201 passed); cargo xtask layers, assets, roots, parity;
packaging/check-app-specific.sh. Not run: cargo xtask ci (full or --quick), wasm (no shared crate changed), other crates
(none changed). Only apps/lightcraft changed code.

## Follow-ups
- Edit In checks the editor on the UI thread (crates/ui-egui/src/menus/files.rs:290 and :439), and open_with looks it up
  again per copy (files.rs:326, up to 50 copies). In the Flatpak each lookup is a few host round trips (bounded by the
  3 s budget); a slow host could stall the window for that long. Doing the check on a worker would need a ui-egui change.
- A Settings editor that is itself a Flatpak app id can't be named; only host programs are.
- Reveal in file manager (apps/lightcraft/src/platform.rs xdg_open_dir) was not looked at for the Flatpak.

## Draft PR
Title: Edit In: find and start PhotoCraft and other editors from LightCraft's Flatpak

Body:
When LightCraft runs as a Flatpak, Edit in PhotoCraft always said PhotoCraft isn't installed: the lookup searched the
sandbox's own PATH, desktop entries and home folders and ran `flatpak info` inside it, where none of them exist.

Now, inside a Flatpak, LightCraft asks the computer outside it with `flatpak-spawn --host` (already permitted by
org.freedesktop.Flatpak in both manifests): PhotoCraft's Flatpak in either installation first, then the PATH, its desktop
entries and an AppImage, as natively. It starts PhotoCraft there, forwarding the edit copy into PhotoCraft's sandbox with
`--file-forwarding`. The editor set in Settings and Open Original are started outside the sandbox too, and one that isn't
there is reported. Arguments only, no shell. The lookup has a 3 s budget and reports a host that doesn't answer. Files
only the sandbox has (/tmp, /var/tmp, /app) are refused with why. Nothing changes outside a Flatpak.

Tests use a fake host runner for finding and command building; three of them fail with the key parts reverted. The real
flatpak-spawn and session helper were exercised on a normal Linux host (not inside a sandbox). Not tried: a real
LightCraft Flatpak, a real PhotoCraft Flatpak receiving a forwarded file, or a document-portal path; Flathub wasn't
reachable from the test machine.

Checks: fmt, clippy (lightcraft, all targets), lightcraft bin tests, xtask layers, assets, roots, parity.

Fixes #4609
