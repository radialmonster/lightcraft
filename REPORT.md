Review of claude/2307-r2 at da2aebb23 (one commit on upstream main d58fb4dc9), new PR, Fixes #2307
Compared with the earlier reviewed claude/2307-mono-colour (0f880bd0b on 82937fcdf).

Verdict: CLEAN

The difference from the earlier diff:
- colour.rs:211-214: the typical camera now needs black_and_white, a policy other than FitPolicy::InfraredPhoto, and
  spectral::names_as_shot_white (multipliers all positive and finite, AsShotNeutral or AsShotWhiteXY). policy is
  threaded into starting_colour_at; the test-only starting_colour_with and the three existing test callers pass
  StandardPhoto.
- spectral.rs: names_as_shot_white factored out of as_shot_white_through; it is the exact negation of the old
  condition, so as_shot_white_through is unchanged.
- The profiling line says which source was used; LOOK_VERSION 42 (new) and RENDER_CACHE_VERSION 106; the test model is
  now a made-up name instead of a real unmeasured body; a new test for the two guards; docs and What's New rewritten.

Points checked:
- Which photos change: only a raw with matrix_is_fallback, no accepted look, a grey JPEG, no spectral row, an as-shot
  white and not infrared. Measured bodies, DNGs with their own matrices, colour JPEGs with or without a look and raws
  without a usable JPEG take the same branch as on main.
- Infrared: the only production caller that passes the infrared policy is files::load via starting_colour_for_photo
  (infrared && no imported profile); with an imported profile the photo renders from the profile, as on main. The
  StandardPhoto paths that can write the typical matrices (with_starting_colour for Export as DNG, Convert to DNG and
  the import DNG copy) cannot carry a marked infrared photo: export/prepare.rs:592 and convert.rs:324 refuse infrared
  photos, and an import has no infrared mark yet.
- No as-shot white: names_as_shot_white is false, camera stays None, raw.color untouched: identical to main.
- Versions: upstream main (26102d4e7) still has LOOK_VERSION 41 and RENDER_CACHE_VERSION 105, so 42 and 106 are the
  next numbers; the 106 doc line sits above 105 as the file orders them. Open PRs that may claim the same numbers were
  not checked (a clash would only need the next number).
- Draft PR text matches the diff (guards, figures, versions, tests that fail reverted, checks listed). It says
  colour-JPEG renders are byte-identical and a monochrome-sensor PEF is unchanged: not re-measured here; the code path
  supports the first.
- Hygiene: no CRLF, no scratch files, no other-product names in new prose beyond camera bodies in measurement data.

Findings: none.
Nits: none.
Out-of-scope follow-ups: none.

Checks run (RUST_TEST_THREADS=2):
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings: pass.
- lightcraft-raw lib tests: 129 pass.
- lightcraft-engine lib, filters camera_preview (167 pass, 1 ignored), black_and_white (9), colour (64): pass.
- Revert checks: (a) typical camera never used: a_black_and_white_jpeg_adds_its_tone_on_top... and
  ..._outside_the_table_is_more_colourful_than_the_fallback fail; (b) as-shot guard removed:
  ..._without_an_as_shot_white_or_of_an_infrared_photo_keeps_the_fallback fails at its as-shot assertion
  (tests.rs:1215); (c) infrared guard removed: the same test fails at its infrared assertion (tests.rs:1224). All
  pass restored.
Not run: full engine suite, ui-egui, mcp, wasm check, xtask layers/assets/parity, Windows/macOS, real-file renders.
