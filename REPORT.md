# PR #6942 round c1 (Fixes #4790)

Branch: claude/6942-c1. Head 38f9ddb2d, one commit on the PR head 5b580bdc65329c1fb40d51b6f815f6ed2eef72e7 (not rebased, main not merged).

## What was decided
One admission rule for all six threads: each decode step is priced as the loader takes it, by the loader's own choice, never a copy of it. Where the choice is known only once the decoder reads the file (a HEIF thumbnail, a DNG's smaller copy), that decode runs under the decoder's own pixel or sample limit, derived from the ceiling, and the step it falls back to is priced in its turn.

- Raws (PRRT_kwDOU1ac_M7JDhXt): new raw::probe_geometry_image (the geometry probe as a sample-less RawImage). Admission asks files::binned_by on it: bin_factor, filtered by the opcode rule binning applies. The loader uses binned_by too. The binned floor is the mosaic beside the binned crop and its mask. Full size needs no special case: bin_factor at usize::MAX never bins.
- DNG smaller copy (PRRT_kwDOU1ac_M7JDhXp): no craft-libs API names the chosen copy before decoding it, so pricing is conservative, as the brief allows. New raw::decode_reduced_within passes craft-raw's Limits::max_samples = ceiling / 14 bytes (2 per sample plus a 12-byte float pixel each, which is exact for a one-sample copy and about 2.3 times too strict for an RGB copy). A larger copy errors before it is read, and the whole raw is then admitted. The second probe at fallback is gone (review nit 3 of r1).
- Images (PRRT_kwDOU1ac_M7JDhXw, PRRT_kwDOU1ac_M7JDhXy): new lightcraft_codecs::decode_within(bytes, opts, memory) and decode_floor. For a JPEG, dct_shrink (taken out of decode_for_fit) and fit_target/linearized_fitted (taken out of finish) are shared with the decoder. The floor is the decoded samples (reduced or full, 8- or 16-bit) beside the fitted picture, or a full-size picture for CMYK, an ICC profile that needs CMS, or a fit over half the decoded width. Other formats: the full float picture, as before. HEIF: the thumbnail decode gets max_pixels = memory / 18, and the primary is checked only when there is no thumbnail. New error Error::OutOfMemory {width, height, need}. Engine admission::decode_image words it as admit does. jpeg_components and Reads are removed.
- Ceiling (PRRT_kwDOU1ac_M7JDhXq): container swap is now its own field (container_swap). reachable = min(max(2 x RAM, RAM + host swap), hard), where hard is the tighter of v1 memsw and v2 RAM + swap.max. The old test "never less than twice its memory" (memsw 5 GB, RAM 6 GB) is replaced by the opposite assertion, because the thread asks for exactly that change.
- Windows lint (PRRT_kwDOU1ac_M7JDhXm): crc32, png_with, zlib_zeros, dng_with and the ulimit test are now one #[cfg(target_os = "linux")] mod address_space in apps/lightcraft-cli/tests/it/cli.rs.
- decode() with no limit skips the floor, so headers are not read twice.
- docs/whats-new.md: the bullet is reworded (twice RAM but never past a container's limits; previews counted as really read) and rewrapped to the file's width (r1 nit 4).

## Tests, each confirmed failing with its fix undone
- PRRT_kwDOU1ac_M7JDhXq: admission a_containers_limit_on_memory_and_swap_binds fails with the old reachable formula ("a container without swap holds no more than its memory").
- PRRT_kwDOU1ac_M7JDhXt: admission a_raw_preview_is_priced_by_the_loaders_binning (synthetic X-Trans DNG 600 x 400: 300 px is unbinnable and refused, 256 px bins by 3 and is admitted, Bayer bins by 2) fails with the old 2x rule (unwrap_err on Ok).
- PRRT_kwDOU1ac_M7JDhXp: files::tests exports_never_develop_a_dngs_reduced_copy gains a 256 px request whose 600 px copy does not fit a 2 MB ceiling. It fails with the sample limit removed (the copy decodes).
- PRRT_kwDOU1ac_M7JDhXw: codecs roundtrip a_jpeg_preview_counts_the_samples_it_decodes (400 x 300 RGB JPEG at 100 px, memory between the fitted picture and the floor) fails with the samples left out of the floor.
- PRRT_kwDOU1ac_M7JDhXy: codecs heif a_thumbnail_that_fits_is_decoded_where_the_photo_would_not fails with the primary checked before the thumbnail (OutOfMemory on the thumbnail request).
- PRRT_kwDOU1ac_M7JDhXm: compile-only. It was not run on Windows.
- Also new: an_image_is_refused_by_its_decoders_floor (engine message on a PNG). The other admission tests were reshaped to the new API with the same relations.

## Checks run
- cargo fmt --all --check: ok.
- clippy -D warnings --all-targets on lightcraft-codecs (with and without --features heif), lightcraft-raw, lightcraft-engine and lightcraft-cli: ok.
- RUST_TEST_THREADS=2:
  - lightcraft-engine --lib: 4124 passed, 12 ignored.
  - lightcraft-codecs --features heif: lib 133, it 81 (+1 ignored), all ok.
  - lightcraft-raw --lib: 130 ok.
  - lightcraft-cli --test it render_refuses: 3 ok, including address_space::render_refuses_pictures_past_the_address_space_limit.

## Not run
- cargo xtask wasm: the wasm32 target is not installed in this container (the check failed at wincolor/fetch for that reason). The full xtask ci did not run either.
- Windows and macOS, the PR's CI, a real HEIF from a camera, a real merged DNG, a real cgroup container.

## Follow-ups (not in this PR)
- crates/codecs/src/jpeg.rs decode_for_fit: when craft_jpeg answers Unsupported on the reduced 12-bit path, it falls back to a full-size decode that the floor priced as reduced. Rare (only 12-bit progressive/extended); the fix is to re-check the full floor there.
- crates/codecs/src/convert.rs rgb_or_gray: a profile needing CMS whose conversion then fails falls back to the fitted linearisation. The floor counted a full picture there, so it over-counts. That is harmless, but it is not strictly a floor.
- The copy limit could be exact with a craft-libs probe of the chosen DNG copy (reduced_ifd's size and cpp), and the HEIF thumbnail with a craft-heif probe of the chosen thumbnail.

## Replies
- PRRT_kwDOU1ac_M7JDhXm: The PNG/DNG/zlib fixture helpers and the ulimit test now live together in one `#[cfg(target_os = "linux")] mod address_space`, so other platforms don't compile them. Linux clippy --all-targets is clean; I could not run the Windows lint here.
- PRRT_kwDOU1ac_M7JDhXp: Agreed. Exact pricing of the chosen copy needs a craft-libs probe, so the copy decode now runs under craft-raw's own sample limit, derived from the ceiling (conservatively 14 bytes a sample). A larger copy is refused before it is read, and the whole raw is then priced. New test: a 600 px copy for a 256 px request, under a 2 MB ceiling.
- PRRT_kwDOU1ac_M7JDhXq: Fixed. The twice-RAM allowance can no longer pass a known hard container limit: v1 memory+swap, or v2 memory plus memory.swap.max (0 means the memory alone). Container swap is now kept apart from host swap. New test: a floor above a zero-swap container's RAM, with no address-space limit, is refused.
- PRRT_kwDOU1ac_M7JDhXt: Fixed by sharing the decision, not copying it. Admission reads the header as a sample-less raw image and asks the loader's own binned_by (bin_factor plus the opcode rule), which the loader now uses as well. Test: an X-Trans 600 px raw at 300 px is priced whole and refused under an injected ceiling; at 256 it bins by 3 and is admitted.
- PRRT_kwDOU1ac_M7JDhXw: Fixed. The JPEG floor now comes from the codec's own choices, shared with the decoder: the DCT-reduction selector and the fit-while-linearising rule. It counts the decoded samples beside the fitted or full float picture (CMYK and CMS profiles at full size). Test: a preview given memory between the fitted picture and that floor is refused.
- PRRT_kwDOU1ac_M7JDhXy: Fixed. Images now decode through codecs::decode_within. HEIF decodes its own thumbnail under a pixel limit taken from the memory, and checks the primary only when it falls back. Tests: under a small budget the fitting thumbnail decodes, while a request no thumbnail covers, or a file without one, is refused.

## PR title and body
The title stays. I could not read the current PR body (this session has no GitHub API access to storytold/lightcraft), so here are replacement sentences rather than the full body:
- The floor sentence becomes: "Each step is priced as the loader takes it, by its own choices: an image by its decoder (a JPEG's decoded samples, reduced or not, beside the float picture, fitted where the conversion fits it); a raw by its mosaic beside the picture it develops, binned where the loader's own bin_factor bins it, else whole. A HEIF thumbnail or a DNG's smaller copy, known only once read, is decoded within the memory left by the decoder's own limit, and the fallback is priced in its turn."
- The ceiling sentence becomes: "memory and swap together, at least twice the memory but never past a container's hard limit (cgroup v1 memory+swap, v2 memory plus memory.swap.max)".
- Replace the "codecs: jpeg_components ..." bullet with: "codecs: decode_within and decode_floor (a refusal is Error::OutOfMemory before any pixel is decoded)". Add: "raw: probe_geometry_image and decode_reduced_within".
- Add to Not checked: "A DNG copy is priced conservatively (14 bytes a sample) until craft-libs can name the chosen copy before decoding it."
- Checks line: add the codecs heif feature tests. Say that the Windows leg and the wasm check were not run here.
