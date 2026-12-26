# PR #6942, round d1 (Fixes #4790)

Branch claude/6942-d1, head afa12fb229b108c0ee7a804026bb7d17b4f3ae79, base dc2fa3d7dab3b26f29782af5e2cdae1981f43d06
(the PR head). One commit on top; no merge or rebase.

## What changed, per finding

1. Binned raw priced from the active area (maintainer P2, thread JHhi3): valid. `Reads::Raw` now carries the
   binned picture's pixel count (`binned: Option<u64>`) instead of the factor. `raw_header` (admission.rs) takes the
   factor `header_bin_factor` chooses and asks `lightcraft_raw::binned_area(info.crop, info.active_area, k)` for the
   area the binning really reads; `decode_floor` prices mosaic + that count x 13 bytes.
2. `jpeg_components` in the description (thread JHhi5): body text only, see "PR body" below. No code change.
3. A refused raw skipped the embedded-preview fallback (thread JIKhy): valid. In `load_bytes_now` (load.rs), a raw
   refused for memory now returns the camera's embedded JPEG the same way the unsupported-variant path does
   (`load_embedded_preview`, not marked reduced); only a raw without one returns the memory error. Looked once more:
   the image path (load.rs `admit()` for non-raws) has no embedded preview to fall back to; HEIF's thumbnail is
   already handled by the copy path.
4. Refusal message (thread JIKh1): valid. The soft arm now reads "more than LightCraft can ever get from this
   computer's memory and swap (X GB)". The address-space arm already named LightCraft.
