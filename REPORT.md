Review 6020-6021 (claude/6020-fix at b949ba3ac, claude/6021-fix at 8e7c99300, against upstream/main 47d9fef1b)

== claude/6020-fix (Fixes #6020): NOT CLEAN ==

Findings, most severe first:

1. Every retry re-reads the whole cache file on the UI thread, every 60 s, for as long as memory stays short.
   crates/engine/src/faces_index.rs:448 and :498 call hold() after every refusal, and fail_load (:379) clears
   `held` first, so each retry_load rebuilds the key set with a full read_back over all records (:525).
   retry_failed_load is called from faces.pump (cmd/face_recognize.rs:758), which the window runs every frame
   (ui-egui/src/dialogs/faces.rs:839). On main an up-front refusal (:446) reads nothing. Measured with a scratch
   test (not committed): a 199 MB, 100k-face cache whose keys fit but faces do not costs ~60 ms per retry (debug
   build, warm page cache), and every retry repeats it. At the 16 GiB cap (~8M faces) that is a full 16 GB read
   per minute, cold on a disk or a network library a freeze of seconds to minutes each minute, plus page-cache
   churn on a machine already short of memory. The same read runs at the first load (reset, also on the UI
   thread via current_with) and at quit (Drop -> save -> retry_load, :632/:680) when unsaved faces exist. Also
   HashSet::clear keeps capacity, so during a retry the old and the new key set coexist (2x KEY_COST per face).
   Fix: keep `held` across retries (do not clear it in fail_load, only on a successful load, on reset and when
   the file changes: compare length/mtime), and make the retry check the up-front fit before touching the
   file; read keys once, ideally off the UI thread.

2. Held faces are never usable and never become work: suggestions and people silently stop for the old faces,
   with no end while memory stays short. needs() is false for a held key (:175) but get() is None, so
   faces.suggest builds its gallery from named faces only through get() (face_recognize.rs ~1034): every named
   face that lives only in the cache drops out of the gallery, and each unnamed held face answers
   {"pending": true} (:1049) while pendingPhotos is 0 and faces.index on that photo embeds nothing. An MCP or
   control caller that waits for "pending" to clear loops forever; a person sees no suggestions and only the
   old "could not be loaded; refusing to overwrite" toast. Scenario: 8 GB machine, 6 GB cache (fits in keys,
   never in faces): before, the named faces (rank 1 in pending()) were embedded again and suggestions worked
   in the session; now they never work. New faces are still scanned and embedded, but never saved (save stays
   refused), as on main. The deeper cause is that the index must hold every embedding in RAM; holding keys
   trades the memory spike for losing the feature. Fix: on a refusal for memory, load what fits, named faces
   first (they are the gallery), hold keys only for the rest, and say in save_error/status that faces are
   waiting for memory (and report held faces as not pending, or not as pending with no work behind them).

3. The pump wiring has no test: removing the retry_failed_load call in face_recognize.rs:758 fails nothing.
   The new faces_index test does fail without the key pass (verified: hold() forced off -> panics at
   faces_index.rs:1554), so the core change is guarded. Low severity.

Nits: KEY_COST 64 is below the peak of a growing HashSet<(u64,[i32;4])> without reserve (old and new tables
during a resize, ~85 B/key); "faces embedded meanwhile" are kept correctly on a later successful load
(retry_load extends with the session's entries), no finding there. The PR text says a refused cache "loads once
there is room" but does not say the old faces give no suggestions while it waits; state it.

== claude/6021-fix (Fixes #6021): CLEAN, with notes ==

MEMORYSTATUSEX layout and dwLength are right (64 bytes, repr(C), also on i686 and aarch64); the SAFETY comment
fits the crate's style; unsafe stays in crates/sysmem. Notes, not blockers:
- Windows behaviour that changes besides the face cache, missing from the PR body (the report mentions part):
  the default budget becomes RAM/4 capped at 1.5 GiB (a 4 GB machine drops from 1.5 GiB to 1 GiB, and every
  cache share with it: thumbnails, stages, faces_worker count at faces_worker.rs:102); merge_room now uses 3/4
  of available physical memory (merge.rs:610), so panoramas on a busy machine are smaller or refused where
  they were sized from 8 GB before; export now refuses sizes heavier than installed RAM
  (export/prepare.rs:368/445) where it ran before. All match Linux; say so in the PR text.
- Busy machine: ullAvailPhys counts free plus standby but not what Windows can get by trimming other working
  sets or from the compression store, so it is conservative. A face cache under 4 GiB that loaded on main is now
  refused when available memory is below its size (e.g. 2 GB cache, 1.5 GB available): on main without 6020
  that brings back the "embed everything again" symptom of #6020 on Windows. Land 6020 (fixed) first or say it.
- 32-bit: not a release target (only x86_64 and aarch64 Windows workflows). On a 32-bit build total_ram would
  saturate to usize::MAX and avail_phys can exceed the address space; harmless today.
- Nit: crates/sysmem/Cargo.toml description still says only cgroup limits.
Test windows_reads_its_physical_memory is cfg(windows), never ran here; type-checked only (clippy on
x86_64-pc-windows-gnu clean). It can only fail if the call fails, which is reasonable for an FFI smoke test.

== Together ==
They do not merge cleanly: both add a section at the top of "## Unreleased" in docs/whats-new.md (git
merge-tree: content conflict, keep both). No code overlap. Semantically 6021 makes 6020's refused-for-memory
path reachable on Windows for caches under 4 GiB, so finding 1 and 2 of 6020 then also hit Windows users.

Out of scope follow-ups:
- memory.rs:93 NeighbourMemory samples only on Linux; Windows could use sysmem::available now (main).
- xtask/src/ci.rs:27,49 still shell out to powershell for memory on Windows; sysmem now answers directly.
- faces_index load (main, faces_index.rs ~450 on main): a cache that fits only partly is dropped whole by
  fail_load instead of keeping what was read.

Checks run: fmt --check (both); clippy -D warnings --all-targets for lightcraft-engine (6020) and
lightcraft-sysmem + lightcraft-engine (6021); clippy -D warnings --all-targets for lightcraft-sysmem on
x86_64-pc-windows-gnu (6021, type-check only); engine lib tests filtered faces_index (6020: 25 pass; 6021: 24
pass), memory (36 pass) and merge (86 pass) on 6021; sysmem tests (28 pass, 1 ignored); wasm32 check of
lightcraft-engine for both (same warnings on both, none new); 6020 test re-run with the key pass disabled
(fails as it should); scratch timing test for the retry re-read (removed). Separate target dirs per branch.
Not run: any Windows execution of the new test, the Windows CI leg, cargo xtask ci, the ui-egui suite, the app.
