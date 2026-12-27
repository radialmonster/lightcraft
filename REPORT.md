Reviewed: 714c9abf54d1f56308f4c9a21b8d0594daacec46
Verdict: CLEAN

review-6942-d11: PR #6942 (#4790) at claude/6942-d11. The head is 1d8d473e7 (d10, reviewed CLEAN in claude/report-6942-d10-review) plus one merge of upstream main b51c8c56f. Old merge base e8d58db2d, new merge base b51c8c56f. Only the merge was reviewed; the d10 work was not repeated.

Neighbour list (mine, made before the author's report)
- The conflicting files: engine files/load.rs (load_bytes_now's first line, helpers above it), raw convert.rs (decode_in's sample read), sysmem limits.rs (module doc), docs/whats-new.md.
- Main's new readers and decodes since e8d58db2d: probe.rs preview_reason (uses lightcraft_raw::probe, which only reads the format), convert.rs finish_sony_ycbcr_wb/unapplied_ycbcr_wb (metadata), load.rs look_camera_rgb/fujifilm_dynamic_range (tags of a raw already admitted), load_vec_for_look (a new loader entry), and ui-egui immich.rs's thumbnail decode (decode_thumbnail on downloaded bytes).
- Main's new allocations on the load path: none of picture size. camera_rgb is a 3x3 matrix plus an Arc'd table.
- The PR's clippy.toml ban on direct craft_raw reads, checked against main's new code.
The author's list has all of these except the Immich decode (see follow-ups).

Merge check
- The PR's diff before and after the merge: the added and removed lines (sorted) of e8d58db2d..1d8d473e7 and b51c8c56f..714c9abf5 are identical except for the limits.rs doc paragraph, where the PR's cgroup_swap sentence now follows main's rewrapped text. Both diffs are 29 files, +2453 -108. Nothing was lost or added.
- load.rs: main's `let (dcp, for_look) = (with.dcp, with.for_look);` is kept, then the PR's may_reduce and admit lines. look_camera_rgb and the doc for load_bytes_now (main) sit beside load_vec_within/load_vec_reduced_within (the PR, cfg(test)). fujifilm_dynamic_range reads `bytes` before `drop(bytes)`, after admit_raw, so main's look code runs only on a raw that was admitted.
- convert.rs decode_in: the PR's counted read (reads::decode_with under the sample cap), the geometry probe without the ERF/MEF white-balance decode, and `mode != Mode::Full` emptying samples, with main's (img, balanced_with) tuple and finish(bytes, ..). decode_reduced passes both max_samples (PR) and balanced_with (main). finish_sony_ycbcr_wb only reads TIFF tags: nothing to price.
- limits.rs: main's code (active and inactive file pages) and its tests are untouched; only the doc paragraph was joined.
- whats-new: the PR's entry first, main's entries unchanged.
- New callers on main: load_vec_for_look goes through load_vec, which passes Ceiling::of_process(), so it is priced. No new production caller of craft_raw::decode*/probe_info outside raw/src/reads.rs (grep). The clippy rule is kept and clippy is clean.

Regression pass
The merge doesn't change any condition, filter, default or message of the PR. Every line differing from main is the d10 diff, whose regression list (memory unknown: same as main; known ceiling: the memory refusals #4790 intends) is in the d10 review and still holds: main's changes don't touch admit_file, admit_raw, the caps or the decode_within pickers.

Root cause
Taken over from the d10 review, which I agree with: the HEIF picture is picked in the codec and the price now reaches the picker on both branches through one entry point (codecs decode_within); the TIFF page is priced by the same default_page the decoder opens; a raw's stand-in is admitted and decoded from the same bytes; a raw's samples are capped inside the counted decoder read. For the merge itself: the two sides met because both add an input to load_bytes_now's first line and both change the single raw sample read in decode_in. Each side's meaning is kept (above), so nothing is a symptom fix.

Findings
None.

Nits
None.

Out-of-scope follow-ups
- Immich thumbnails are decoded without asking the memory ceiling: crates/ui-egui/src/immich.rs:403 (main). A server that sends a huge "preview" image is decoded by decode_thumbnail (fitted to THUMB_EDGE, capped only by DecodeOptions' default max_pixels). It's main's code, which this PR doesn't touch, and it doesn't load a library file, so it isn't a finding. Pricing it through decode_within/jpeg_decode_buffers would extend #4790 to downloads.

Checks (at 714c9abf5, RUST_TEST_THREADS=2)
Run, passing:
- cargo fmt --all --check.
- cargo clippy -p lightcraft-raw -p lightcraft-sysmem -p lightcraft-engine --lib -D warnings.
- lightcraft-raw lib: 134 passed.
- lightcraft-sysmem lib: 33 passed, 1 ignored.
- lightcraft-engine lib (codecs heif feature), filters memory:: files:: merge::: 330 passed, 1 ignored.
- Line-diff comparison of the PR before and after the merge; CRLF check of the changed files (none).
Not run: clippy --all-targets and the codecs crate's tests (the merge didn't change codecs), the wasm check, the full engine/ui-egui suites (out of memory here), and the CLI integration tests. Revert runs weren't repeated: the merge adds no fix or test.
