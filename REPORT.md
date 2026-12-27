Reviewed: a919b80f89fbd3d46f7a5ff6911017b9325a4074
Verdict: NOT CLEAN

Pull request #6988 (Edit In / Open Original from the Flatpak, #4609), whole diff against merge base 47d9fef1, newest commits fa24edd90 and a919b80f8 read with care.

Neighbour list (made before reading the author's report)
- Edit In (other editor, PhotoCraft) and Open Original from the menu, shortcut, context menu, control channel and MCP connect; native (Windows, macOS, Linux), Flatpak with an editor named, Flatpak with the system default, web (check_editor None), CLI/headless.
- The selection while the lookup runs: cleared, changed to other photos, active photo gone, photos removed (undo of import, remove), filter change.
- What the command does to the selection at the end (photo.editExternal selects its copies) when the user moved on meanwhile.
- The enabled rule of photo.editExternal (has_active) against pinned ids.
- Library switch during the lookup and during the start watch; same library reopened.
- The deferred control reply: exactly one answer, spawn failures, worker death.
- Save state: notSaved captured before the watch, a save that succeeds meanwhile.
- Two Edit Ins in a row (held shortcut, double click): two lookups, two sets of copies.
- Thread creation failures in run_until, watch_starts, tasks::spawn.
- Interface-thread work: openable/canonicalize, refuses(), Command::spawn.
- Docs: control-protocol, background-tasks, What's New, parity row.
The author's list covers all of these except what the end of the command does to a selection the user changed meanwhile (finding 2).

Findings
1. (Low, new behaviour this PR adds; the author lists it as a follow-up, which REVIEW.md does not allow for behaviour the PR adds) Edit In with pinned photos is refused when the active photo is gone at resume, though the pinned photos are all there.
   crates/ui-egui/src/menus/files.rs:57-59 (the Lookup branch of edit_in_inner, pin_targets/still_there) runs photo.editExternal with pinned ids, but the command's enabled rule is has_active (crates/engine/src/cmd/convert.rs:1235, explicit_targets false), so the selection at resume still decides.
   Scenario (confirmed by a probe test on this head): select two photos, call photo.editInExternal over control (answered pending), then library.select {ids: []} during the lookup. Result: "command `photo.editExternal` is not available right now: no photo selected", nothing copied. docs/control-protocol.md (the new sentence) promises "the photos are those selected when the command was asked for", and still_there's own doc says "the others go on". On main there is no window between asking and running.
   Fix: let the pinned call skip the selection rule, e.g. explicit_targets: true on photo.editExternal (edit_external already fails "no photo N" for a missing id) or check has_active only at ask time; add the cleared-selection case to an_editor_lookup_edits_only_the_photos_still_there (its removal case deliberately removes the non-active photo, so the test cannot see this).
2. (Low, mix-up of the user's later edits) When the lookup ends, photo.editExternal selects its copies, replacing whatever the user selected meanwhile.
   crates/ui-egui/src/menus/files.rs:59 -> edit_in_with -> photo.editExternal (engine: "select the copies"). Scenario (confirmed by the probe): select photo A, Edit In (pending), select photo C during the lookup; at resume the selection is the copy of A, not C. A culling user who presses a rating, flag, reject or Delete key right then applies it to the new copy instead of C. On main the copies were made in the same frame as the request, so the selection never moved under the user.
   Fix: in the resume, select the copies only if the selection is still the one pinned at ask time; otherwise restore the user's current selection after the command (or pass the engine a "don't select" option). Test: change the selection during the lookup and assert it is kept.

Nits
- Open Original with `ids` naming a photo removed during the lookup now drops it silently (originals_still_there, files.rs:393); main would list it in `skipped` as "no such photo". Listing it in skipped would keep the result complete.
- an_editor_lookup_edits_only_the_photos_still_there removes photos with catalog.apply(Op::RemovePhoto) directly, which skips the selection reconcile the real removal commands run; the test does not show what a real Remove or undo of an import does during the lookup.

Regression pass (inputs whose result differs from main, whole diff)
Native (no Flatpak), web, CLI:
- Edit In / Open Original: the editor is looked up once per action (Found::open / open_all -> open_in / open_all_in, same commands as main's open_with / open_all_with). Same result. Intended.
- control.rs: the three editor commands set reply_later; natively nothing takes it, so the reply is immediate as on main. Same.
- Open Original's toast now counts skipped originals and gives the first reason, and is shown as an error-style toast when any were skipped (native too). Intended by the P3 thread.
- Edit In's toast drops the notSaved problem when the library has been saved since (unsaved() None). Natively the report is built in the same frame, so unsaved() is still Some after a NotSaved persist (library.rs persist sets unsaved_error with the queued ops). Same.
- An Edit In that finishes after another library was opened (only reachable with a watch or lookup) tells nothing in the new window; the caller still gets one answer. Intended by the thread.
Flatpak, editor named:
- Lookup on a worker, activity row editorLookup, pending answer. Intended.
- Empty selection: refused at once with the engine's text. Same as main.
- Photos removed during the lookup: left out; with none, refused. Intended. Except finding 1 (active gone or selection cleared: all refused).
- Selection changed during the lookup: copies of the photos asked for (intended) but the selection is replaced (finding 2).
- Library switched during the lookup: nothing done, error answer, no toast. Intended.
- Thread creation failure in run_until: "couldn't be asked" instead of a panic. Intended.
- Named ids removed meanwhile (Open Original): silently left out (nit).
Flatpak, system default: answered at once as before. Same.

Earlier threads, checked at their root
- PRRT_kwDOU1ac_M7JKeKP (reaper spawn): settled; watch_starts and run_until both use Builder via SpawnThread; tests cover both failures.
- PRRT_kwDOU1ac_M7JKeKR (library switch): settled for both the lookup and the watch (look_up_then and EditInReport.finish / open_originals_with check library_generation; the reply is still sent).
- PRRT_kwDOU1ac_M7JKeKT (save recheck): settled (finish filters not_saved by unsaved()).
- PRRT_kwDOU1ac_M7JK9PS (lookup off the interface thread): settled for the host lookup; findings 1 and 2 are new cases this opens. The author's point 4 reply (canonicalize stays, openable already runs there on main) is true: originals() calls open_path::openable on the interface thread on main.
- PRRT_kwDOU1ac_M7JK9R- (skipped in the toast): settled (toast_originals).

Outside reader's pass: no new folder probe on the interface thread beyond main's; no success message after no work; reply built from the job's own state (library generation captured); no fixed waits that race (the fixed step loops in the test wait on a lookup blocked by a channel); thread names unique per job. Two lookups for one library can run at once (two presses), each making its own set of copies, as two presses do on main.

Hygiene: no CRLF; no scratch files; the vendor names in added lines are pre-existing lines moved or edited (counts unchanged vs main); docs match the code apart from finding 1's promise.

Checks run (head a919b80f, RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: clean for the PR's files (only my local probe test was unformatted; not pushed).
- cargo test -p lightcraft-ui-egui --lib with filters editor_lookup, edit_in, open_original, watched_start: 12 passed.
- Probe test (local only, not pushed) for findings 1 and 2: both reproduced as described.
- cargo test -p lightcraft --bin lightcraft editors: 29 passed.
Not run: clippy, wasm check, revert runs of the author's tests (the build alone took over 40 minutes here), the full ui-egui suite (runs out of memory), cargo xtask ci, a real Flatpak round trip.
