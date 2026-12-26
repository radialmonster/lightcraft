# Review of claude/6942-d1, commit afa12fb22 (PR #6942, round d1), against its parent dc2fa3d7d

Verdict: NOT CLEAN

The binned price, the message wording, the ERF/MEF single decode, the doc comments and the HEIF skip are settled.
The embedded-preview fallback for a raw refused for memory (thread JIKhy) is not settled at the root. It is applied
in load_bytes_now for every caller, with no flag, so an error that stopped exports and Smart Previews now turns into a
silent success made from the small camera JPEG. It also hides the Smart Preview fallback that worked before.

## Findings

1. High: export, print and full-size reads now silently come from the camera JPEG.
   crates/engine/src/files/load.rs:111 and :121/:129. `refused` is used whatever `allow_reduced`, `max_edge` and
   `denoise` are, so load_vec (export, usize::MAX) gets Ok((jpeg, SourceInfo::default(), reduced = false)).
   Scenario: a 200 MP raw whose whole decode is over the ceiling (or any raw under a ulimit or 32-bit or web
   ceiling). Before: export failed with the memory message. Now: Export writes a file made from the embedded JPEG,
   with raw = false, as-shot 6500 K / 0 and native_long None (export/prepare.rs:100-107 warns only for from_proxy).
   The photo's Kelvin white balance and raw settings are applied to a rendered 8-bit picture, at the JPEG's
   resolution, and nothing tells the user.
   The unsupported-variant path is safe only because import marks the catalog `preview_only`
   (files/probe.rs:251). That gives the "Preview only" pill and notice (ui-egui panels/detail.rs:469, edit.rs:343),
   develops_raw() false (the settings are edited on the rendered scale), and a separate cache and Smart Preview
   identity (smart.rs raw_interpretation, media/quick.rs:191). A memory refusal has none of these, and it is
   transient: the ceiling is this process's and changes with swap, ulimit, build and machine.

2. High: a raw with a Smart Preview no longer falls back to it.
   media/source.rs:475-481 uses the smart preview (`fallback`, set in media/cache.rs:553 for every file photo) only
   when the loader returns Err. Scenario: a big raw has a Smart Preview (a sensor proxy, raw = true), and its full
   decode is refused. At the PR head the loupe and export rendered from that proxy, with correct raw facts. Now the
   loader returns Ok(camera JPEG), and the proxy is never tried. That is a regression of something that worked.

3. Medium: wrong facts are cached and stored under the raw's identity.
   - The source cache is keyed by media/quick.rs source_identity, which has no "came from the preview" bit. A JPEG
     source cached at Preview or Full is cut into thumbnails (media/cache.rs:523-531 SourceRef::Fit). The rendered
     thumbnails then go to the disk cache under the raw's key, and they outlive a later rise in the ceiling.
   - Session::source_info (media/session.rs:1054-1063) reads the cached facts. With the fallback cached, develop.wb
     (cmd/develop.rs:1044-1056) stores presets on the relative scale (6500*t/5500) and Auto WB measured from the
     JPEG, and normalize_wb writes them as Legacy. When the raw later decodes with raw = true, those settings are read
     on the other scale, so the photo's white balance is wrong. The same holds for preset WB partials
     (develop.rs:308, presets.rs:993) and sync_same.rs:25.
   - The level can change the facts: a thumbnail at a small edge is binned and admitted (raw = true), but the
     loupe's Full level falls back (raw = false). The same photo's WB scale, as-shot and colour then change between
     levels.

4. Medium: the errors that replace the memory message are misleading.
   - Build Smart Previews: encode_smart (cmd/previews.rs:1502-1505) now says "source interpretation changed; use
     Reload from Disk". Reload re-probes, the header reads fine, and nothing changes.
   - AI Denoise export: the pair loader gets the preview with no twin, and source.rs:449-451 says "the cached AI
     Denoise picture could not be read; clear the denoise cache". Both errors were the memory message before.

