# 6988-d5: Edit In from the Flatpak, review round on #6988

Branch: claude/6988-d5
Head: fa24edd90a9699aab22451d43de3ecdbd728a9cd (one commit)
Base: 5420a788b2a65f51e3a962fade0bdfc58e28bfb4 (fork fix/issue-4609, no merge of main)

## What changed, per finding

PRRT_kwDOU1ac_M7JK9PS (P2, discovery on the interface thread): valid. Root: `CheckEditorFn` returned the finished
editor, so the Flatpak host lookup (`launcher()` -> `host_launcher`, up to 3 s) ran inside `check` on the UI thread
for both Edit In and Open Original. Now `CheckEditorFn` returns `EditorCheck`: `Found(..)` (known now, as before) or
`Lookup(LookupEditor)`, a `Send` closure. The desktop `editors::check` returns `Lookup` when it runs in a Flatpak
and an editor is named (`check_in`), `Found` otherwise (native lookups are unchanged). `FoundEditor` is now `Send`.
In `menus/files.rs` a shared `look_up_then` runs the lookup as a task ("Looking for the editor"), answers
`{"app", "pending": true}` at once, and resumes Edit In (`edit_in_with`) or Open Original (`open_originals_with`)
with the editor it found. The control reply is taken once and handed to the resumed action, so a later start watch
answers it, otherwise `look_up_then` sends the final result: exactly one reply. Edit In's file settings and `app`
are fixed when it is asked for, and its photos too (`pin_targets` writes the selection into `ids`); Open Original
resolves its files before the lookup. No copy is made before the editor is found. If the task can't start, the
caller gets the error at once. A lookup that ends after another library was opened runs nothing and answers with
an error, without a toast.

PRRT_kwDOU1ac_M7JK9R- (P3, skipped originals not explained): valid. `toast_originals` now appends
"1 original skipped: <why>" or "<n> originals skipped; the first: <why>" and shows it as an error toast (kept up
longer), on the immediate and the watched path alike. The mixed-selection test asserts the message.

PRRT_kwDOU1ac_M7JKeKP (reaper thread): valid. `watch_starts` takes a `SpawnReaper`. Production uses
`thread::Builder::spawn` and ignores its error, so what the watch found is still returned and the editor runs on.

PRRT_kwDOU1ac_M7JKeKR (library switch while waiting): valid. `EditInReport` records the library generation, and
`finish` adds `failed` to the result but shows no toast and sets no `toast_once_saved` once another library is
open. The Open Original watch callback works the same way. Both still answer the control caller. The lookup stage
has the same guard (above).

PRRT_kwDOU1ac_M7JKeKT (save recovered meanwhile): valid. `EditInReport` keeps `not_saved` apart from the shortfall,
and `finish` includes it only while `session.unsaved()` is still `Some`. The copy and photo shortfall text is
unchanged. The result's `notSaved` still says what happened when the copy was made.

Docs: control-protocol.md (lookup on a worker, photos pinned, library switch, skipped count in the toast) and
the What's New entry.

## Tests (each run with its fix reverted)
- ui-egui `a_slow_editor_lookup_keeps_the_window_answering` (new): the lookup is held open while another control
  request is answered and changes the selection. The copy is of the photo selected when Edit In was asked for,
  there is one reply, and Open Original from the window answers pending, then toasts. A failing lookup makes no
  copy. A lookup that ends after a library switch opens nothing and shows no toast. With the lookup run on the UI
  thread (reverted), the test hangs: killed by a 120 s timeout.
- ui-egui `a_watched_start_tells_only_what_still_holds` (new): a save that recovers during the start watch is not
  shown again (failed with the filter reverted: the toast still had "saved in memory but not written to disk"). A
  library switch during the watch toasts nothing for Edit In or Open Original, and each caller gets one answer
  (failed with the generation checks reverted: "Couldn't open the editor: …" was toasted in the other library).
