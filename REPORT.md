# PR #6933, review round d1

Branch claude/6933-d1, head d6020c74d7770e277a5e4503884cc99e5f06379f = PR head 23f02bae8fa22e4ee9a666db5639ff4b5afb064a plus one commit. Not rebased, main not merged.

## What changed, per finding

1. Hung start reported with its entry time (startup_stages.rs, blocking). The marker now remembers the stage and the time it last wrote; `write_marker` writes when the stage is later, or the same stage at a later time, so the watchdog's `report` rewrites the current stage with the current time at 10, 30 and 120 s of running time. A late write of an earlier time never rewinds it. The next launch words the time as "…, last recorded N s after it was launched". Module doc, README and What's New say so. Test `startup_stages::tests::a_hung_start_reports_when_its_stage_was_last_recorded`: enter the library stage at 0.6 s, move the clock to 60 s, run the watchdog report, try a stale write at 0.6 s, simulate the death; the leftover's time is more than ten times the entry time and the message says "last recorded". Fails without the fix (got 600 ms).
2. Renderer reset ends startup (render.rs, medium). `forget_all` now clears `view_drawn` beside `pending`, so after a screen profile change (or another library) `first_view_waiting` is `None` until the view is drawn again and has asked anew. Test `render::thumbnail_tests::a_renderer_reset_is_not_the_first_view_restored`: draw, a pending thumbnail, `set_display` with a P3 profile, expect `None`; drawn again it waits, then `Some(0)` once the picture is in. Fails without the fix (left Some(0)).
3. People view ends startup before asking for its unnamed faces (docking.rs, people.rs, low). New `panels::people::holds_back_faces`: People view, no person page, and the cached unnamed list `is_waiting()`. `docking::show` does not mark the view drawn then. The full-screen path draws only the loupe or slideshow, so it needs no change. Test `headless::tests::the_people_view_has_not_said_what_it_needs_while_its_faces_wait_for_their_order`: People view after a reset with a waiting list gives `None`; with the order in, `Some(_)`. Fails with only the docking change reverted (left Some(0)). That run kept the finding-2 fix, because the test relies on it.
4. macOS menu bar commands (native_menu.rs, main.rs, low). `NativeMenu::update` now returns `MenuFrame { quit, chosen }`. `chosen` is set for any item resolved from the menu channel (click or accelerator), even one the blocking policy then drops, since that is still the user acting. After the quit handling, `App::logic` ends startup with `startup_end(first_view_waiting, true)`, the same text other user input gets. No test: this is macOS-only code, and the decision it calls (`startup_end` with worked = true) is already tested by `startup_end_tests::startup_ends_with_the_view_or_any_input`. Not compiled here (Linux container, cfg(target_os = "macos")).

## Checks (RUST_TEST_THREADS=2)
- cargo fmt --check, lightcraft and lightcraft-ui-egui: clean.
- lightcraft bin tests filtered on "startup" (26 tests, startup_stages and startup_end tests included): pass.
- lightcraft-ui-egui lib tests filtered on first_view, people_view_has_not and renderer_reset (6 tests): pass.
- Revert runs: all three new tests fail without their fixes, as listed above.
- clippy -D warnings: `-p lightcraft-ui-egui --lib` clean; `-p lightcraft --bins --tests` clean; `-p lightcraft-ui-egui --tests` fails only on the 20 known drop_non_drop errors in untouched test files (none in files this change touches).
- cargo check --target wasm32-unknown-unknown -p lightcraft-ui-egui: builds; its warnings are all in files this change does not touch.
- Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, a macOS build (finding 4 is unchecked by the compiler), a real app run.

## Corrected PR text
I could not read the PR body from here. In its example, "it stopped while opening the library, 12.3 s after it was launched" becomes "it stopped while opening the library, last recorded 12.3 s after it was launched". Add, wherever the body describes the marker: "The watchdog writes the stage again with the time at 10, 30 and 120 s of running time, so a start that hangs and is then ended shows roughly how long it ran, not when the stage began." Add, where the body says when startup is finished: "A renderer that starts over (a new screen profile or another library) waits for the view to be drawn again. The People view counts as drawn only once its unnamed faces have their first order. On macOS, choosing a menu bar item, by click or shortcut, counts as input." The What's New and README lines in the branch already match.

## Thread replies
PRRT_kwDOU1ac_M7JItf6: The time is now worded "last recorded N s after it was launched", and the watchdog rewrites the marker with the time at its 10, 30 and 120 s marks, so a hang that lasts shows a late time. A test moves the injected clock a minute past entry and checks both.
PRRT_kwDOU1ac_M7JItf_: `forget_all` now clears `view_drawn`, so after a profile change `first_view_waiting` is `None` until the view is drawn again. A test checks this through `set_display` with a pending thumbnail.
PRRT_kwDOU1ac_M7JItgA: `docking::show` no longer marks the view drawn while the People list holds its unnamed faces back for their first order (`people::holds_back_faces`). A headless test covers the waiting and the ordered list.
PRRT_kwDOU1ac_M7JItgB: `NativeMenu::update` now reports whether an item was chosen, and `App::logic` then ends startup with the same text as other user input. It is macOS-only, so it was not compiled or tested in this round.
REVIEW: The maintainer's P3 is the same as the first thread. Both the wording and the marker refresh changed, with an injected-clock test that advances time well past `reach` before the simulated death.

## Follow-ups
- The watchdog's last mark is 120 s, so a hang longer than that still shows about 120 s. The wording "last recorded" stays true. A periodic refresh after the marks would need a new design decision.
