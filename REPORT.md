Review of claude/6931-r1 at 1cefe84ba (one commit on f27f32806, PR #6931, Fixes #4182)

Verdict: CLEAN

What the commit does: the automatic recheck of preview-only raws (recheck::plan sets Item::keep_names) treats every
non-target photo as Member::Keeps, so a copy only gets the legacy shutter repair and the recipe adoption, exactly the
non-target branch of main's reload_ops (convert.rs on 1d6054452, lines 1037-1046). Reload from Disk (plan_ids,
keep_names false), import/commit.rs:699 and the reload_ops test callers keep Member::Follows, so the PR's Shared rule
is unchanged there. Relink (missing.rs) never used that rule and is unchanged apart from the film guard.
fill_empty_meta now skips filling camera/make or lens/lens make when the file's name is the photo's film camera or film
lens, the same states_film_gear test take_source_names already applied, so Reload (fill_missing_meta_for) and Relink's
first read (missing.rs:353) agree with the PR's rule.

Points checked:
- Recheck vs main for copies: identical (no name ops for non-targets); the recheck::apply retain to in_library photos
  also maps to Keeps, as on main. include_same_file_copies only extends source_targets, keep_names carries over; the
  only Item constructor is plan_ids (reload.rs:194).
- Missed device names: a copy with an empty name was not filled under Follows either (Shared treats empty as own), nor
  on main. The film guard only fires when the file's name equals a non-empty film camera/lens, which the PR already
  treats as film gear; an empty file name never matches.
- whats-new wording matches Reload's behaviour.

Findings: none.
Nits: none.
Out-of-scope follow-ups: none.

Checks run:
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: pass.
- cargo test -p lightcraft-engine --lib, RUST_TEST_THREADS=2, filters reload (64), relink (49), recheck (51),
  convert (70), import (528, 1 ignored as before): all pass.
- Revert checks: with keep_names left false in recheck::plan, recheck_keeps_a_copys_camera_and_lens_names fails
  ("the copy keeps its names"); with the four film guards removed from fill_empty_meta,
  a_read_does_not_fill_an_empty_device_with_the_film_gear fails ("the film gear is not the device"). Both pass restored.
- Hygiene: no CRLF, no scratch files.
Not run: full engine suite, ui-egui, mcp, wasm check, xtask layers/assets/parity, Windows/macOS.
