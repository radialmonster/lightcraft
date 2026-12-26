# PR 6988, round d1

Branch claude/6988-d1, head 5420a788b2a65f51e3a962fade0bdfc58e28bfb4, base (PR head) 3b225e90f1ac20abd53f5116e36d05e5b10f27eb. One commit, no merge with main (the conflict with main is still there).

## What changed, per finding

1. Host start that fails at once counted as opened (maintainer P2, bot Medium). Root cause: the `flatpak-spawn` child was dropped right after `spawn()`, and its exit status, which carries the host program's own status, was never read. Now `Found` (apps/lightcraft/src/editors.rs) keeps each host start's child and the files it was given. A new `FoundEditor::confirm` (crates/ui-egui/src/services.rs) hands back a closure that watches those children for up to 2 s (`watch_starts`). Edit In and Open Original (crates/ui-egui/src/menus/files.rs) run it with `tasks::spawn` on a worker, so the UI thread never waits. A child that exits non-zero in that window is reported: Edit In's `failed` and its toast; Open Original drops those files from `opened`, sets `failed`, and returns an error when none is left. A child that is still running, or exited with 0, counts as opened. It is never killed and has no `--watch-bus`, so the editor's life is not tied to LightCraft. A detached thread only reaps the helper when it ends. The window's own call returns `pending: true` and shows the toast when the watch ends. A control request is answered with the final result through `tasks.reply_later`, like Undo/Redo (crates/ui-egui/src/control.rs). The comment on `OnHost` is corrected. Native starts and the `open_with` fallback are unchanged.
2. One sandbox-only original stopped Open Original for the whole selection (bot Low). New `FoundEditor::refuses`; `Found` answers it with the same sandbox test `host_command` uses (`refused_on_host`). Open Original moves refused files into `skipped` with the reason, opens the rest in one start, and errors only when nothing is left.
3. A wrong full path answered with "give its full path" (bot Low). An absolute path that isn't a program file now gets "there is no program file <path> on this computer outside LightCraft's Flatpak sandbox: check the path in Settings → External Editing". A bare name keeps the old advice.
4. Manifests tied the permission to the updater alone (bot Low). Both manifests now say the permission is needed as long as either the updater or Edit In uses `flatpak-spawn --host`, and the later note names Edit In.

Docs: docs/control-protocol.md (when these three commands answer in the Flatpak, `pending`, `skipped`) and docs/whats-new.md (the #4609 entry).

## Tests

- editors::tests::in_a_flatpak_an_editor_that_fails_at_once_is_not_opened (new, unix). The fake host's lookup succeeds, and a stand-in helper exits 127. Both starts (open_all and open) are reported with their files. A helper that exits 0 counts as opened.
- editors::tests::an_editor_still_running_after_the_watch_runs_on (new, unix). A child still running at the end of the watch counts as opened and finishes its work afterwards (not killed).
- editors::tests::only_files_inside_the_sandbox_are_refused (new).
- editors::tests::in_a_flatpak_other_editors_are_found_on_the_host (extended: the two missing-editor messages).
- tests::masking::an_editor_that_fails_after_its_start_is_not_counted_as_opened (new, ui-egui). The window's Edit In returns `pending` and frames run while the watch is held open. No "opened" toast appears before the outcome is known, and then the failure is toasted. A control Edit In is answered with `failed`. A control Open Original errors, and the refused original is never handed over. Once starts work, the other original opens and the refused one is in `skipped` with the reason.
- Fail without the fix: I disabled the watch (`watch_starts` returning nothing, and Edit In / Open Original ignoring `confirm`), rebuilt and ran the tests. in_a_flatpak_an_editor_that_fails_at_once_is_not_opened failed (editors.rs:1185) and an_editor_that_fails_after_its_start_is_not_counted_as_opened failed (masking.rs:2004). The fix was then restored.

## Checks

Run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: clean.
- lightcraft bin tests, filter `editors`: 26 passed.
- ui-egui lib tests, filters an_editor_that_fails, edit_in, several_photos, open_original, only_the_user (masking): 10 passed. Filters dng_redo, convert_to_dng, trash_files (other users of reply_later): 29 passed.
- clippy -D warnings: `-p lightcraft-ui-egui --lib` clean; `-p lightcraft --bins --tests` clean. `-p lightcraft-ui-egui --lib --tests` fails only on the known drop_non_drop errors in test files (20, none in files this change touches).
- cargo xtask wasm: passes. Its warnings are the same on the base, none in the touched files.

Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, a real Flatpak round trip (no Flatpak here).

## Thread replies

PRRT_kwDOU1ac_M7JIHyi: Each host start's `flatpak-spawn` is now kept and watched for up to 2 s on a worker. One that ends with an error is reported (Edit In `failed`, Open Original error), and one still running or ended with 0 counts as opened and is never killed. A control caller is answered once this is known, and the window's call returns `pending` and toasts the outcome. A test where lookup succeeds and the helper exits 127 covers it.
PRRT_kwDOU1ac_M7JIHyl: The found editor now says which files it refuses (`FoundEditor::refuses`). Open Original lists those in `skipped` with the reason and opens the others in one start, failing only when none is left. The UI test covers it.
PRRT_kwDOU1ac_M7JIHyn: An absolute path that isn't a program file now says so and asks to check the path in Settings → External Editing. A bare name keeps the full-path advice.
PRRT_kwDOU1ac_M7JIHyp: Both manifests now say the permission is needed while either the updater or Edit In uses `flatpak-spawn --host`, and the later note names Edit In.
REVIEW: The early host failure from the maintainer's P2 is now observed on a worker and reported, never counted as opened. The window never waits, and the editor is neither stopped nor tied to LightCraft. The branch still conflicts with main; that is left for the merge step.

## PR text

Add this paragraph to the body (I couldn't read the current body from here, so give the full text before posting):
"In the Flatpak, a start outside the sandbox is watched for up to 2 seconds on a worker. An editor that stops at once with an error (a script whose interpreter is missing, a program for another processor) is reported instead of counted as opened, while one still running, or one that handed the file to a window already open, counts as opened and runs on. Control requests for Edit In and Open Original are answered once this is known, and the window shows the result when it is. Open Original skips an original only the sandbox has, with the reason, and opens the others."
If the body says host starts can't be confirmed, or that `flatpak-spawn` reports only that it asked, remove that sentence. What's New is updated in the commit.

## Follow-ups

- crates/ui-egui/src/menus/files.rs: the `open_with` / `open_all_with` fallback (used only when `check_editor` returns no editor, which the desktop app never does) still starts host editors without watching. A future host whose check returns `None` in the Flatpak would count a failed start as opened.
- 2 s is a judgement call. An editor that exits non-zero on its own within 2 s of a normal start (for example after handing the file over) would be reported as not started. It has not been seen; worth knowing if reports come in.
