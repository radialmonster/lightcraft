# Report: #260 startup stages, round 3 (Part of #260)

Branch: claude/260-r3
Head: bf5d7d3d5 (three commits)
Base: upstream/main cc9751147

## Rebase
claude/260-r2 (c0b17c6c9) was rebased onto upstream/main cc9751147. The only conflict was docs/whats-new.md, and both
entries are kept: this branch's entry is first, then main's new ones.

Defect: the rebase dropped the subject line of the first commit (106d58716). Its subject starts with "#260:", and
the message editor step read that line as a comment. The commit message now begins with its body. Fixing it means
rewriting a pushed branch, and force-pushing isn't allowed here, so it stays. A squash merge with the PR title
below fixes it. Otherwise, reword it before merging.

## Finding: startup could finish before the view asked for anything (confirmed, fixed)
Root cause: first_view_waiting() counted pending pictures and couldn't tell "the view needs nothing" from "the view
hasn't asked yet". Any frame where the photo view drew nothing on screen read 0 and finished startup. Examples: a
minimized or zero-size window, or one the system hasn't configured yet. The old one-frame delay in main.rs counted
frames and only hid this. Revert evidence: in the new test, a zero-size frame read Some(0), which means "finished".
Deeper look: with a zero-size screen, egui still lays the panels out, past the window's edges. So a non-empty
panel rect doesn't prove the view is on screen, and the record has to use the part of the view inside the screen.
Fix:
- Renderer::note_view_drawn(ctx, area) records that the photo view was drawn with at least 1x1 points of it on
  screen (area intersected with ctx.content_rect()). It's called right after the photo view's code runs, at the two
  places every view is dispatched from: the central panel in docking.rs (grid, loupe, compare/survey/reference,
  people, map) and the full-screen panel in app/frame.rs (loupe, slideshow). A headless screenshot's offscreen draw
  doesn't count. No view has to remember to say anything. Views that need no pictures are covered by being drawn:
  an empty library, the map, people, photos whose originals are offline. A dialog draws over the view, which is
  still drawn behind it.
