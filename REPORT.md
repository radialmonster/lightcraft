# 6941-w6: the browser's render worker gets the photo's stored infrared choice

Branch claude/6941-w6, head 4be0785f85755159b9134e280f9ff91819d7ef78, base f9b6cafa14a07077e82e6be1c3939210a38b29ee
(claude/6941-w5). One commit, no merge of main. Handles finding 1 of claude/report-6941-w5-review.

## Finding confirmed
apps/lightcraft-web/src/wire.rs (at f9b6caf): WireJob had `infrared` only (line 34); from_job filled it (168); the worker
decoded with `RawDecode { dcp: None, outliers, infrared, lens, ..Default }` (357), so `infrared_photo` was false there.
On the web an imported profile is never applied (dcp: None), so a photo stored as infrared under a `dcp:` profile has its
look off (quick.rs:172 uses_infrared) and, without the stored answer, starting_colour_for_photo(.., false, false) picked a
typical camera's colour in the worker, while the in-page loader (store.rs, `..with`) and its DNG export stayed neutral.

## Root cause
Symptom: worker render in typical colour. Why: its decode got infrared_photo = false. Why: WireJob, the only thing that
crosses to the worker, had no field for it; f9b6caf split one flag into two (look vs stored choice) in the engine and its
sources (RawDecode, SourceRef::File, DecodedSource), but the wire is a hand-written copy of those and kept only the first.
Deeper: the worker also built its DecodedSource from loose locals beside the RawDecode, a second place to forget a field.
Fix: the field crosses the wire from every source kind that knows it (File, Loaded, Fit; false for Smart and Demo, which
have none), and the worker builds its decoded source's flags from the very RawDecode it decoded with (one value, so a
field can't reach the source without reaching the decode or the other way). Other symptoms of the same cause: the source
cache inside the worker held the typical-colour decode under the key of the neutral one; its key needs no new part,
because source_identity already carries "infrared-kept-tone" (media/quick.rs:224) for such a photo. None left that I know.
Other RawDecode fields this pull request adds or reads: it adds only infrared_photo (git diff d646a0da8..HEAD on
media/source.rs). The loader reads dcp, infrared, infrared_photo; dcp is None on the web on main too (no imported profiles
in the browser, outside this pull request); infrared, outliers and lens already crossed. Nothing else to fix.

## Neighbour list
- wire.rs from_job: changed (File/Loaded/Fit filled, Smart/Demo false).
- wire.rs WorkerCore::render decode + DecodedSource: changed.
- wire.rs source_key: not affected, source_identity already differs for such a photo.
- workers.rs:521 the only production builder, via from_job: covered. workers.rs:93 parses JSON: covered (serde default).
- Jobs from an older page (no field): serde default false, i.e. today's behaviour; tested.
- Inline loader store.rs (?workers=0): already keeps it (`..with`). Engine sources (media/cache.rs): already fill it.
- cfg(windows)/macos/wasm32 users of WireJob or the worker DecodedSource: none besides workers.rs (grep over apps, crates).
- Demo/Smart sources: no stored choice. GPU path: same decoded source, not affected.

## Changed
apps/lightcraft-web/src/wire.rs: `#[serde(default)] infrared_photo` on WireJob, filled in from_job, passed in the
worker's RawDecode, decoded source flags taken from that RawDecode. Test a_job_sends_the_infrared_look_and_not_the_stored_choice
becomes a_job_sends_the_infrared_look_and_the_stored_choice: for File, Loaded and Fit jobs of a photo stored as infrared,
with and without a profile, the job sent through JSON carries the look and the stored choice; under a profile the worker
decodes such a job (from stored file bytes) and its decoded source holds the stored choice without the look; a job without
the field reads false. The worker test file is a PNG, so it can't show the colour itself; the colour rule is pinned by the
engine's a_stored_infrared_photo_without_its_look_opens_in_its_dng_exports_colour.

## Test runs
Passes with the change (wire:: 18 passed). Fails with: (a) nothing filled in from_job, i.e. the wire before the change
(the field must exist to compile; a test of the whole revert can't compile) - wire.rs:741; (b) only File filled, Loaded
and Fit not - wire.rs:741; (c) wire filled but the worker decodes without it - wire.rs:749. All three run and failed.

## Checks
Ran with rustc 1.101.0 (rustup update stable): cargo test -p lightcraft-web --lib wire:: (18 passed, RUST_TEST_THREADS=2);
cargo fmt -p lightcraft-web --check (clean); cargo clippy -p lightcraft-web --all-targets -D warnings (clean);
cargo check --target wasm32-unknown-unknown -p lightcraft-web (passes; only dead-code warnings in ui-egui, not touched here).
Not run: the web crate's full test suite (only wire::), engine (unchanged), desktop app clippy (unchanged crate), xtask ci.

## New issues
None.

## Reply (thread PRRT_kwDOU1ac_M7J6VNX)
Fixed in f9b6caf and 4be0785. The starting-colour fit takes two answers: whether the infrared look is active (the fit
policy) and whether the photo is stored as infrared (never a typical camera's colour); every loader passes the stored one,
the value the DNG export uses as `neutral`, so a stored infrared photo whose chosen profile is gone opens with the neutral
fallback, as its DNG. In the browser the render workers now receive that stored choice with each job and decode with it,
as the in-page loader does. Photos that aren't infrared are unchanged. Tests:
a_stored_infrared_photo_without_its_look_opens_in_its_dng_exports_colour, a_job_sends_the_infrared_look_and_the_stored_choice.

## PR text
No sentence of the PR text, docs or What's New is made wrong by this change.
