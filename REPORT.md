Reviewed: 0f5efccf5437d256091686c662a0ba86792ddc5f
Verdict: CLEAN

Scope (brief: merge only). d10 (16396ddee) was reviewed CLEAN. The new part is one merge of main (22b0853ab) with a single conflict in crates/ui-egui/src/control.rs. No new regression pass over the rest, per the brief. The author's report branch claude/report-6988-d11 did not exist when this review ran, so nothing was taken from it.

Neighbour list (own): everything that sets, takes or swaps app.tasks.reply_later:
- control.rs execute (the `later` list, ~l.660)
- app.rs Undo/Redo (l.716, l.742)
- menus/run.rs export_previous (l.2652, from main #7001)
- menus/files.rs look_up_then (l.404, swaps the slot around resume), Edit In's watch of the editor start (l.483), Open Original's watch (l.644)
- tasks.rs field docs
- main's new control_server.rs socket tests and Headless::control_sender
- docs/control-protocol.md rows for app.exportPrevious and the editor commands

Merge judgement (git show --cc and --remerge-diff): the only hunk that differs from both parents is the `later` matches! list. It holds the union, edit.undo | edit.redo | app.exportPrevious | photo.editInPhotoCraft | photo.editInExternal | photo.openOriginalInExternal. The comment merges both texts. Nothing else conflicted or was changed by hand.
- app.exportPrevious: same handling as on main. With a saved folder on the desktop app it takes the reply into its folder-check task and answers when the task ends; the control path returns Later. A spawn failure (refused before taking? no, `?` after take) drops the sender and returns Err, and execute then answers the Err at once, as on main. With no photo, headless, or no folder it leaves the slot, and execute answers synchronously, as on main.
- photo.editInPhotoCraft / editInExternal / openOriginalInExternal: same as d10. look_up_then takes the slot, swaps it in around resume and restores it on spawn failure, and the start-watch tasks take it and put it back on spawn failure.
- The slot is only Some during one synchronous app.run. Task finishes run from tasks polling, not inside another command's app.run, so the two families cannot take each other's reply. No editor path runs app.exportPrevious and no export path runs an editor command.
What main brought near this PR:
- serve() gained a reply_timeout parameter. All three callers in control_server.rs are updated and nothing under cfg(windows), cfg(macos) or cfg(wasm32) calls it (searched).
- Headless::control_sender is test plumbing only.
- The tasks.rs change is docs only.
- Nothing in main touches Edit In, Open Original or editor lookup.

Root cause
No new fix in this round, only a merge. The d10 fixes were judged at their root by the d10 review (CLEAN). The merge removes no cause and adds no special case. Both deferred-reply mechanisms use the one existing slot the same way: take it in the task that answers, and restore it when the task can't start. That is the existing design, not a new per-caller flag.

Findings: none.
Nits: none.
Follow-ups: none.

Checks run (rustc 1.101.0 stable after rustup update, RUST_TEST_THREADS=2):
- cargo fmt --all --check: ok
- cargo clippy -D warnings --all-targets for lightcraft-ui-egui, lightcraft (desktop app) and lightcraft-engine: ok (only cargo manifest notes about unused workspace deps, not lints)
- lightcraft-ui-egui lib tests: editor_lookup 4, edit_in 6, open_original 4, watched_start 1 and export_previous 3, all passed
- lightcraft (desktop) bin tests: editors 29 and export_previous 2, all passed
Not run:
- full workspace suites
- wasm check (no shared-code change in the merge resolution)
- the reverted-change runs (no new fix in this round)
- macOS and Windows builds