- ui-egui `an_editor_that_fails_after_its_start_is_not_counted_as_opened` (extended): the toast names
  DSC_0001.NEF and "1 original skipped … inside the sandbox" (failed with the skipped note reverted).
- lightcraft `a_reaper_that_cant_start_loses_nothing_the_watch_found` (new): with a reaper spawner that fails, the
  failed start is still returned and nothing panics. Not run reverted: the old code called `std::thread::spawn`
  directly, so the failure couldn't be injected. The seam is part of the fix.
- lightcraft `in_a_flatpak_the_editor_is_looked_for_later` (new): in a Flatpak a named editor gives `Lookup`;
  the system default, or any editor outside a Flatpak, gives `Found`.

## Checks
Run on the final code:
- `cargo test -p lightcraft-ui-egui -p lightcraft` with `RUST_TEST_THREADS=2`. The ui-egui lib tests filtered to
  editor, edit_in, open_original, watched_start and external: 139 passed, 0 failed, 1 ignored (the ignore was
  already there). The lightcraft bin tests filtered to editors: 28 passed.
- rustfmt --check on the touched files: clean.
- `cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins --tests -- -D warnings`: the only errors are the
  known `drop_non_drop` in ui-egui test files this change doesn't touch (icon_button_tests.rs,
  tests_text_button.rs and others). Rerun with `-A clippy::drop_non_drop`: clean.
- `cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui -p lightcraft-web`: clean.

Not run: the full ui-egui suite (runs out of memory here), `cargo xtask ci`, and a real Flatpak round trip
(no Flatpak host here). The lookup off the UI thread is tested only with stand-in editors.

## Replies
PRRT_kwDOU1ac_M7JKeKP: Fixed. The reaper thread now starts through thread::Builder, and a failed start is ignored, so the failures the watch found are still reported and the editor keeps running. A test with a failing spawner covers it.
PRRT_kwDOU1ac_M7JKeKR: Fixed. Edit In and Open Original record the library they ran in. When another library is open by the time the outcome is known, they show no toast and set no save notice, but still send the full result to the control caller. A lookup that is still running during the switch opens nothing and answers with an error.
PRRT_kwDOU1ac_M7JKeKT: Fixed. The save error is kept apart from the photo shortfall and shown only while the library is still unsaved, so a save that recovered during the wait is not reported again. The shortfall and copy errors are unchanged.
PRRT_kwDOU1ac_M7JK9PS: Fixed. In the Flatpak, the editor check returns the host lookup as a task that runs off the UI thread, and Edit In and Open Original continue with the editor it finds. A test holds the lookup open while another request is answered, and the control caller gets one final reply.
PRRT_kwDOU1ac_M7JK9R-: Fixed. The Open Original toast now says how many originals were skipped and gives the first reason. It stays up as long as an error toast, and the mixed-selection test checks the message.
REVIEW: Both maintainer points are fixed in this push: the Flatpak editor lookup runs off the UI thread for Edit In and Open Original, which go on with the editor it found and answer a control caller once, and the Open Original toast says how many originals were skipped and why. The three bot threads are fixed too: the reaper thread, a library switch while waiting, and a save that recovered meanwhile.

## PR body: sentences to add
- After the paragraph on the start watch: "In the Flatpak the editor itself is looked for on a worker, not the
  interface thread. Edit In and Open Original answer `pending` and go on with the editor found, using the photos
  selected when they were asked for. A control caller gets one final answer. If another library was opened
  meanwhile, nothing is opened and no toast is shown."
- "Open Original's message says how many originals were skipped and gives the first reason."

## Follow-ups
- Outside a Flatpak, `find_photocraft()` (apps/lightcraft/src/editors.rs, `launcher`) still runs on the UI
  thread. It only checks a few local paths, so it was left unchanged, but a hung network home folder could still
  stall it.
- crates/ui-egui/src/tasks.rs `poll`: if a task's worker dies, its control reply sender is dropped without an
  answer. This was already the case before this change.
