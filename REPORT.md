Reviewed: 86626eed4287de5cf6d7c1c039abfd0606e21ff0
Verdict: NOT CLEAN

Review of pull request #6988 (Edit In / Open Original from the Flatpak) at claude/6988-d9, whole diff against merge base 189649f6b4 (upstream main), newest commit 86626eed4 read with care.

Neighbour list (made before reading the author's report)
- Open Original: native launcher (EditorCheck::Found), no check service (web: check_editor None), Flatpak lookup (EditorCheck::Lookup); named ids vs selection; MAX_ORIGINALS and dedup; demo photos, missing/offline files, non-photo records (#2135); requested_editor's `app` rule (#2551).
- State that can change during the lookup: rename (incl. onto another photo's old name), photo.moveToFolder, folder rename/move, file deleted or offline, undo/redo of an import, delete permanently, library switch, selection change, trash.
- Photo id reuse after undo (could a pinned id name another photo later?).
- Edit In: pinned ids, `select: false`, settings format captured at ask, engine edit_external with named ids and `ids: []`.
- Late replies: control reply_later hand-over (look_up_then, open_originals_with, Edit In watch), toasts after a library switch, the save warning after a save recovered.
- Thread creation failures (reaper, lookup reader, timeout reaper).
- Other platforms: cfg(windows)/macos/wasm uses of the changed types.
Compared with the author's: the author's list covers all of these except id reuse (checked below, fine) and claims "Native and system-default paths: no difference", which is not true (finding 1).

Root cause
- d8 finding (Open Original kept file paths across the lookup). My own cause before reading the author's: open_original_inner derived paths (catalog source + openable() on disk) before the wait and used them after it. The fix removes that state: only PinnedPhotos {ids, named}, the editor name, the library generation and the reply cross the wait (files.rs:596-623); originals() derives paths, openable() and skip reasons at the resume. originals_still_there (a check patched on stale state) is gone. This is the cause, not a symptom.
- Other paths to the same fault, tried by reading: folder rename/move, moveToFolder, rename, file deleted or offline, undo/redo, delete permanently all change the catalog or disk that originals() reads at the resume. A library switch stops the resume (look_up_then files.rs:403-416). Id reuse: PhotoIds come from a monotonic counter (crates/catalog/src/lib.rs:601-602, 1165) that undo does not lower, so a pinned id can only name the same photo (a redo brings back the same photo, same file). Edit In carries only ids, the requested format and the editor name; the engine resolves files at the resume. So only identities cross the wait for both actions.
- What a person sees when the answer comes late: a photo moved/renamed opens at its new path; a file gone or offline is skipped and the toast says "1 original skipped: <why>" (error toast, files.rs toast_originals); a named photo that left is listed as "no such photo"; a selected photo that left is left out silently, as the selection leaves it; all gone: refused with the same text as without a lookup; another library opened: nothing opened, no toast, the caller gets LIBRARY_CHANGED. All reasonable.
- Thread replies (PRRT_kwDOU1ac_M7JKeKP, JKeKR, JKeKT, JK9PS, JK9R-, JQZFe, JQZFi, JQZFo, JQZFr): checked against the code; the claims are true (Builder::spawn at editors.rs:170 and :588, no thread::spawn left; library generation gate at files.rs:408, 527, 658; save warning filtered on session.unsaved() at files.rs:531; Open Original toast counts skipped).

Findings
1. (low) Open Original now checks the editor before the photos' files, on every path, native included. The author's "Native and system-default paths: no difference" is not true.
   crates/ui-egui/src/menus/files.rs:596-598 (pin_originals, then requested_editor, then check_editor, and only then originals()). On main (and d8) originals() ran first, so a selection with nothing to open was refused with why before the editor was looked at.
   Scenario (native, verified with a probe test run on this head and on d8's files.rs): active photo is a demo photo, or its original is on an unplugged drive, and the editor set in Settings is not installed. Main: "nothing to open: a demo photo has no original file". Head: "PROBE editor isn't installed" (the editor's error). A control call {"ids":[demo], "app":"/opt/other"}: main "nothing to open: ...", head "Edit In opens only the editor set in Settings ...". In the Flatpak the same selection now starts a host lookup (pending reply) before it is refused. Not intended by the issue (the brief wanted paths found after the wait, not the refusal order changed).
   Fix at the cause: keep main's precedence by refusing on the files before the editor, then derive them again after the wait: in open_original_inner call `originals(app, &photos)?` right after pin_originals (before requested_editor; the result is thrown away when a lookup follows and recomputed at the resume, as now), or fold that call into pin_originals in place of its catalog-only check at :758. Add the probe as a test: demo-only (or missing-file-only) selection with a failing check_editor and with a foreign `app` must refuse with "nothing to open".

Regression pass (whole diff vs main, inputs whose result differs)
- engine photo.editExternal: named ids with nothing selected now copy (explicit_targets) instead of refused: intended, documented. `ids: []` refused through has_active first: same outcome as main for nothing selected, "no active photo" otherwise, same as main. New `select` param: default true = main; non-bool refused.
- control.rs execute: Edit In / Open Original get reply_later; answered at once unless the command took it (native without a watch: answered at once, same as main).
- Open Original native: one launcher() lookup instead of two (check + open_all_with), same commands spawned (open_all_in == main's open_all_with body for non-host launchers); toast now adds a skipped count and uses the error toast when something was skipped: intended (thread JK9R-). Refusal order: finding 1. Selected ids missing from the catalog: session.selected() already filters them, so unchanged.
- Edit In native: check then execute then open, as main; Found reused per copy instead of launcher() per copy: same commands.
- Flatpak only: lookups on a worker, pending replies, start watch, sandbox-only paths skipped, copies not selected when the selection changed: intended.
- Docs, manifests (org.freedesktop.Flatpak talk), parity row: match the code.

Nits
- Several older tests in this PR (masking.rs, e.g. open_original_while_imports_are_undone) step a fixed 3 frames after h.send before acting; deterministic in the headless harness (a sent request is dispatched in the next step), but step_until on the editorLookup activity row, as the new test does, says what it waits for.
- Two Edit Ins of the same photos during one lookup each make copies (author's own nit; Conflict::Unique, nothing overwritten).

Out-of-scope follow-ups
- Open Original stats originals on the window's thread (main does too, at ask time): crates/ui-egui/src/menus/files.rs originals(); a hung network mount stalls the window.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all -- --check: clean.
- cargo clippy -p lightcraft-ui-egui -p lightcraft --lib --bins -- -D warnings: clean.
- lightcraft-ui-egui lib tests, filters editor_lookup open_original edit_in watched_start: 15 passed.
- open_original_takes_the_files_as_they_are_once_the_editor_is_found with files.rs reverted to d8 (8c2f578e9): fails at masking.rs:2729 (the swapped-name case), so the test proves the fix.
- Probe test (not committed) for finding 1: run on head and on d8's files.rs, results quoted above.
- Hygiene: no CRLF, no stray files, no new vendor names in new prose.
Not run: clippy --tests (known drop_non_drop on main), engine lib tests and the lightcraft bin editors tests (untouched by the newest commit), wasm check (no shared code changed in the newest commit), xtask ci, a real Flatpak round trip.
