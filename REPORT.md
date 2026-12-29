Reviewed: 93fbf52d07f28218aada1f3ec375b9058b1cda4b
Verdict: CLEAN

PR 6997 (#2556, spot area limit), round w5. Reviewed only the new commit 93fbf52d0 on top of e584d314d (judged CLEAN by report-6997-d6-review). It changes one string: the spot.findFilmDefects description at crates/engine/src/cmd/film_defects.rs:585. No code changes.

Neighbour list: the spec text is shown in command help, MCP tool listing and the control channel. A grep finds the old phrase "the counts are of findings" nowhere else (no generated list to update). docs/film-defects.md already gives the same units. No test reads the text.

Each count's unit checked against the code:
- added: d.spots.len() - over_limit (film_defects.rs:572). d.spots holds one entry per spot, so the unit is spots. True.
- overLimit: += spots.len() per finding group that SpotBudget::admit_all refuses (film_defects.rs:567-570; groups are made by chunk_by on finding, film_defects.rs:552). Spots, all or none per finding. True.
- skipped.weak..parallel: per rejected candidate in film_dust detection, so findings. True.
- skipped.duplicate: +1 per finding that accept refuses (film_defects.rs:409). Findings. True.
- skipped.noSource: += usize::from(mine.len() < wanted) per finding (crates/pipeline/src/film_dust.rs:1357). Findings. True.
- capped: film_dust::pieces +1 per finding past max_spots (film_dust.rs:1344, 1354) plus select's findings past max_findings (film_dust.rs:1131), summed at film_defects.rs:513. Findings, under either limit ("capped those a limit left out"). True.
- With add: false, added and overLimit are 0 (film_defects.rs:540-541), which the text doesn't contradict.

Root cause
The old help gave one unit ("findings") for every count, but added and overLimit are counted per spot. The new text names the right unit for each count, so the cause is fixed.

Findings: none.

Notes
- "a long finding's spots all or none" is about the spot area limit (the context is overLimit). A finding that loses a piece for want of a source is still added in part (film_dust.rs:1349-1358) and counted in noSource. That's consistent with the text, but a reader could take "all or none" more broadly. Wording only; doesn't block.

New issues: none.

Checks
- cargo fmt -p lightcraft-engine --check: ok.
- cargo test -p lightcraft-engine --lib -- command (RUST_TEST_THREADS=2): 68 passed, 0 failed.
- Not run (per the brief, text-only change): clippy, wasm, other crates, ui-egui suite.
