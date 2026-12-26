Report 6020-r2: face cache too big for memory (rework after review)

Branch claude/6020-r2, one commit. Head f8028b7481530b9667fe6ab33daf535d9dc1ed36, base upstream/main ed55d2f8db8de307cd97dbfdbf71604045f237b2.
claude/6021-fix is unchanged (8e7c99300); only its PR body is corrected below.

Root cause: Index::load (crates/engine/src/faces_index.rs) refused a cache that did not fit in free memory whole,
so needs() said every face needed embedding and the scan refilled the memory that was short. The deeper cause is that
every embedding must sit in RAM: keeping only keys (the first try) lost the feature, so the fix loads what fits.

How the review's findings are settled:
1. Repeated full reads: a load stopped for memory records the file's length and modification time. A retry (pump,
   save, quit) reads the file again only when it changed or when everything (loaded plus waiting faces) fits in what
   is free now; otherwise it only stats the file and waits another 60 s. The held key set is no longer rebuilt per
   retry. The first load still runs where it did (UI thread via current_with), once per file state.
2. Held faces never usable: the cache is loaded as far as it fits in one pass, named people's faces first (an unnamed
   loaded face gives way to a named one read later; the file is read from its end); only the rest keep their keys.
   So the gallery works and suggestions go on. faces.suggest marks a waiting face {"waitsForMemory": true} instead of
   {"pending": true}; faces.index and faces.pump report waitingFaces; saveError says the faces wait for memory (own
   message, so the toast says so). Named keys come from the catalog at the model switch and before each due retry.
3. Pump wiring now has an engine test.
Nits: KEY_COST raised to 96 (resize peak). Docs say the waiting faces give no suggestions and new faces are saved
only once the cache loads.

What changed: faces_index.rs (partial load with eviction, held keys, file stamp, retry_failed_load/load_due,
read_back helper, wait message); cmd/face_recognize.rs (named_faces, pump retry, waitingFaces, waitsForMemory,
command help); docs/faces.md and docs/whats-new.md.

Tests:
- faces_index::tests::a_cache_too_big_for_memory_loads_named_faces_first_and_the_rest_later. Fails with the named
  preference off, and with the file-stamp check off (the file is read again).
- tests::face_recognize::a_cache_too_big_for_memory_keeps_suggesting_and_loads_by_itself_later. Fails with the pump
  retry removed, with waitsForMemory removed, with named preference off, and with the whole cache refused as on main.
- outdated_records_do_not_count_against_the_memory now expects a partial load where it expected a refusal.

Checks run: cargo fmt; clippy -p lightcraft-engine --all-targets -D warnings (clean); engine lib tests "face" (142
pass, 2 ignored), "faces_index" 5 runs at RUST_TEST_THREADS=2 (all pass; an earlier draft was order-dependent and was
fixed); wasm32 check of lightcraft-engine (clean, only warnings that are on main). Not run: cargo xtask ci (--quick
fails at ui-egui test clippy on main, per the first report), ui-egui suite, the app, any Windows run.

Follow-ups:
- The first load and a retry that does read the file run on the UI thread (current_with at faces_index.rs reset,
  and faces.pump); moving the load to a worker is a larger change.
- While the cache waits, new faces are not saved; appending them (the file stays valid) would be safe, only a fresh
  rewrite is not.
- From the review: memory.rs:93 NeighbourMemory samples only on Linux; xtask/src/ci.rs:27,49 shell out to powershell
  for memory on Windows.

Draft PR for #6020
Title: Load a face cache too big for memory as far as it fits, named faces first

Body:
Fixes #6020

When the face cache was too big for the free memory, its load was refused whole, so the scan embedded every face
again into the memory that was already short, and could never save them.

Now the cache is loaded as far as it fits, the faces of named people first, so suggestions keep working. The other
faces keep only their keys: they are not embedded again, give no suggestions while they wait (faces.suggest marks them
waitsForMemory, not pending; faces.index and faces.pump report waitingFaces), and load by themselves once there is
room, also when nothing new waits to be saved. The file is read again only when it changed or the whole of it fits,
so a machine that stays short of memory does not re-read it every minute. Until it loads, nothing is written to the
cache: faces found meanwhile are saved once it loads, and the save error says the faces wait for memory.

The first load still runs on the UI thread, as before; moving it to a worker is left for a follow-up.

Tests: a faces_index test (named faces first, no re-read, loads later) and an engine test through faces.index,
faces.suggest and faces.pump; each fails with the matching part of the change reverted. Ran fmt, clippy -D warnings
for lightcraft-engine, the engine face tests and the wasm check. cargo xtask ci and the ui-egui suite did not run.

Corrected PR body for #6021 (branch claude/6021-fix unchanged)
Title: Read the physical and available memory on Windows

Body:
Fixes #6021

LightCraft could not read memory on Windows, so the face cache assumed 4 GiB was free and a larger cache never
loaded: every face was embedded again at each start. sysmem now calls GlobalMemoryStatusEx, and the engine uses the
installed and available physical memory on Windows as it does on Linux.

Other changes on Windows, all matching Linux:
- The default memory budget becomes a quarter of RAM, at most 1.5 GiB (it was always 1.5 GiB). A 4 GB machine drops to
  1 GiB, and every cache sized from the budget with it: thumbnails, pipeline stages, and the number of face workers.
- Panorama and HDR merges size their working memory from three quarters of the available physical memory, so on a
  busy machine they are smaller or refused where they were sized from an assumed 8 GB before.
- Export refuses sizes that need more memory than is installed, where it ran before.
- Available memory counts free and standby pages, not what Windows could get by trimming other programs, so it is
  conservative: a face cache that loaded before may now wait for memory on a busy machine. Land #6020's fix first so
  such a cache loads as far as it fits instead of starting over.

Tests: a Windows-only sysmem test. It was type-checked for x86_64-pc-windows-gnu but not run; the Windows CI leg
should run it. Ran fmt and clippy -D warnings on Linux and the Windows target, sysmem and engine memory tests on Linux,
and the wasm check. The two PRs both add a What's New section at the top of Unreleased; keep both when merging.
