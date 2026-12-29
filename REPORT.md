# #6997, round w5: the units of Find Film Defects' counts in the command help

Branch claude/6997-w5, head 93fbf52d07f28218aada1f3ec375b9058b1cda4b, base e584d314d863112360796f46a12694d9ee514c6d (the pull request's head) plus one commit. No merge of main. No behaviour change.

## What changed
crates/engine/src/cmd/film_defects.rs:585, the `spot.findFilmDefects` description only. "(the counts are of findings, and a long one takes several spots" now reads: "added and overLimit count spots: those added and those the spot area limit left out, a long finding's spots all or none; skipped's counts and capped count findings, capped those a limit left out; a long scratch is one finding and several spots".

Each count checked against the code:
- added: `d.spots.len() - over_limit` (film_defects.rs:572), and `d.spots` holds one entry per spot. So it counts spots.
- overLimit: `+= spots.len()` for each finding whose spots don't all fit (film_defects.rs:569). So it counts spots: a scratch in three spots adds 3.
- skipped.weak … parallel: from film_dust detection, one per rejected candidate. So they count findings.
- skipped.duplicate: `+1` per finding that `accept` refuses with a covered piece (film_defects.rs:409). So it counts findings.
- skipped.noSource: `+= usize::from(mine.len() < wanted)` per finding (film_dust.rs:1357). So it counts findings.
- capped: film_dust::pieces `+1` per finding past the 400-spot cap (film_dust.rs:1344, 1354), plus `select`'s count of findings past max_findings (film_dust.rs:1131). So it counts findings, under either limit; hence "a limit" in the text.
docs/film-defects.md:102-110 (the guide) already said this and agrees, so it is unchanged. No generated command list carries this description: grep for "the counts are of findings" finds only the spec. docs/parity-checklist.md cites only the id. No test reads the text.

## Root cause
The help text gave one unit ("findings") for every count, but `added` and `overLimit` are computed per spot.

## Checks (rustc/clippy 1.98.1, the newest stable here; rustup update found nothing newer)
- cargo fmt -p lightcraft-engine --check: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- cargo test -p lightcraft-engine --lib -- film_defects command (RUST_TEST_THREADS=2): 101 passed.
Not run: other crates (unchanged), wasm (no shared code changed), the ui-egui suite. No new test: the change is text only, and AGENTS.md rule 27 says not to test wording.

## Thread reply
PRRT_kwDOU1ac_M7J8AzP: The command help now says that `added` and `overLimit` count spots (a scratch in three spots adds three, all or none), and that `skipped`'s counts and `capped` count findings. This matches docs/film-defects.md and the code (film_defects.rs:569-572, film_dust.rs:1344-1357).

## Pull request text
Unchanged: the body and What's New don't give the units.
