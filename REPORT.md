# 6942-w5: report (slot B, FIX)

Head sha: a4dab8e3c3f3bcafff1d0c783733942e0891fd9d (PR #6942, fix/issue-4790). Base: the same.
Branch claude/6942-w5: NOT pushed. No code changed, as the brief asks when the header facts are not at hand.

## Finding (thread PRRT_kwDOU1ac_M7J6VKC, crates/engine/src/memory/admission.rs:143)
An SDR RGB HEIF thumbnail is priced at COPY_PIXEL_BYTES = 40 B/px (admission.rs:56-58: 16-bit RGBA 8, float RGBA 16,
float picture 12, alpha 4), so it can be refused although it fits.

## Does it hold
Yes, in principle. The cap reaches the decoder as one pixel count: Ceiling::image_copy_pixels (admission.rs:142-144)
= reachable / 40, passed by files/load.rs:411 to lightcraft_codecs::decode_within -> heif::decode_from
(crates/codecs/src/heif.rs:94-97), which sets craft_heif Options.max_pixels to it. The existing test
heif.rs:201 decode_within_holds_each_picture_it_may_pick_to_its_price already shows that a thumbnail one pixel over
the count is refused. An SDR RGB thumbnail decode holds its 16-bit RGB samples (6 B/px) and the float picture
(12 B/px), so a thumbnail between reachable/40 and about reachable/18 pixels is refused although its buffers fit.
In practice that needs a thumbnail of tens of megapixels on a 4 GB address space (wasm, 32-bit), i.e. a crafted
file; real thumbnails (320x240) are far below the cap. No failing test was committed, as no code changed.

## Root cause
The price is fixed in the engine before the decoder has picked a thumbnail, and the facts that set the real price
belong to the thumbnail item, which only craft-heif reads:
- HDR transfer (PQ/HLG, which adds the float linear copy in heif.rs:116-123): from the thumbnail item's colour
  property, read only inside craft-heif's private decode_item (craft-libs ef61dfc, crates/heif/src/lib.rs:424).
  The public probe (lib.rs:185) returns Info (lib.rs:53-64) for the PRIMARY image only, with no transfer at all.
- Which thumbnail: chosen inside decode_thumbnail (lib.rs:314-356) under the single max_pixels; the caller can't
  price candidates of different formats differently.
- Alpha: the thumbnail is decoded without alpha (decode_item(.., false), lib.rs:369), but that is private
  behaviour of craft-heif, not a header fact the caller can rely on.
So the tighter price needs a craft-libs change (report each thumbnail candidate's alpha/transfer, or take a price
per pixel by format), not a parser here. Pricing from the primary's Info could price below what the thumbnail
decode allocates, which the brief forbids. Other symptom of the same cause: an HDR thumbnail without alpha is
over-priced too (it holds 6 + 12 + 12 = 30 B/px, not 40).

## Neighbour list
- files/load.rs:411 (the only caller of image_copy_pixels): not affected, no change.
- raw copies (raw_copy_samples, COPY_SAMPLE_BYTES): not affected, priced by their own header once read.
- AVIF and other formats: one picture only (codecs/src/lib.rs:189-192), no thumbnail path.
- wasm / CLI / MCP / app: all go through files::load, unchanged.

## Checks
None run: no code changed. fmt, clippy, tests and the wasm check were not run.

## New issues
1. Title: HEIF thumbnail admission can't use the thumbnail's own format.
   Steps: a HEIF whose SDR RGB thumbnail has between reachable/40 and reachable/18 pixels, opened for a small
   preview in a process with a small ceiling (wasm, 32-bit, ulimit -v), primary over its budget.
   Result: a "not enough memory" error. Expected: the thumbnail decodes.
   Where: crates/engine/src/memory/admission.rs:56-58,142-144; craft-libs crates/heif/src/lib.rs:53-64,314-356,424.
   Needs craft-heif to report, per thumbnail candidate, alpha and transfer (or accept a price per format); then
   COPY_PIXEL_BYTES splits into SDR RGB (6 + 12), HDR (6 + 12 + 12) and with alpha. Main: has no such admission
   (it arrives with #6942), so main is not affected.

## Reply (thread PRRT_kwDOU1ac_M7J6VKC)
Agreed that an SDR RGB thumbnail holds fewer bytes per pixel than the 40 priced here. The facts that would allow a
tighter price (the thumbnail's HDR transfer, and which thumbnail the decoder picks) are read only inside the HEIF
library, which reports the primary image's header alone, so this PR keeps the conservative price for every
thumbnail. Exposing them is a library change, recorded as a follow-up; it only affects thumbnails of tens of
megapixels in a process with a small address space.

## PR text
No sentence of the PR text, docs or What's New changes.