5. ERF/MEF unpacked twice (thread JIKh6): fixed without a decoder change, by skipping the second pass.
   `admission::header_unpacks_samples` is true for ERF and MEF (their header probe in the pinned craft-raw reads the
   samples for the white balance: craft-raw erf.rs:99, mef.rs:90). For those the loader now decodes once and admits
   from the decoded image's info (`admission::admit_raw`, which prices exactly as the header read does) before
   developing. The mosaic is no less guarded than at the PR head, where the probe already held it. NEF/PEF partial
   sample reads in the probe are left as they are (small, header-time reads; not in this finding's fix).
6. Doc comments in binned.rs (thread JIKh8): valid. block_layout's and can_bin's comments moved back onto their
   functions; binned_area keeps its own.
7. HEIF test returned silently (thread JIKh9): valid. It now calls `lightcraft_testkit::skip!(Feature, ...)` first.

What's New: the #4790 entry adds that a refused raw shows the camera's embedded preview when it has one.

## Tests

New, engine lib:
- `memory::admission::tests::a_binned_raw_is_priced_from_its_default_crop`: a 400 x 300 Bayer DNG with a
  100 x 75 default crop, 50 px preview (bins by 2): priced at mosaic + 50 x 37 x 13 B, below the active-area price,
  and admitted and loaded under a ceiling between the two.
- `files::tests::a_raw_refused_for_memory_shows_its_embedded_preview`: a DNG with an embedded JPEG under a 2 KB
  ceiling loads its preview; the same raw without a preview gives the memory error; with room, the raw is developed.
- `memory::admission::tests::a_decoded_raw_is_priced_as_its_header`: `admit_raw` from a decoded DNG's info gives the
  same answer as `admit_file` from its header at and just below the floor, binned and whole; a DNG is not routed
  through the decode-first path.
- `a_picture_past_memory_and_swap_is_refused` now asserts the new wording (8.0 GB, "LightCraft can ever get", no
  "together").
Fails without the change (run): with the binned price, the fallback and the message reverted, the crop test, the
preview test and the message test fail (3 failed, 12 passed). The `admit_raw` test was not run reverted: it calls new
functions. There is no synthetic ERF/MEF fixture, so the single unpack for those formats is not exercised by a test.

## Checks

Run, all ok: cargo fmt --check (engine, raw); cargo clippy -D warnings --lib --tests for lightcraft-engine and
lightcraft-raw; engine lib filtered to memory::admission, a_raw_refused_for_memory and reduced (17 passed); raw lib
filtered to binned (4 passed). All at RUST_TEST_THREADS=2.
Also run, ok: cargo check -p lightcraft-engine -p lightcraft-raw --target wasm32-unknown-unknown (one dead-code warning, in
import/job.rs RestoreError, a file this change does not touch). `cargo xtask wasm` itself was not run.
Not run: the full engine and raw suites, `cargo xtask ci --quick`, clippy for Windows/macOS targets or with the heif
feature, the ui-egui suite, and any real ERF/MEF file (the corpus isn't downloaded here).

## Replies

PRRT_kwDOU1ac_M7JHhi3: Fixed: the binned price now uses the pixel count of `binned_area` for the chosen factor (the default crop), not the active area; a test with a small crop under a ceiling between the old and new prices loads the preview.
PRRT_kwDOU1ac_M7JHhi5: Fixed in the description: `jpeg_components` is replaced by `jpeg_decode_buffers`, and `decode_copy`, `decode_reduced_within`, `binned_area` and `RawInfo::can_bin` are listed.
PRRT_kwDOU1ac_M7JIKhy: Fixed: a raw refused for memory now shows its embedded JPEG as the unsupported-variant path does, and only a raw without one returns the memory error; tested with an injected small ceiling.
PRRT_kwDOU1ac_M7JIKh1: Fixed: the message now says "more than LightCraft can ever get from this computer's memory and swap (X GB)", and the test checks it.
PRRT_kwDOU1ac_M7JIKh6: Fixed without a decoder change: ERF and MEF, whose header read unpacks the samples, are now decoded once and admitted from what was decoded before they are developed, so their samples are unpacked once as before this PR.
PRRT_kwDOU1ac_M7JIKh8: Fixed: the block_layout and can_bin doc comments are back on their own functions.
PRRT_kwDOU1ac_M7JIKh9: Fixed: the test records `skip!(Feature, ...)` before returning when HEIF decoding is off.
REVIEW: The maintainer's binned-price finding is the first thread and is fixed as described there (binned_area's real size, small-crop test with an injected ceiling); the merge conflict with main is left to be resolved separately.

## PR title and body

Title: unchanged.
Body (the full current body was not available here, so these are the edits):
- Replace the line "codecs: jpeg_components reads a JPEG's colour components from its markers" with
  "codecs: jpeg_decode_buffers (and DecodeBuffers) gives the buffers a JPEG decode holds, read from its headers;
  decode_copy decodes an image's embedded thumbnail only when it fits a limit, before reading it".
- In the raw entry add: "decode_reduced_within refuses a reduced copy over a sample limit before reading it;
  binned_area gives the area and size binning reads; RawInfo::can_bin answers can_bin from the header".
- Where the body says a binned raw preview is counted at its own size, make it: "A binned raw preview is counted at
  the size of the area binning reads (its default crop), beside its mosaic."
- Add: "A raw refused for memory shows the camera's embedded preview when it has one, as a raw that can't be decoded
  does. Epson ERF and Mamiya MEF, whose header read unpacks the samples, are decoded once and admitted from what was
  decoded before they are developed, so their samples are not unpacked twice."
- Where the body notes that ERF/MEF geometry probing allocates their samples, add that the loader no longer probes
  them before decoding.

## Follow-ups

- A raw with OpcodeList1/2 bins through `normalized()`, which holds a float copy of the whole mosaic beside the
  samples (lightcraft-raw lib.rs, `normalized`); the binned price does not count it (from c4, still open).
- The embedded preview a refused raw falls back to is decoded without admission (files/preview.rs:76), as it was
  before this PR; an extreme embedded JPEG would not be priced.
- NEF and PEF header probes still read some samples before the full decode (lightcraft-raw lib.rs probe_info docs);
  small, but a second partial read per load.
