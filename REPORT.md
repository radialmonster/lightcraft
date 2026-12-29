# 6941-w5: stored infrared photo, chosen profile gone

Branch claude/6941-w5, head f9b6cafa1, base e2af07cdf46205f49b9c86977a0d46680d374fda (PR head). One commit, no merge of main.

## Finding confirmed
files/load.rs:220 (at e2af07cdf) passed `with.infrared && dcp.is_none()` to starting_colour_for_photo. `with.infrared` is
media::uses_infrared (quick.rs:171): false whenever a DCP id is selected, even when that profile is missing and `dcp` is
None. So a photo stored as infrared, selected profile gone, qualifying grey camera JPEG: exclusion false, typical camera
colour (colour.rs starting_colour_at, `!infrared`). Its DNG export passes `neutral: infrared_photo` (export/prepare.rs:417):
neutral fallback. Confirmed by the new test against the half-right fit (below): the fit chose another matrix.

## Root cause
starting_colour_for_photo had one bool for two questions: which fit policy (is the infrared look active now) and whether
the photo may take a typical camera's colour (is the photo infrared as stored). The loader could only answer the first.
Now the function takes both (`infrared_look`, `infrared_photo`); the exclusion is `infrared_look || infrared_photo`, the
policy is `infrared_look` only. The loader passes `with.infrared_photo` (the stored answer, media::infrared_photo), the
same value the DNG export uses as `neutral` and the kept-tone fit at load.rs:191 already uses.
Other symptoms of the same cause: none left; the only production caller is load.rs (grep). With a profile present the
exclusion changes nothing: the profile's matrix makes the transform non-fallback and starting_colour_at returns first.

## Cache keys
media/quick.rs source_identity already adds "infrared-kept-tone" when infrared_photo && !uses_infrared, which is exactly
this case (stored infrared, DCP id selected): the decode was already keyed apart from a non-infrared photo; decoded_fits
(cache.rs:908) and the learn check (session.rs:1229) compare infrared_photo too. No key changed. Typical camera colour is
new in this PR, so no released cache holds the wrong colour.

## Neighbour list
- load.rs:191 kept-tone fit: already infrared_photo, covered.
- export DNG (prepare.rs:416-417, with_starting_colour_for): neutral = infrared_photo, not affected (now agrees).
- Convert to DNG / import Copy as DNG (convert.rs:567, auto_read, negative_read): infrared_photo already, not affected.
- Smart previews (smart.rs:70-71, previews.rs:1877): set both flags; RawDecode reaches the loader, covered.
- cache.rs:702-769/855 SourceRef fill: both flags from the photo, covered.
- Web worker / wasm: same loader, wasm check passes.
- cfg(windows/macos/wasm32) uses of starting_colour_for_photo: none (plain grep over crates/ and apps/).
- Photos that aren't infrared: both flags false, identical arguments to before.

## Changed
- camera_preview/colour.rs: starting_colour_for_photo takes infrared_look and infrared_photo.
- files/load.rs: passes with.infrared_photo.
- media/source.rs: RawDecode::infrared_photo doc no longer says "read only with dcp".
- camera_preview/tests.rs, cmd/convert.rs: test callers pass the extra argument; new test.

## Test
camera_preview::tests::a_stored_infrared_photo_without_its_look_opens_in_its_dng_exports_colour: grey-JPEG raw, look off,
stored infrared: As Shot, gains and matrix match its neutral DNG export, and differ from the typical one; not stored:
typical, as before. Half-right tried: exclusion from the active look only (`infrared: infrared_look`): fails (another
matrix). Not end-to-end through files::load: typical colour never applies to a DNG (look_fit.rs:33, file_local_look), and
no test helper builds a decodable non-DNG raw that names its white (the ERF builder's white is estimated, raw
convert.rs:22). Reverting load.rs alone doesn't compile (the stored answer is now a required argument).

## Checks
Ran: cargo fmt; clippy -D warnings --all-targets -p lightcraft-engine on rustc 1.101.0 stable (clean); engine lib tests
camera_preview::tests, files::, cmd::convert::tests, media::thumbnail_hash_tests (470 passed); cargo xtask wasm (passes).
Not run: desktop app clippy (no app code or signature it uses changed), full engine suite, ui-egui suite.

## New issues
None found.

## Reply (thread PRRT_kwDOU1ac_M7J6VNX, load.rs:191)
Fixed in f9b6caf. The starting-colour fit now takes two answers: whether the infrared look is active (the fit policy)
and whether the photo is stored as infrared (no typical camera colour). The loader passes the stored one,
`infrared_photo`, the value the DNG export uses as `neutral`, so a stored infrared photo whose chosen profile is gone
opens with the neutral fallback, as its DNG. Photos that aren't infrared get the same arguments as before. Test:
a_stored_infrared_photo_without_its_look_opens_in_its_dng_exports_colour.

## PR text
No sentence of the PR text, docs or What's New is made wrong by this change.
