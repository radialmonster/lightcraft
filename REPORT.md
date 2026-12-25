# Independent review: claude/260-r3 at bf5d7d3d (3 commits on cc9751147), Part of #260

Verdict: NOT CLEAN (one medium finding; the rest are nits). Most weight on the last commit.

## Findings

1. Medium: after the view is drawn, startup cannot end while the window is hidden.
   apps/lightcraft/src/main.rs:302 (note_startup_frame is called only from App::ui).
   With this eframe, a minimized or hidden window gets no ui pass, only App::logic (eframe epi.rs: "While the
   window is hidden, eframe runs no egui pass at all"). Render results still arrive there
   (crates/ui-egui/src/app/frame.rs:167, renderer.poll).
   Scenario: launch on a library of raws and minimize the window while the first grid fills. Every on-screen
   thumbnail arrives, but startup stays at "restoring the last view" until the window is shown again, which can be
   hours. The watchdog logs at 10/30/120 s that "the photo view is up and its pictures are still being made",
   which is false. If the session ends with the window still hidden (logout, OS restart, kill, a crash), the next
   launch reports a start that never finished. This came in with commit 2 and commit 3 keeps it.
   Fix: also check the waiting half of the end condition after self.0.logic(ctx) (main.rs:273), for example
   `if first_view_waiting() == Some(0) { finish("finished") }`. Keep the input check in ui. view_drawn persists
   and the requests were made in an earlier pass, so the check is valid there. It costs one atomic load per tick
   after startup.

## Nits

- The premise in the commit message and PR text doesn't match the native host. They say "A minimized or not yet
  shown window draws no view, so its frames never count", and that a minimized or zero-size window draws frames
  that ask for nothing. In fact a minimized window gets no ui pass at all. egui-winit sends screen_rect None for
  a 0x0 window, and egui then keeps the last rect, so the host never sends the Some(zero) rect that
  headless/tests.rs:7472 injects. The view really goes undrawn in two places: the first frame of every start,
  where fonts_ready is false (crates/ui-egui/src/app.rs:1472 returns before drawing), and the shield passes
  (frame.rs:693, :708). The fix covers both, and the test fails without the size guard (checked). Still, the
  test should model one of those real frames, and the wording should name them.
- Because of that first-frame return, every healthy start logs "startup: the window is up; waiting for the photo
  view (PhotoGrid) to be drawn on screen" (main.rs:373). It also writes the marker once more on the UI thread,
  which is a small write that can stall a frame on a network settings folder. The line reads like a hold-up on
  every start. Suggest logging the view only from the watchdog's DrawingView message, or at debug level.
- README.md:544 runs to 128 characters; the paragraph around it wraps at 120.
- Simplicity and cost: the Renderer flag is a reasonable place, because the docked photo-view group is protected
  and always drawn (docking.rs:1570) and the shell always reaches it. note_view_drawn runs every frame for the
  life of the app, in the web and headless builds too: one rect intersection. That is negligible, and it could
  return early once view_drawn is set. Journal::finished as an atomic makes the per-frame cost after startup one
  load. I found nothing simpler that also covers the shield passes.

## Questions weighed, no finding

- Ending before the first view's pictures were asked for: no. note_view_drawn runs after the view's code in the
  same pass, and note_startup_frame runs after that. The grid and the loupe ask in that pass: request_main runs
  unless the loupe is in the fast-step settle, which never applies at launch. On frame 1 no texture exists yet, so
  a non-empty grid waits.
- Open for good in other states: full screen and the docked workspace both record the draw. Startup stays open
  only while the window is hidden (finding 1) or never shown, and quitting ends it.
- Stage keys: the new "photo-view" key is read by older copies as an unknown stage (handled). No version numbers
  were changed.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the new prose. The draft PR text matches the
  diff, except for the minimized-window claim above. The PR lists 125 ui-egui tests; my broader filter ran 249.

## Out of scope

- None new.

## Checks

Ran:
- cargo fmt --check: pass.
- clippy -D warnings on lightcraft --all-targets and on lightcraft-ui-egui --lib: pass.
- lightcraft bin tests at RUST_TEST_THREADS=2: 202 passed.
- lightcraft-ui-egui lib tests filtered to thumbnail, docking, full_screen, fullscreen, startup and first_view: 249
  passed.
- The new headless test with the size guard in note_view_drawn removed: fails, as expected.
- cargo xtask wasm: pass. Its 13 warnings are all on lines this branch doesn't touch.

Not run:
- The full ui-egui suite.
- clippy on ui-egui test targets.
- xtask ci, layers, assets and parity.
- Windows and macOS builds.
- Finding 1 was found by reading the code; I did not reproduce it in a running app.
