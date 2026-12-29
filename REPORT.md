Reviewed: f9b6cafa14a07077e82e6be1c3939210a38b29ee
Verdict: NOT CLEAN

Review of PR #6941, step f9b6caf only (on e2af07cdf, already reviewed). The maintainer's note handled: a photo stored as
infrared whose chosen camera profile is gone took a typical camera's colour on opening, while its DNG export kept the
neutral fallback.

## Root cause
The starting-colour fit had one flag for two questions: whether the infrared look is active now (fit policy) and
whether the photo is stored as infrared (no typical camera colour); the loader could only answer the first. The step
splits them and makes the exclusion `infrared_look || infrared_photo`. That removes the cause in the engine's loader
(not a symptom fix), but the second answer must reach every decoder, and the web render worker's wire never carries it.

## Neighbour list (mine)
- files/load.rs:217 starting colour: now passes with.infrared_photo. Covered.
- load.rs:191 kept-tone fit, export DNG (export/prepare.rs neutral = infrared_photo), Convert / Copy as DNG
  (convert.rs, auto_read, negative_read:270): already the stored answer. Agree now.
- Engine sources: media/cache.rs:754-770 fills infrared_photo from the photo on every target. Smart previews, Fit and
  Loaded sources carry it.
- Web inline loader (apps/lightcraft-web/src/store.rs:151, `..with`): keeps infrared_photo. Covered.
- Web worker (apps/lightcraft-web/src/wire.rs:33, 168, 357): NOT covered, finding 1.
- Disk caches: see below.
- Other callers of starting_colour_for_photo under cfg(windows/macos/wasm32): none (grep over crates/ and apps/).

## Findings
1. Web worker still gives such a photo a typical camera's colour (wire.rs:357; WireJob has no infrared_photo).
   The web never applies an imported camera profile (store.rs:147, wire.rs:357 dcp: None), so on the web every photo
   whose settings name a `dcp:` profile is in exactly this "profile gone" state. The engine sends a SourceRef::File with
   infrared false (uses_infrared: a dcp id is selected) and infrared_photo true; WireJob::from copies only `infrared`
   (wire.rs:168), and the worker decodes with RawDecode { infrared, ..Default } so infrared_photo is false and
   starting_colour_for_photo(.., false, false) picks the typical camera. Scenario: a library with an infrared photo
   (qualifying grey camera JPEG, recorded white) under an imported profile, restored into the browser build from a
   backup; it renders in typical colour with workers on, neutral with ?workers=0 (inline loader keeps the flag) and
   neutral in its DNG export, under the same source key (wire.rs:261 keys on `infrared` only, so whichever path decoded
   first fills the cache). Main has neither (no typical colour), so this is worse than main and the maintainer's note is
   settled on desktop only. The reply text "a stored infrared photo whose chosen profile is gone opens with the neutral
   fallback, as its DNG" and the author's neighbour line "Web worker / wasm: same loader" are not true of the worker.
   Fix: add `#[serde(default)] pub infrared_photo: bool` to WireJob, fill it like `infrared` at wire.rs:168 from
   File/Loaded/Fit (false for Smart/Demo), pass it in the worker's RawDecode at wire.rs:357 and set it on the
   DecodedSource; turn the test a_job_sends_the_infrared_look_and_not_the_stored_choice (wire.rs:~683) into one that
   asserts the stored choice is sent, and fix its comment ("nothing else of the photo's infrared choice" is now wrong).
   The source key needs nothing: source_identity already holds "infrared-kept-tone" (media/quick.rs:224).

## Disk caches (brief's question)
- Written by main: main's key for this photo has no "infrared-kept-tone" (main quick.rs has none), the PR's does, so
  the render cache misses; smart previews are rewritten at look 43 (main 42). Main rendered neutral anyway. Safe.
- Written by an earlier build of this PR (e.g. e2af07cdf): same key, render cache 107, look 43, so its typical-colour
  render/smart preview of such a photo would be served again. Only builds of the unmerged branch wrote these; no
  released cache. Note: bumping RENDER_CACHE_VERSION / LOOK_VERSION at merge (already due, see the maintainer's
  "recheck look 43 and cache 107") clears them too. Not a finding.

## Regression pass (this step)
Photos not stored as infrared: both flags false, same arguments as before. Infrared look active: exclusion as before.
Stored infrared with a present profile: profile matrix is non-fallback, starting_colour_at returns first; unchanged.
Only stored infrared + profile missing (desktop) changes, as intended.

## Notes
- The new test pins the colour function, not files::load end to end (author explains no helper builds such a raw);
  it does fail on the half-right fit as the author reports (not re-run reverted by me).

## New issues
None besides finding 1.

## Checks
Ran: cargo test -p lightcraft-engine -p lightcraft-web --lib camera_preview::tests wire:: (engine 169 passed incl.
a_stored_infrared_photo_without_its_look_opens_in_its_dng_exports_colour; web 18 passed), RUST_TEST_THREADS=2;
cargo fmt --check -p lightcraft-engine (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings on rustc
1.98.1 (clean). Not run: rustup update / newest-stable clippy, desktop app clippy, wasm check, revert run of the test,
full suites.
