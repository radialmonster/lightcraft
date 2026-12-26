# Review: claude/5353-fix at 6ceeea0f5 (#5353, Move compares off the UI thread)

Base: upstream/main c652b3c11. PR text read from claude/report-5353.

Verdict: NOT CLEAN

The move of the comparisons to a worker is sound, and every failure inside MoveFiles::run keeps the original. Two paths that remove or drop things outside it are new, because the originals now outlive the commit while the window takes commands.

## Findings

1. Medium. An undo, or any catalog change, made while the worker runs does not stop an original from being removed.
   crates/engine/src/import/commit.rs:374 (take_moves), :1364 (MoveFiles::run); crates/ui-egui/src/dialogs/import/task.rs:619 (the import's undo step is merged at `finished`, before the moves are done).
   Scenario: Move import of a card into the wrong folder. The row still says Importing, so the user presses Undo. The records go, then the worker removes every card original whose copy compares equal. The only copies are in a folder the library no longer references, and nothing tells the user. If they delete that folder because "the import was undone", the photos are lost. The same applies to Remove from Library, or a relink of the new photo to the card file (an agent's library.relink): that photo then points at a file the worker deletes. On main, Undo and these commands were only possible once the originals were already gone and the row had ended. Cancel (✕) keeps originals but Undo, the stronger "take it back", does not. The PR lists this as a follow-up and argues it gives the same end state as main. That holds for the files, but not for what the user can see at the moment they act.
   Root-cause fix: the struct already has the pattern. ImportCleanup::job (commit.rs:379-385) subscribes to `s.cleanup_changes` and the `cleanup_identity` weak ref. Have take_moves do the same: drain the channel before each removal, and keep the original (reason: "the photo changed or was removed from the library") when its photo id was changed, removed or relinked, or when the session it came from is gone. A test: commit, undo, run the worker; both originals stay.

2. Low. XMP sidecars held back for the worker are never written if the worker does not report back.
   crates/engine/src/import/commit.rs:1328 (the ids move into MoveFiles); crates/ui-egui/src/dialogs/import/task.rs:183 and :649 (a caught panic gives Err(n) and the MovesDone and its sidecar ids are dropped); task drop on Quit Anyway (notices.rs:766, cancel_tasks_for_quit, then the window closes).
   Scenario: XMP auto-write on, Move import of 500 raws from a slow card, Quit Anyway while comparisons run. The library was saved with the photos' import settings (keywords, metadata, develop preset), but their sidecars are never written, and nothing writes them later until each photo is edited. On main they were written within the batch commit. The same happens after a panic in a batch.
   Fix: only photos with a placed sidecar (p.sidecars non-empty) need their write deferred. Write the others in finish_moves as before. Keep the deferred ids on the UI side (in Moves.pending, beside n) so the Err(n) path still writes them.

## Nits
- task.rs:649: after a panic in a batch, all n originals are counted as "left at the source", including any the worker had already removed. The toast then understates "moved" and names originals that are gone.
- task.rs:608/613: during the compare phase the row shows Importing at 100% with no detail. A ✕ there gives "Import cancelled · N photos added" although every photo was added; only the removals stopped. A guard.detail("Removing originals…") (translated) and a message that says the originals were kept would be truthful and accessible.
- crates/ui-egui/src/tests/activity.rs (new test) asserts the exact toast fragment "3 moved". Per the PR it also passes on main (it guards wiring only).

## Out-of-scope follow-ups
- Control-channel library.import runs on the UI thread: crates/ui-egui/src/control.rs:578. An agent's Move import into the open window freezes it. Already listed in the PR.
- The library save in finish_moves stays on the UI thread per batch: crates/engine/src/import/commit.rs finish_moves. A library on a network drive pauses each batch. Already listed in the PR.

## Checked and fine
- Cancel, task dropped (Moves::drop sets stop), worker spawn failure, a closed channel, a destination or backup gone or changed: every one keeps the original.
- Library switch is refused while app.import is Some (settings/libraries.rs:17), and app.import now lasts until the moves are done.
- A second window import, browse or watched-folder scan is refused while app.import is Some (scan.rs:134, task.rs:434/511, frame.rs:249). A second import of the same files by content is skipped as duplicates.
- Move Files to Trash, folder moves and renames of the new photos during the phase make the comparison fail, so the original is kept.
- CLI, MCP and scripts (commit_prepared) behave as before. There are no other commit_batch callers.
- The duplicate cleanup still runs only after the moves (short-circuit at task.rs `!moves_done ||`).
- The thread-local counters and fault are per thread. The new temp_dir tags are unique, so the tests are safe at RUST_TEST_THREADS=2.
- Hygiene: no CRLF, no scratch files, no other vendors' names. The commit messages and PR text match the diff. The two commits need squashing, as the PR says.

## Checks
Ran (RUST_TEST_THREADS=2):
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-engine --lib import_move: 30 passed, 1 ignored (existing).
- Revert check: with MoveFiles run inline in finish_moves, all 3 new engine tests fail at tests/import_move.rs:1049. With the branch as is, they pass.
- cargo test -p lightcraft-ui-egui --lib tests::activity::a_move_import: 1 passed.
- cargo clippy -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: 20 drop_non_drop errors, all in files the branch does not touch (icon_button_tests.rs, tests_text_button.rs, interaction_tests.rs, point_color_controls_tests.rs, history_sdk_action_tests.rs). None in changed files.

Not run:
- The wasm check: the wasm32 target is not installed here.
- The full engine and ui-egui suites, and cargo xtask ci.
- The Windows leg.
- Any manual run of the app.
