# Report 6963-6965-d1

Slot note: this run fired at 17:51 UTC; SLOTS.md has two slot A rows in that minute (7033-d1 at 17:51:17 and 6963-6965-d1 at 17:51:40). This run took 6963-6965-d1 (its data push at 17:51:49 is closest to this machine's start at 17:51:56). If another run also took it, 7033-d1 may still be undone.

## #6963 — branch claude/6963-d1
Head ad11be55b1265901b7fdb36b3b871db1c233e5a9 = PR head c8d0816c40 + one commit.

Finding (bot, Medium, screen of exactly 1600 × 1000 points): valid. `StartPlace::step` fitted the window only when the built size was strictly larger than the screen; the default size on a 1600 × 1000 screen covers it, and `WindowWatch::note` never remembers a covering window, so every launch opened covering the screen. Fix in crates/ui-egui/src/window_place.rs: the size the window was built with (`remembered`) is also fitted when `covers(s, screen)`; the seen size is not, so the existing case of a remembered 1200 × 700 window seen at the screen's size is still left alone. Doc of `StartPlace::remembered` updated. Test: `DEFAULT_SIZE` added to the screens in `a_first_launch_on_a_small_screen_is_fitted_within_it` (also runs the save/relaunch check for it). With window_place.rs reverted the test fails at tests.rs:701 ("not fitted on [1600.0, 1000.0]"); with the fix all 25 window_place tests pass. Looked for the same mistake next to it: the maximize path uses `fills`, not a strict comparison; nothing else.
What's New: first line now says "On a screen no larger than 1600 × 1000 points" (was "smaller than").

Checks: cargo fmt --check OK; cargo clippy -p lightcraft-ui-egui --lib --tests -D warnings: lib clean, the lib test target fails only on the known drop_non_drop errors in other test files (icon_button_tests, tests_text_button, date_picker, point_color_controls_tests, history_sdk_action_tests); cargo test -p lightcraft-ui-egui --lib window_place: 25 passed (RUST_TEST_THREADS=2). Not run: full ui-egui suite, wasm check (ui-egui desktop-only code path, no shared crate changed), real desktop.

PRRT_kwDOU1ac_M7JFCPN: Already addressed in c8d0816: What's New now says the taskbar and title bar can still cover the bottom of the window, which can't be made smaller, without suggesting resizing as a remedy.
REVIEW: A first window on a screen of exactly 1600 × 1000 points is now fitted to it too (the built size is fitted when it covers the screen, the seen size is not), with that screen added to the first-launch test; behaviour with a real taskbar and window manager is still not measured.

PR #6963 What's New first sentence, corrected: "On a screen no larger than 1600 × 1000 points, such as a 1366 × 768 laptop, the first launch no longer opens a window that covers the whole screen." Title and body: add one sentence to the body: "A screen of exactly 1600 × 1000 points (such as 3200 × 2000 at 200 %) is fitted too: the default size covers it, and a window that covers its screen is never remembered."

## #6965 — branch claude/6965-d1
Head e669b0a19d958a257d3496951f5f48f943d4d29a = PR head 5e6d580137 + one commit. No Mac was available: nothing here was run on macOS or on real Mac hardware.

1. Medium, macOS hint: valid. The hint was chosen by `cfg!(target_os = "macos")`. Added `Segmenter::candle_on_metal()` (crates/engine/src/segment.rs; `GPU_BUILD && metal_usable().is_ok()`, false without the sam feature) and the hint in crates/ui-egui/src/dialogs/settings/performance.rs:137 now uses it, so a Mac that runs the model as Linux does gets the text naming "Use the GPU for rendering". No new test: on Linux both the old and new condition pick the same text, so no test here can fail without the change; the condition is two lines that read as what it does (testing rule 29 exception). English strings unchanged, so no translation is lost.
2. Low, docs/ai-masks.md GPU fallback example: valid. The example is now "a candle error in a Metal kernel on an Apple silicon Mac", which can still happen.
3. Low, unused objc2-foundation: valid. Removed from crates/segment/Cargo.toml and its Cargo.lock edge. objc2-metal 0.3.2's `MTLDevice` feature turns on objc2-foundation/NSArray, which `to_vec` needs; not compiled for macOS here (no Apple target installed), so the macOS build is unverified.
4. Low, crate doc: valid. crates/segment/src/lib.rs:13 now says "Vulkan / DX12 / Metal", as the trait doc already did.

Checks: cargo fmt --check OK; cargo clippy --keep-going -p lightcraft-segment -p lightcraft-engine -p lightcraft-ui-egui --features lightcraft-engine/sam --lib --tests -D warnings: segment, engine and ui-egui lib clean, only the known drop_non_drop errors in ui-egui test files; cargo test -p lightcraft-segment --lib: 37 passed; cargo test -p lightcraft-engine --features sam --lib segment: 76 passed. Not run: macOS build/clippy/tests, any run on Intel or Apple silicon Macs, wasm check (the new engine code is behind the sam feature, which the web build leaves off).

PRRT_kwDOU1ac_M7JIdhs: Removed the unused objc2-foundation dependency and its Cargo.lock edge; objc2-metal's MTLDevice feature already brings the NSArray API. Not compiled for macOS here.
PRRT_kwDOU1ac_M7JIdh4: The crate doc now says the wgpu kernels run on Vulkan / DX12 / Metal.
REVIEW: The macOS AI masks hint now follows whether the Mac can run the model on Metal (metal_usable, via Segmenter::candle_on_metal), so other Macs get the wording that names "Use the GPU for rendering", and the docs' GPU fallback example no longer names an Intel Mac. No Mac was available for this change: it has not been built or run on macOS, so the requested runs on an unsupported Mac and an Apple silicon Mac are still open.

Title, body and What's New of #6965 remain correct.

## Follow-ups
- None new.