- first_view_waiting() returns Option<usize>: None until the view has been drawn.
- main.rs no longer counts frames. While the result is None, startup is at a new stage, DrawingView ("waiting to
  draw the photo view", marker key "photo-view"), and one log line names the view mode. If the view is never drawn
  (the window stays minimized, the layout fails), startup stays open on purpose. The watchdog says so at 10/30/120 s:
  "the photo view has not been drawn on screen yet". An older copy reads the new marker key as an unknown stage,
  which it already reports by name.
- User input still ends startup at any stage.

## Nits
- No lock per frame after startup: Journal::finished() now reads an AtomicBool, which finish() sets under the state
  lock.
- A grid that is still filling isn't called slow or failed: at the RestoringView stage the watchdog line says "the
  photo view is up and its pictures are still being made; a grid of photos with no thumbnails yet fills slowly from
  a slow disk or network library". The count itself is unchanged, so a crash while the first grid fills is still
  reported as an unfinished start. That is deliberate: a hostile raw or a GPU fault during those first renders is
  the case #260 is for.
- PR text: it now says which input ends startup (a key or button press, typing, scrolling, zoom/touch; the pointer
  only moving doesn't). It also says that without file locks, another copy's launch opens, reports and removes a
  live marker. The module docs and README say the same.

## Tests
- New: headless::tests::the_first_view_has_not_said_what_it_needs_until_it_is_drawn (ui-egui). A demo library's
  grid runs four frames in a zero-size, minimized window, and first_view_waiting() stays None. Then come real-size
  frames: the first value is Some(n > 0), the grid's own thumbnails, and after settling it is Some(0).
  Without the fix (the record ignored), it fails on the first zero-size frame with Some(0).
- Updated: render::thumbnail_tests::the_first_view_waits_for_its_own_pictures_not_background_work (records the view
  first, expects Option values) and main.rs startup_end_tests (None never finishes without input).

## Checks
Passed:
- cargo fmt --all --check
- cargo clippy -p lightcraft --all-targets -D warnings
- cargo clippy -p lightcraft-ui-egui --lib -D warnings
- cargo test -p lightcraft --bin lightcraft: 202 passed (RUST_TEST_THREADS=2)
- cargo test -p lightcraft-ui-egui --lib with filters thumbnail_tests, first_view, docking:: and fullscreen: 125
  passed
- cargo xtask layers, assets, roots and parity
Not run:
- clippy on ui-egui's test targets (known drop_non_drop failures on main)
- the full ui-egui suite (it runs out of memory here)
- cargo xtask ci, and the wasm check: the docking and frame changes are in shared ui-egui code; they add only egui
  calls and a renderer method that the web build also has
- Windows and macOS builds
- the app on a real display (there is none here); minimizing a real window was simulated headlessly

## Follow-ups
- From earlier rounds, still open: the drop_non_drop clippy errors in five ui-egui test files on main;
  print_view.rs:1376 asks at the literal 10 instead of ON_SCREEN_THUMB_PRIORITY.

## Draft PR
Title: Desktop app: log startup stages and report a start that never finished

Body:
Part of #260.

When the desktop app dies or hangs after its window renderer is up, nothing recorded how far it got. This change
adds that record:

- Each start logs the stage it reaches: reading the settings, starting the window's renderer, opening the library,
  setting up the window, drawing the first frame, waiting to draw the photo view, restoring the last view. The
  current stage is also kept in a small marker in `startup/` in the settings folder. The marker holds no paths.
- When startup finishes:
  - The photo view has been drawn with part of it on screen, and its own pictures are on screen: the loupe's or
    compare frame, or the thumbnails of cells on screen. The view's draw is recorded where every view is drawn, so
    a view that needs no pictures counts once it is drawn (an empty library, the map, people, offline originals).
    A minimized or not yet shown window draws no view, so its frames never count as "nothing needed". That wait is
    a stage of its own, and the log names the view.
  - Or the user presses a key or a mouse button, types, scrolls, zooms or touches. The pointer only moving over the
    window does not count.
  - Background work doesn't count, such as rendered thumbnails replacing camera previews or neighbours' prefetch.
  - The marker is also removed when the user quits, the window closes or the app relaunches during startup.
- The next launch logs any marker that no running copy holds: "an earlier start ... did not finish: it stopped while
  opening the library, 12.3 s after it was launched".
- A watchdog thread logs the current stage if startup is still going after 10, 30 and 120 s. It counts only time
  the process ran, so sleep and debugger pauses don't count. While the view's pictures are still being made, its
  line says so: a first grid of photos with no thumbnails yet fills slowly, which is not a failure. It never stops
  anything.

Each running copy holds its marker under an OS lock. A marker is created under a temporary name, locked and only
then renamed, so another copy's launch never sees it unlocked. Its name has a random part, so creating a marker never
opens or empties another copy's, even on computers that share a settings folder. On a file system without locks, a
running copy's marker can't be told from a dead one: another copy's launch opens it, reports it as unfinished and
removes it. The running copy then keeps its stages in the log only. This is documented. With `--memory`,
`LIGHTCRAFT_NO_PREFS` or a settings folder that can't be written, the stages go to the log only.
`window-init.marker` is unchanged, because a leftover there makes the next start try another renderer.

Not in this PR: a safe start mode or a new dialog.

Tests:
- `startup_stages`: 11 unit tests, with an injected clock and no sleeps. They cover a dead start reported once,
  another copy's start in flight, two copies with the same process id, and a marker that is still being made.
- The end condition: scrolling ends startup, the pointer only moving doesn't, and a view not drawn yet never
  finishes it.
- Renderer: with a background thumbnail and a prefetch pending, the view isn't waiting.
- Headless: frames of a zero-size, minimized window don't count as the view needing nothing. Once drawn at a real
  size, the grid waits for its own thumbnails, and then they arrive.

Checks:
- Passed: fmt; clippy on lightcraft (all targets) and on the ui-egui library; the lightcraft bin tests (202); the
  ui-egui thumbnail, docking, full-screen and startup tests (125); xtask layers, assets, roots and parity.
- Not run: clippy on ui-egui's test targets (existing drop_non_drop errors in test files this PR doesn't touch),
  `xtask ci`, wasm, the full ui-egui suite, and the Windows and macOS builds.
