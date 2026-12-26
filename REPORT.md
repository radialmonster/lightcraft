# PR #6963, review round c1

Branch claude/6963-c1, head bbd78d451dd1a37e6e9adf9753af3db06cc2a0af, on the PR head 8c150baabd0aced8217cae1d4608f69dfdefc7d1 (one commit, not rebased). Merge base with upstream/main: ed3b2c0ff.

## Decision
Thread PRRT_kwDOU1ac_M7JDhfF (work area and decorations) is real as a claim, not fixable in code here. The first-launch fit is 0.9 of the monitor's full size, clamped up to the 900 x 560 minimum. At 1366 x 768 and 125 % (1093 x 614 points) the minimum wins, leaving 54 points for the taskbar and the title bar, which can be too little.

A real work-area fit is not available: winit 0.30.13 (the pinned storytold fork, rev 60d49bec) exposes only a monitor's size, position, scale factor and video modes, no work area, on any platform; egui's ViewportInfo carries only monitor_size. Reading the work area from the system would need an FFI call (unsafe), which the project allows only in crates/sysmem. The frame size (outer minus inner) is not known before the window shows, and not at all on Wayland. So the claims are corrected instead, as the brief allows.

Persistence was checked in code: a fitted size is not "covering" the screen, so WindowWatch remembers it once it has rested, WindowPlace::checked keeps it, and the next StartPlace leaves a window built at that size alone. A new test proves this for all three screens, with the system's zoom word both live and not live.

## What changed
- docs/whats-new.md: no longer says the window never runs under the taskbar; says the fit is nine tenths of the screen's full size, never below 900 x 560 points, reopened at that size, and that the taskbar and title bar are not measured, so at 1366 x 768 and 125 % they can still cover the bottom of the window until it is resized.
- crates/ui-egui/src/window_place/tests.rs: a_first_launch_on_a_small_screen_is_fitted_within_it now asserts the real bound (each side at most max(0.9 x screen, minimum)) with a comment naming the 54-point case, and calls a new helper relaunched_at_the_same_size (remembered after resting, checked, reopened without a fit command).
No production code changed.

## Tests
- cargo test -p lightcraft-ui-egui --lib window_place at RUST_TEST_THREADS=2: 25 passed.
- The new assertions are a guard on the stated behaviour, not a bug reproduction: they also pass on the PR head (no code changed), so there is no "fails without" run to report.

## Checks
- Ran: rustfmt --check on the changed Rust file (clean); the window_place lib tests above; cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings: only the 20 known drop_non_drop errors in other ui-egui test files, none in window_place.
- Not run: the full ui-egui suite (runs out of memory here), cargo xtask ci, the wasm check (no shared code changed). Nothing ran on Windows, macOS or a real 1366 x 768 screen.

## Follow-ups
- A real work-area fit needs the usable area from the window system: winit has no API for it. Options: an upstream winit addition in the fork, or a small sysmem-style helper crate. Until then, crates/ui-egui/src/window_place.rs:424 (`side`) cannot leave room for a taskbar it cannot see.

## Reply for the thread
PRRT_kwDOU1ac_M7JDhfF: Agreed on the claim. winit 0.30 gives only the monitor's full size, no work area, and the frame size isn't known before the window shows, so a real work-area fit isn't possible without new platform code. What's New now says the taskbar and title bar aren't measured and names the 125 % case; a test checks the fitted size is remembered and reopened unchanged.

## PR text change
Title unchanged. Add this paragraph to the body, after the description of the fit:

> Limits: the fit uses the monitor's full size, because the window system reports no work area and the frame size is not known before the window shows. On a 1366 x 768 screen at 125 % the 900 x 560 minimum leaves 54 points for the taskbar and title bar, so the bottom of the window can still sit under the taskbar there until it is resized. The fitted size is remembered and the next launch opens at it without fitting again (tested).

## Diff against the PR head
```diff
diff --git a/crates/ui-egui/src/window_place/tests.rs b/crates/ui-egui/src/window_place/tests.rs
index c433b951b..f419ef7be 100644
--- a/crates/ui-egui/src/window_place/tests.rs
+++ b/crates/ui-egui/src/window_place/tests.rs
@@ -699,7 +699,13 @@ fn a_first_launch_on_a_small_screen_is_fitted_within_it() {
         let told = s.step(&clamped, 0.0, 1.0);
         let Some(C::InnerSize(fit)) = told.last() else { panic!("not fitted on {screen:?}: {told:?}") };
         assert!(fit.x < screen[0] && fit.y < screen[1], "{fit:?} within {screen:?}");
+        // (nine tenths of the whole screen, or the minimum where that is larger: the taskbar and the window's frame
+        // are not measured, so at 125 % only 614 − 560 = 54 points are left for them)
+        for i in 0..2 {
+            assert!(fit[i] <= (screen[i] * 0.9).max(MIN_SIZE[i]) + 0.01, "{fit:?} on {screen:?}");
+        }
         assert!(s.done());
+        relaunched_at_the_same_size(screen, [fit.x, fit.y]);
     }
     // a screen the default fits on: left as it opened
     let roomy = Seen { size: Some(DEFAULT_SIZE), screen: Some([2560.0, 1440.0]), ..Default::default() };
@@ -711,6 +717,23 @@ fn a_first_launch_on_a_small_screen_is_fitted_within_it() {
     assert!(s.step(&maximized, 0.0, 1.0).is_empty());
 }
 
+/// The window fitted on a first launch (`fit`, on `screen`) is remembered once it has rested, and the next launch
+/// opens at that size and leaves it as it is (issue #2472).
+fn relaunched_at_the_same_size(screen: [f32; 2], fit: [f32; 2]) {
+    let fitted = Seen { size: Some(fit), screen: Some(screen), ..Default::default() };
+    for live in [true, false] {
+        let mut watch = WindowWatch::told_live(live);
+        let mut remembered = None;
+        for frame in 0..10 {
+            remembered = watch.note(remembered, &fitted, 1.0 + f64::from(frame) * 0.1);
+        }
+        let kept = remembered.and_then(WindowPlace::checked);
+        assert_eq!(kept, Some(place(fit, false)), "remembered on {screen:?}");
+        let mut next = StartPlace::new(false).remembered(kept.map(|w| w.size));
+        assert!(next.step(&fitted, 0.0, 1.0).is_empty() && next.done(), "refitted on {screen:?}");
+    }
+}
+
 /// A window kept hidden while it is being placed still ends the placement in time, and then stops asking to be
 /// looked at (CodeRabbit on #2974).
 #[test]
diff --git a/docs/whats-new.md b/docs/whats-new.md
index c9f1a27bf..7a56d9982 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -4,8 +4,10 @@
 
 ### The first window fits a small screen
 - On a screen smaller than 1600 × 1000 points, such as a 1366 × 768 laptop, the first launch no longer opens a window
-  that covers the whole screen and runs under the taskbar. It opens at nine tenths of the screen instead, but never
-  below the window's smallest size, and it reopens at that size next time (#2472).
+  that covers the whole screen. It opens at nine tenths of the screen's full size instead, but never below the
+  window's smallest size (900 × 560 points), and it reopens at that size next time (#2472). The taskbar and the
+  window's title bar are not measured: on a very small screen or at a large display scale (1366 × 768 at 125 %), they
+  can still cover the bottom of the window until you resize it.
 
 ### Move Files to Trash in the app
 - On macOS and other Unix systems, choose **Photo ▸ Move Files to Trash…** or use a photo's grid menu. The app asks
```
