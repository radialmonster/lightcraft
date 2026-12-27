Reviewed: 7f23cbabb2cd1c5f89cd901721e4e82614b76e47
Verdict: NOT CLEAN

Pull request #6988 (Edit In / Open Original from the Flatpak, #4609) as a whole at claude/6988-d7 against merge base 47d9fef1; newest commits 84a85e562 and 7f23cbabb read with care.

Neighbour list (made before reading the author's report)
- Edit In (other editor, PhotoCraft) and Open Original from menu, shortcut, grid context menu, control channel, MCP connect, headless MCP/CLI; native, Flatpak with an editor named, Flatpak system default, web (check_editor None).
- photo.editExternal's enabled rule now skipped for named ids (explicit_targets): every frontend calling it with ids/id/ids:[] and with or without a selection; trash in progress; journal replay.
- What happens to the session when the command selects the copies and the UI then puts the user's selection back: frame drawing, undo/redo, the command journal, run_command's bookkeeping on an active-photo change (previous_active, auto_version), waiting tasks started by execute (start_waiting).
- Selection meanwhile: unchanged, cleared, other photos, same photos other active, changed and changed back, active photo removed by Delete / undo of import.
- Library switch during the lookup and during the 2 s start watch; deferred control reply always exactly one.
- Save that recovers during the watch; toast_once_saved.
- Thread creation failure in watch_starts and run_until.
- Two Edit Ins during one lookup (repeat press).
- Docs: control-protocol, background tasks, What's New, parity row.
The author's list has all of these except run_command's active-change bookkeeping, which is where finding 1 lives.

Root cause
- Finding 1 of the d6 review (Edit In refused when the selection was cleared during the lookup): cause is that photo.editExternal checked the selection even when the call names its photos. explicit_targets: true removes it at the place every frontend goes through (Session::dispatch skips enabled() only when ids/id are named; edit_external validates each id itself, and `ids: []` runs has_active itself). Root fix. Probed other paths: a named missing id still fails "no photo N"; `ids: []` keeps main's text in both states (engine test).
- Finding 2 of the d6 review (copies replace the user's later selection): NOT fixed at its cause. The cause is that the engine command decides the selection (edit_external sets s.selection = copies, crates/engine/src/cmd/convert.rs:603) and the UI can only undo that afterwards. The fix (crates/ui-egui/src/menus/files.rs:309-326) lets the command select the copies, then assigns the old selection back. A frame does not see the in-between state (same frame, synchronous), and undo does not record the selection, but Session::run_command does: on an active-photo change it sets previous_active to the photo the user was on and makes an automatic version of it (crates/engine/src/lib.rs:1383-1387). The restore is a plain field assignment, so that bookkeeping stays as if the user had left their photo for the copy. This is a repair after the fact with a side effect, so it is finding 1 below.
- Nit fix (named missing photo listed in skipped): at its cause; fine.
- Threads JKeKP/JQZFr (thread creation), JKeKR/JKeKT/JQZFo (library switch, save recheck), JK9PS/JQZFe (lookup off the UI thread), JK9R-/JQZFi (skipped in toast): each settled at the place it arises (see replies).

Findings
1. (Medium: a person's settings can be pasted from the wrong photo; an automatic version is made and can push out an older one) The selection put back after photo.editExternal leaves "previous photo" and an automatic version behind.
   crates/ui-egui/src/menus/files.rs:322-326 with crates/engine/src/lib.rs:1383-1387 and crates/engine/src/cmd/convert.rs:603.
   Scenario (confirmed by a probe test on this head, local only): photos x, y, z; y has an edit. Select x, Edit In in the Flatpak (lookup pending), click y during the lookup (library.select: previous_active = x). When the lookup ends, the copy x' is made and selected, run_command sets previous_active = y and adds an automatic version to y (versions 0 -> 1); the resume then puts y back. Probe output: "previous before resume Some(1) after Some(2)", "versions of y before 0 after 1". The user now selects y and z and presses Paste Settings from Previous (Cmd+Alt+V), expecting x's settings: y's settings are pasted onto z instead (develop.pastePrevious, crates/engine/src/cmd/develop.rs:1780). With only y selected it does nothing. On main there is no window between asking and the copy, so this can't happen. The extra automatic version on y also counts against AUTO_VERSIONS (crates/engine/src/lib.rs:1857), so an older automatic version of y can be dropped earlier than it would be.
   Fix at the cause: don't let the command change the selection when the caller won't keep it. E.g. a `select: false` parameter on photo.editExternal (or the UI selecting the copies itself through library.select only when the selection is unchanged), passed by the Flatpak resume when present != asked, so run_command never sees an active-photo change nobody made. Test: the probe below (previous_active unchanged and no new version on the user's photo after the resume), plus the existing table.
   Probe (add to crates/ui-egui/src/tests/masking.rs): set up as meanwhile_case with three photos; develop.set exposure on y; select x; engine.execute photo.editInExternal {}; wait for editorLookup; library.select y; record previous_active and y's versions; release the lookup; assert previous_active and y's versions are unchanged. Fails on this head.

Nits
- Two Edit Ins during one lookup (a second press because only an activity row shows) each pin the same photos, so two sets of copies of the same originals are made and opened. On main a second press copies the first copies instead. Both make two files; not a loss, but a second lookup for the same photos could be refused or joined. Not a finding.
- edit_in_inner captures `asked` for named calls too (ids given); harmless, the compare only decides selection.

Regression pass (inputs whose result differs from main, whole diff)
Native, web, CLI:
- Edit In / Open Original: editor looked up once per action, same launch commands. Same.
- control.rs reply_later: native answers at once. Same.
- photo.editExternal (any frontend) with ids/id and no selection: main refused "not available right now: no photo selected"; now copies the named photos and selects the copies. Intended (d6 finding 1). With ids naming a missing photo and no selection: main "not available right now", now "no photo N". Intended. `ids: []`: main's text in both states. Same.
- Open Original toast: counts skipped originals and gives the first reason, error-style, native too. Intended (JK9R-).
- Edit In toast drops notSaved once the library saved meanwhile. Natively built in the same frame: same.
- An outcome that arrives after another library opened: no toast, full reply. Intended.
Flatpak, editor named:
- Lookup on a worker, activity editorLookup, pending reply. Intended.
- Empty selection: refused at once with the engine's text. Same as main.
- Selection cleared or active removed meanwhile: copies/opens the photos asked for. Intended.
- Selection changed meanwhile: copies of the photos asked for, user's selection kept: intended, but previous_active and an automatic version change (finding 1).
- Photos removed meanwhile: left out; all gone: refused "no photo selected". Intended. Named and removed: Open Original lists it in skipped "no such photo" (main's text); Edit In named and removed fails "no photo N" as main.
- Library switched meanwhile: nothing done, error reply. Intended.
- Thread creation failure: error, no panic. Intended.
Flatpak, system default: answered at once as before. Same.

Maintainer notes of 12-27 (written on 5420a788b), settled at this head
PRRT_kwDOU1ac_M7JQZFe: Settled. In the Flatpak with an editor named, check returns a Lookup that runs on a worker (apps/lightcraft/src/editors.rs:46-48, files.rs look_up_then); the action resumes with the photos asked for and the library it started in, and a_slow_editor_lookup_keeps_the_window_answering holds the lookup open while frames and commands run.
PRRT_kwDOU1ac_M7JQZFi: Settled. toast_originals (files.rs:717-740) adds the skipped count and the first reason and keeps the toast up longer; the mixed-selection test asserts the message.
PRRT_kwDOU1ac_M7JQZFo: Settled. EditInReport::finish returns the full result without a toast when the library generation changed (files.rs:527) and shows the save error only while the library is still unsaved (files.rs:531); Open Original's outcome is gated the same way; the control reply is always sent.
PRRT_kwDOU1ac_M7JQZFr: Settled. The reaper (editors.rs:155, spawn_reaper :169) and the lookup reader and timeout reaper (run_until_with :551-585) start through thread::Builder; a reader that can't start stops the command and is no answer, a reaper that can't start leaves the helper unreaped; tests with a failing spawner cover both.
The author's reply lines for the five older threads are true at this head, except that the PRRT_kwDOU1ac_M7JK9PS reply ("a selection the user changed meanwhile stays selected") hides finding 1.

Checks run (head 7f23cbabb plus a local probe, RUST_TEST_THREADS=2)
- cargo fmt --all -- --check on the head: clean.
- cargo test -p lightcraft-ui-egui --lib, filters editor_lookup, edit_in, open_original, watched_start (and the probe): 12 passed; the probe failed as described in finding 1.
- Hygiene: no CRLF in the diff; no other vendors' names in new prose (adobeRgb is an existing colour-space id).
Not run: clippy, wasm check, engine tests, the lightcraft bin editors tests, revert runs of the author's tests, the full ui-egui suite (runs out of memory), cargo xtask ci, a real Flatpak round trip.
