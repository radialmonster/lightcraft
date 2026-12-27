Reviewed: 8419699f60b0a9c6c073c0f32881abd6787e2e86
Verdict: CLEAN

Scope: the brief asks only for a review of the new commit 8419699 on top of d9 (5b4a4ae, reviewed CLEAN in claude/report-7015-d9-review). It changes one line, apps/lightcraft/src/quit_intent.rs:67: AtomicUsize::fetch_update -> try_update. Per the brief, the rest of the PR got no new regression pass. The author's report branch claude/report-7015-d10 did not exist on origin when this review ran.

Neighbour list (own): the callers of QuitIntent::menu_read (apps/lightcraft/src/menu_queue.rs:45 and :60). It compiles under cfg(any(target_os = "macos", test)), so it is checked on macOS builds and in Linux test builds. Other atomics in the repo: a text search of the whole tree finds no fetch_update left. try_update is already used on main in crates/engine/src/camera_profiles.rs:658, cmd/trash.rs:46, segment/worker.rs:296 and :382, and crates/ui-egui/src/panels/left/local.rs:1134 and :1141.

Root cause
The cause is that newer stable Rust deprecated Atomic*::fetch_update under the name try_update, and clippy -D warnings turns the deprecation into an error. Renaming the call removes the cause: it is the same method under its new name. Probe: a small program on Rust 1.95 (the repository's rust-version, checked in Cargo.toml at the merge base) and on 1.101.0 stable calls try_update(SeqCst, SeqCst, |n| n.checked_sub(1)) twice on 1. Both print "Ok(1) Err(0) 0", the same Result<prev, current> contract and argument order (set_order, fetch_order) as fetch_update. So the counter still saturates at 0 and the result is still ignored. No ordinary case changes. A text search finds no fetch_update left anywhere in the tree, so no other spot would fail in the same way.

Findings: none.
Nits: none.
Out-of-scope follow-ups: none.

Checks run:
- rustup update stable -> rustc 1.101.0 (2026-12-22). cargo +stable clippy -p lightcraft -p lightcraft-gpu -p lightcraft-ui-egui --all-targets -- -D warnings: clean on x86_64 Linux. These are the crates the PR touches, the desktop app included. Since menu_read is cfg(test) on Linux, the changed line was checked.
- cargo +stable fmt --all -- --check: clean.
- cargo +stable test -p lightcraft quit: 15 passed.
- rustc 1.95 and 1.101 -D warnings on the try_update probe above: both compile and behave the same.
Not run:
- clippy for aarch64-apple-darwin (cross). Building ring's C code needs an Apple cc, which this Linux image lacks. So the macOS-only modules of the PR (native_menu.rs, finder.rs, the macOS branch of window_gpu.rs) were not linted with the newest toolchain here. They were not changed by this commit.
- Windows and wasm checks: not run (this commit doesn't touch them).
- No revert test: this is a rename, and there is no behavioural test for it to fail.
