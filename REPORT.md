# PR #6942, round d2 (Fixes #4790)

Branch claude/6942-d2, head 3f20bc2cb10e4a77a0c90f19e6887d77b4af16d1, base dc2fa3d7d (PR head), on top of claude/6942-d1
afa12fb22 plus one commit. No merge or rebase.

## Root cause and change
afa12fb22 returned the camera's embedded JPEG from load_bytes_now for any raw refused for memory, for every caller
(export, Smart Preview builds, WB/Auto measurements, source caches), with raw = false facts and not marked reduced,
and it hid the Smart Preview fallback in media/source.rs, which runs only on an error. Per the orchestrator's
decision the fallback is removed: a refused raw returns the memory error to every caller, as at dc2fa3d7d.
- files/load.rs: the `refused` closure is gone; the whole-raw path is `admit()?` again. ERF/MEF keep the single
  decode and admit_raw; on refusal the decoded mosaic is dropped before the error returns (match by value).
- files/tests.rs: the preview-fallback test is replaced; load.rs gets a test-only `load_vec_within` (full read).
- docs/whats-new.md: the "(a raw shows the camera's embedded preview instead ...)" words are removed.
Everything else of afa12fb22 is kept (binned price, message wording, doc comments, HEIF skip).

## Tests
- files::tests::a_raw_refused_for_memory_is_an_error_although_it_holds_a_preview: a DNG with an embedded JPEG under
  a 1 KB ceiling is a memory error for a full read (usize::MAX, as export) and for a display read (96 px); with room
  it develops as raw (info.raw) both ways.
  Run against afa12fb22's load.rs (only the test helper added): FAILS at the full-read assertion (tests.rs:1441, Ok
  returned). The display assertion comes after it and was not reached in that run.
- Smart Preview fallback test: not added. SourceRef loaders read the process ceiling, with no ceiling injection,
  so a fixture is not cheap; the fallback itself is unchanged code (source.rs:477) that runs on any loader error.

## Checks
Run, ok: cargo fmt --check -p lightcraft-engine; cargo clippy -p lightcraft-engine --lib --tests -D warnings; engine
lib filtered to a_raw_refused_for_memory, memory::admission, reduced (17 passed), RUST_TEST_THREADS=2.
Not run: wasm check (wasm32 target not installed in this container), full engine suite, cargo xtask ci --quick,
ui-egui suite, any real ERF/MEF file (no fixture).

## Replies (for d1 + d2 together)
PRRT_kwDOU1ac_M7JHhi3: Fixed: the binned price now uses the pixel count of `binned_area` for the chosen factor (the default crop), not the active area; a test with a small crop under a ceiling between the old and new prices loads the preview.
PRRT_kwDOU1ac_M7JHhi5: Fixed in the description: `jpeg_components` is replaced by `jpeg_decode_buffers`, and `decode_copy`, `decode_reduced_within`, `binned_area` and `RawInfo::can_bin` are listed.
PRRT_kwDOU1ac_M7JIKhy: Not done, on purpose: the loader's callers (export, stored Smart Previews, white balance and Auto measurements, caches) take what it returns as the photo, the refusal depends on the memory of the moment, and a photo whose raw data can't be decoded is only affected at sizes past the ceiling. A refused raw stays a memory error for every caller, so an export fails with the reason and a photo with a Smart Preview falls back to it; a test checks the error for a full and a display read of a raw that holds an embedded JPEG.
PRRT_kwDOU1ac_M7JIKh1: Fixed: the message now says "more than LightCraft can ever get from this computer's memory and swap (X GB)", and the test checks it.
PRRT_kwDOU1ac_M7JIKh6: Fixed without a decoder change: ERF and MEF, whose header read unpacks the samples, are decoded once and admitted from what was decoded before they are developed (a refused mosaic is dropped before the error returns), so their samples are unpacked once as before this PR.
PRRT_kwDOU1ac_M7JIKh8: Fixed: the block_layout and can_bin doc comments are back on their own functions.
PRRT_kwDOU1ac_M7JIKh9: Fixed: the test records `skip!(Feature, ...)` before returning when HEIF decoding is off.
REVIEW: The maintainer's binned-price finding is fixed as in the first thread (binned_area's real size, small-crop test with an injected ceiling); a raw refused for memory stays an error for every caller, so exports fail with the reason and Smart Previews still stand in; the merge conflict with main is left to be resolved separately.

## PR title and body
Title: unchanged. Body edits:
- Replace "codecs: jpeg_components reads a JPEG's colour components from its markers" with "codecs:
  jpeg_decode_buffers (and DecodeBuffers) gives the buffers a JPEG decode holds, read from its headers; decode_copy
  decodes an image's embedded thumbnail only when it fits a limit, before reading it".
- In the raw entry add: "decode_reduced_within refuses a reduced copy over a sample limit before reading it;
  binned_area gives the area binning reads; RawInfo::can_bin answers can_bin from the header".
- Where the body says a binned raw preview is counted at its own size: "A binned raw preview is counted at the size
  of the area binning reads (its default crop), beside its mosaic."
- Add: "A raw refused for memory is an error for every caller, also when it holds an embedded preview, so an export
  fails with the reason and a photo with a Smart Preview falls back to it. ERF and MEF, whose header read unpacks
  the samples, are decoded once and admitted from what was decoded before they are developed."
- Where the body notes that ERF/MEF geometry probing allocates their samples, add that the loader no longer probes
  them before decoding.

## Follow-ups
- OpcodeList1/2 binning holds a float copy of the mosaic via `normalized()` (lightcraft-raw lib.rs) that the
  binned price does not count.
- The embedded preview of an undecodable raw is decoded without admission (files/preview.rs:76).
- Convert to DNG / Copy as DNG decode the raw with no admission (cmd/convert.rs:258, export/prepare.rs:653).
- NEF/PEF header probes still read some samples before the full decode.