Smallest rule that keeps the fallback for display only: in load_bytes_now take `refused` only when the read is a
display read, that is `allow_reduced && denoise.is_none()` (the load_vec_reduced loader, never export, pair or
Smart Preview builds). Return it with `reduced = true`. Then export re-reads it uncached (session.rs:1018-1027) and
gets the memory error, encode_smart refuses it ("need the original source"), and every other caller keeps the
memory error, so the Smart Preview fallback in source.rs:475 works again. Measuring commands (develop.wb Auto,
auto tone through source_now) and Session::source_info should not take facts from a source that came from the
preview. Simplest: do not cache it as a source, or treat a `reduced` source as having no facts (fall back to the
catalog-derived `source_info(photo)`). The test files/tests.rs:1441 asserts `!reduced` for the fallback, so it
enshrines the current behaviour and needs to change with the fix.

## Raw flags, white balance and orientation of a refused raw

- Raw flags and white balance: SourceInfo::default() (raw = false, 6500 K / 0), while the catalog still says
  develops_raw. These are inconsistent; see findings 1 and 3.
- Orientation: load_embedded_preview orients by the JPEG's own tag, else the file's EXIF orientation
  (files/preview.rs:5-10). The decoded raw uses raw.orientation (load.rs:269). This matches the unsupported path, but
  there the catalog's size comes from the preview, and here it comes from the raw's default crop. If the embedded
  JPEG's aspect differs from the crop (masked borders, a camera's own crop), normalized crops and masks land
  differently in the fallback. That is minor next to 1-3.

## ERF/MEF and binning

Kept as before. decode_reduced_within still runs first (load.rs:113). For ERF/MEF the one decode is admitted through
admit_raw, which uses the same raw_header as admit_file, and bin_factor/binning below are unchanged. The binned
price now uses lightcraft_raw::binned_area with the same crop/active as bin_factor_of (files/colour.rs:58-65) and
RawImage binning (raw/src/binned.rs:52), so price and decode agree.

## Replies and PR text

- JIKhy ("as the unsupported-variant path does"): not true as stated. That path also marks the photo preview_only,
  shows the notice and develops on the rendered scale. This one does none of it, and it also applies to exports.
- whats-new.md:9-10 places "(a raw shows the camera's embedded preview instead ...)" inside "opening, previewing or
  exporting it now fails". That says exports of such raws succeed from the preview. With the fix above, scope the
  sentence to viewing.
- The other replies (JHhi3, JHhi5 description, JIKh1, JIKh6, JIKh8, JIKh9) match the diff.

## Nits

- load.rs:120-123: on the ERF/MEF refusal, `decoded` (the whole mosaic) is still alive while the preview JPEG is
  decoded. Drop it first (match by value) to lower the peak.
- The new doc comment (admission.rs header_unpacks_samples) and the commit message name camera makers' formats
  ("Epson ERF and Mamiya MEF"). Check whether the lane rule against vendor names covers these; "ERF and MEF" is
  enough.

## Out-of-scope follow-ups

- The embedded preview is decoded without admission (files/preview.rs:76): an extreme embedded JPEG is not priced.
  This was already noted by the author and predates the PR.
- Convert to DNG and Copy as DNG decode the raw with no admission (cmd/convert.rs:258, export/prepare.rs:653).
  Scenario: a raw refused for viewing can still be decoded whole by these commands. They are not affected by this
  commit.

## Checks

Run: read the diff and traced the callers (loader, source refs and smart fallback, cache keys, export, Smart Preview
build, develop.wb, presets, sync, merge, convert); cargo fmt --check for lightcraft-engine and lightcraft-raw (ok);
looked for CRLF in the diff (none).
Not run: builds, clippy, lib tests, wasm check, reverting tests. The findings were settled by reading, as the brief
asks, so I made no claim that needs a run. The ERF/MEF path was not run (no fixture).
