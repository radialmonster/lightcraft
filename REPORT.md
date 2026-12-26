# Report 6020-6021: face cache memory check

Two separate changes, two branches (one change does not settle both).

## claude/6020-fix (Fixes #6020)
Head b949ba3ac2f70ddda9742f8af42034ef901918ce, base upstream/main 47d9fef1ba0863ad34ed246e7f08b36e9cc82767.

Root cause: Index::load (crates/engine/src/faces_index.rs) refused a cache that did not fit in free memory by
clearing everything, so Index::needs said every face needed embedding; the scan then embedded them all into the memory
that was short. A deeper cause: the only retry of a failed load was inside save(), which runs only with unsaved work,
so once the faces were known not to need embedding nothing would ever retry the load.

What changed:
- A load refused for memory (up front, or part way) now reads only the face keys (about 64 bytes each instead of the
  2 kB+ of a 512-number face) into Index::held, when they fit; needs() is false for them, forget_photos takes them
  out (those faces are embedded again), and a successful load clears them. If even the keys do not fit, it behaves as
  before (logged).
- The record reading loop moved into a read_back helper, shared by the load and the key pass.
- New Index::retry_failed_load / load_due; the background scan step (cmd/face_recognize.rs) calls it every tick, so
  the cache loads once there is room without needing a save; a success clears last_save_error.
- Module doc and a What's New entry.

Test: faces_index::tests::faces_of_a_cache_refused_for_memory_are_not_embedded_again_and_load_later. Fails without the
fix (key pass disabled: panics on the "not embedded again" assertion), passes with it.

Checks run: cargo fmt; cargo clippy -p lightcraft-engine --all-targets -D warnings (clean); engine lib tests filtered
"faces_index" (25 pass) and "face" (141 pass, 2 ignored as before); cargo check --target wasm32-unknown-unknown -p
lightcraft-engine (clean). cargo xtask ci --quick ran and failed at clippy in ui-egui test files this branch does not
touch (clippy "drop of a non-Drop value" at point_color_controls_tests.rs:271, history_sdk_action_tests.rs:375,
date_picker/interaction_tests.rs:524, icon_button_tests.rs:191 and others), so this already fails on main; its later
steps (tests, layers, assets, parity) did not run. The ui-egui suite was not run. The app was not launched.

## claude/6021-fix (Fixes #6021)
Head 8e7c99300ee348f7ebce2c4a74752877a66d68e2, base upstream/main 47d9fef1ba0863ad34ed246e7f08b36e9cc82767.

Root cause: crate::memory::total_ram and available_ram had no Windows branch, so free memory was None there and the
face cache was held to UNKNOWN_MEMORY_LIMIT (4 GiB).

What changed: crates/sysmem win32 module calls GlobalMemoryStatusEx (SAFETY comment in the existing style, repr(C)
MEMORYSTATUSEX, dwLength set); sysmem::effective_total / available return the installed and available physical memory
on Windows; engine memory.rs uses them on Windows as on Linux. Side effect: the default memory budget on Windows is now
a quarter of RAM capped at 1.5 GiB (it was always 1.5 GiB), the same rule as the other systems; merge and export
memory sizing get a real total too. Docs: architecture.md sysmem line, What's New entry.

Test: sysmem windows_reads_its_physical_memory (cfg(windows)). It could not run here, so it was not run against the
fix or reverted; it was only type-checked.

Checks run: cargo fmt; cargo clippy -D warnings for lightcraft-sysmem and lightcraft-engine --all-targets on Linux
(clean); cargo clippy --target x86_64-pc-windows-gnu -p lightcraft-sysmem --all-targets and -p lightcraft-engine (lib)
(clean: type-checked only, nothing ran on Windows); sysmem tests (28 pass); engine lib tests filtered memory,
faces_index, merge (132 pass); wasm32 check of engine and sysmem (clean). Not run: xtask ci --quick (fails on main as
above), the Windows CI leg, any Windows run.

## Follow-ups
- crates/ui-egui test files: clippy's drop-of-non-Drop lint fails `cargo xtask ci` clippy on current main (files listed
  above).
- crates/engine/src/memory.rs:93 NeighbourMemory samples memory only on Linux; on Windows the loupe look-ahead still
  has no live reading, though sysmem::available now gives one.
- Windows job-object memory limits (the Windows counterpart of a cgroup limit) are not read.
- macOS: available_ram returns installed RAM, not free memory, so the face cache's "fits in free memory" check there
  compares with the whole RAM.

## Draft PR 1
Title: Keep a face cache refused for memory from being embedded again

Body:
Fixes #6020

When the face cache was too big for the free memory, its load was refused with nothing kept, so the scan embedded
every face again into the memory that was already short, and saving stayed refused. The only retry of the load
happened inside a save.

Now a refused cache has its face keys read (a small fraction of the memory of the faces themselves), so those faces
are not embedded while it waits; a forgotten photo's faces still are. The background scan retries the load on its own
timer, so the cache loads once there is room even when nothing new waits to be saved. If even the keys do not fit,
it works as before.

Tests: new faces_index test, fails without the change. Ran fmt, clippy -D warnings for lightcraft-engine, the face
and faces_index engine tests, and the wasm check. `cargo xtask ci --quick` stops at clippy in ui-egui test files this
PR does not touch (also failing on main); its later steps did not run.

## Draft PR 2
Title: Read the physical and available memory on Windows

Body:
Fixes #6021

LightCraft could not read memory on Windows, so the face cache assumed 4 GiB was free and a larger cache never
loaded: every face was embedded again at each start. sysmem now calls GlobalMemoryStatusEx and the engine uses the
installed and available physical memory on Windows as it does on Linux. The default memory budget on Windows now
follows the same rule as elsewhere (a quarter of RAM, at most 1.5 GiB).

Tests: a Windows-only sysmem test. It was type-checked for x86_64-pc-windows-gnu but not run; the Windows CI leg
should run it. Ran fmt and clippy -D warnings on Linux and the Windows target, sysmem and engine memory tests on
Linux, and the wasm check.
