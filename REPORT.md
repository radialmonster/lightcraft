# PR #6942, round c4 (Fixes #4790)

Branch claude/6942-c4, head dc2fa3d7d, base 1f659676adb357f11ed77dfd10017c9b55805e8c (the PR head). One commit
settles the two new threads of threads/6942.md.

## Root cause

JPEG (PRRT_kwDOU1ac_M7JFq1h): deeper than the thread says. An arithmetic-coded JPEG (SOF9, SOF10) is decoded by
`lightcraft_codecs::decode` (the decoder library hands it to craft_jpeg; checked with the IJG sample testimgari.jpg:
decode ok), but `read_size` went through `read_header`, which refuses arithmetic frames for import. So admission
could not read its size and admitted it unpriced ("a header that can't be read admits it"), before `buffers` was ever
asked. And `buffers` priced it with `held_coefficients`, 0 for these frames, while craft_jpeg holds 32-bit
coefficients and a 32-bit float plane for every padded sample.

Raw (PRRT_kwDOU1ac_M7JFq1k): `bin_factor_of` tested only the long side; the binning (`bin`, lightcraft-raw
binned.rs) needs a block on each side of the area it reads and otherwise returns None, so the loader developed
whole what admission priced binned.

## What changed

- codecs: `read_size` for a JPEG reads the markers (`jpeg::size`): the size of every frame decode reads, arithmetic
  ones included; hierarchical and lossless arithmetic frames are still refused. `read_header` (import) unchanged.
  `read_size`'s only caller is `PhotoSize::from_header` (admission and merge planning).
- codecs `buffers`: one rule from the decoder library's own routing (`jpeg_info().whole_coefficients`): a frame it
  hands to craft_jpeg is priced through whole-image coefficients (4 x (64 + n^2) per padded block), except the 8-bit
  sequential Huffman frame whose first scan has every component (read in rows); lossless frames are refused before
  decoding and stay as they were. 12-bit pricing unchanged.
- The "look once" found one more case and it is settled by the same rule: an 8-bit sequential frame with a later
  component sampled finer than the first (routed to craft_jpeg) whose first scan lacks a component is decoded
  through whole coefficients, and was priced with zune's 16-bit `held_coefficients` (the c3 follow-up).
- raw: new `lightcraft_raw::binned_area(crop, active, k)`, the area binning reads and its binned size, `None`
  without a block on each side. `bin()` uses it, and `bin_factor_of` (loader and admission) skips a factor without
  one. A 600 x 6 Bayer strip at 64 px now bins by 6 (was 8, then fell back to a whole develop).
- codecs README: the arithmetic line says import refuses it while decode and `read_size` read it.

## Tests

- engine `memory::admission::tests::an_arithmetic_jpeg_counts_its_whole_coefficients` (header-only JPEGs, as in
  c3): a 20000 x 15000 SOF9 and SOF10 frame at 256 px are priced at least at 4 bytes a sample, above the baseline
  frame, and refused at 2 GB; the split-scan sampled-larger frame is priced with its 32-bit coefficients and planes,
  the one-scan one well below it.
- engine `a_thin_raw_bins_by_the_factor_it_is_priced_at`: for Bayer and X-Trans DNGs of 600x6, 6x600, 600x2,
  2x600, 200x150 at 64 and 100 px, a chosen factor is one `develop_binned_masked` accepts, otherwise the preview is
  priced as the whole develop; the 600 x 6 Bayer strip bins by 6 and is priced below whole.
- codecs `header::read_size_reads_an_arithmetic_jpeg`: read_header refuses SOF9/SOF10, read_size gives 33 x 21;
  a hierarchical frame still has no size.
- Fails without the change: with codecs/src, raw/src and engine/src/files reverted to the PR head, both new engine tests
  fail (arithmetic: its size can't be read, admission.rs:322; thin raw: the chosen factor gives no binning,
  admission.rs:483). Run. The codecs read_size test was not run reverted (read_size refused it by construction).
- All 12 admission tests pass with the change.

## Checks

Run, all ok: cargo fmt --check; clippy -D warnings --all-targets for lightcraft-codecs, lightcraft-raw and
lightcraft-engine; engine lib filtered to memory::admission (12 passed); codecs `it` filtered to header (13 passed);
raw lib filtered to binned (4 passed).
Not run: the full engine, codecs and raw suites, clippy with the heif feature or for Windows/macOS targets,
`cargo xtask wasm` (shared codecs/raw code changed), `cargo xtask ci --quick`, the ui-egui suite, and a decode of a
real large arithmetic JPEG.

## Follow-ups (not in this change)

- Import (`read_header`, codecs jpeg.rs `header`) refuses arithmetic JPEGs that `decode` reads; either import
  accepts them or decode refuses them. Today the CLI render and automation paths open them, the library does not.
- A raw with OpcodeList1/2 bins through `normalized()`, which keeps a float copy of the whole mosaic beside the
  samples (lightcraft-raw lib.rs:393); admission's binned price does not count it.
- If craft_jpeg answers Unsupported in the middle of a reduced 12-bit decode, the whole decode it falls back to
  holds full-size planes the reduced price doesn't count (codecs jpeg.rs decode_for_fit), from c3.

## Reply per thread

- PRRT_kwDOU1ac_M7JFq1h: Fixed, and one level deeper: an arithmetic JPEG's size wasn't read at all for admission
  (the import header read refuses it), so it was admitted unpriced. Its size is now read for planning, and every
  frame the decoder library hands to craft_jpeg is priced with 32-bit coefficients and planes, the arithmetic ones
  and an 8-bit frame with a finer later component whose first scan lacks one. Tested with header-only frames.
- PRRT_kwDOU1ac_M7JFq1k: Fixed with one rule: `lightcraft_raw::binned_area` is the area binning reads, and the bin
  selector skips a factor that gives no block on a side, so admission and the loader agree. A 600 x 6 Bayer strip
  now bins by 6 instead of falling back whole; tested over thin Bayer and X-Trans shapes.

## PR title and body

Title: unchanged.
Body: in the section on JPEG pricing, after "...decoded, and with its float picture after that, so nothing that
fits is refused.", add:

> An arithmetic-coded JPEG, which the decoder reads but import refuses, has its size read for this check and is
> priced the same way. A raw preview is binned only by a factor that gives a block on each side, so a thin raw is
> priced as it is loaded.

No other change to the body.
