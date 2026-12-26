Review of claude/6942-r1 at 948364479 (one commit on 2e08a554d, PR #6942, Fixes #4790)

Verdict: CLEAN

Findings: none that refuse a photo that opens today or crash.

What I checked:
- Higher counts against what the decode really holds:
  - Raws that are not binned: load.rs develops the whole active area with the mosaic held (take_develop_balanced_masked puts the data back afterwards), so mosaic + active picture is a floor.
  - The header's `bins` is false only where can_bin or develop_binned (list3 left after lens ops are removed) also refuse.
  - A CMYK JPEG goes through convert::cmyk at full size before the fit, so a full float picture is a floor.
  - The second check at the fallback runs only when the whole mosaic is really decoded.
- cgroups:
  - `max` is None, 0 is no swap (still at least 2 x RAM), and a missing file is None. The tightest level wins.
  - A v1 memsw below the memory limit is caught by the 2 x RAM floor, and the v1 unlimited sentinel is filtered.
  - The new reachable is never above the old one and binds only where the container would OOM-kill.
- Geometry probe:
  - Only ERF and MEF change. Their craft-raw Header path gives the same geometry, CFA and crop as Full ("Equal to RawImage::info"), and the MEF test confirms it.
  - Merge planning uses only PhotoSize, which loses nothing.

Nits:
1. crates/engine/src/memory/admission.rs:126. The binned floor uses bin_need (90 % of the edge), but an X-Trans raw whose long side is 2.25-2.7 x the edge bins by 3 to only 75-90 %. The counted picture can exceed the real binned one by up to about 20 MB at 2560 px. Next to the mosaic and the file bytes held while decoding, this cannot refuse a real photo. Still, the "floor" is not strictly one. Fix: count the k=3 need (edge*3/4) when the pattern is not Bayer, or always.
2. crates/raw/src/lib.rs:139-142 and convert.rs test "the_geometry_probe_decodes_no_samples". The craft-raw ERF/MEF Header path still unpacks every sample to measure the white level (craft-raw erf.rs:106, mef.rs:104). So the probe does hold a u16 mosaic briefly, and "never holds a decode's mosaic" is not true. What it now skips is the Full decode and the WB estimate. Reword the doc and the test name.
3. crates/engine/src/files/load.rs:113-116. A thumbnail of any raw with no reduced copy (almost all raws) runs probe_geometry twice: once with reduced_copy=true, then again at the fallback. For ERF/MEF that means unpacking the samples twice before the decode. Fix: read the header once and re-evaluate the floor with reduced_copy=false. Not timed.
4. docs/whats-new.md:6-7: the rewrapped line runs past the file's line width.

Out of scope: none.

Checks run:
- cargo fmt --check: ok.
- clippy -D warnings --all-targets on raster, sysmem, raw, codecs, engine and lightcraft-cli: ok.
- Lib tests at RUST_TEST_THREADS=2: raster 69, sysmem 32 (+1 ignored), raw 130, codecs 132, engine 4124 (+12 ignored). All ok.
- cargo test -p lightcraft-cli --test it render_refuses: 3 ok.
- Revert checks, each confirmed failing with its fix undone:
  - get_clamped and zip_map tests, against the old raster code.
  - the_geometry_probe test, without the Geometry exclusion.
  - exports_never_develop_a_dngs_reduced_copy (tests.rs:1914), without the second admit_file.
  - a_container_limit_on_memory_and_swap_binds, without memsw.
  - a_reduced_preview... (the CMYK assert at line 258), with CMYK counted as plain JPEG.
  - a_raw_preview_counts_what_its_development_holds, with every raw counted as binned.
  - The admission reverts were applied together; each test failed at its own assert.

Not run:
- The wasm check and the full xtask ci.
- Windows and macOS.
- A real ERF file or container cgroup (synthetic tests only).
- Timing of the extra probe.
