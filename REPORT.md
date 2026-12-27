Reviewed: 564f6a850c307d040a1e81ea80f3b776ee3d0a2c
Verdict: NOT CLEAN

Review of pull request #6942 (issue #4790) at claude/6942-d12 against merge base d646a0da8 (upstream main).

## Neighbour list (made before reading the author's report)
- Loader, every caller of load_bytes_now: open, previews, thumbnails, export, CLI render, MCP, control channel, web worker (load_bytes_decoded in apps/lightcraft-web/src/store.rs).
- Smaller copy kept in the file: decode_reduced_within with raw_copy_samples; any error falls back to the whole decode.
- The fallback to the embedded preview: preview_reason / no_preview_error, and the stored reasons read back from catalogs (UNREADABLE_PREFIXES, preview_only_cause).
- Import probe: files/fs.rs:91 (fs_hooks probe), apps/lightcraft-web/src/store.rs:156, cmd/convert.rs:100 and :234 and import/job.rs:1051 (each probes a DNG, so the header plan is Ready and nothing changes).
- Other uncapped header reads: Read Metadata (sidecar.rs:1015), main's new sidecar geometry probe (files/frame.rs:72), merge planning (merge/plan.rs, now probe_geometry).
- Raw decodes the PR says it doesn't cover: DNG conversion (cmd/convert.rs:232), denoise, the merge frames.
- Ceiling sources: Linux cgroup v1/v2, Windows installed memory, macOS (no swap known), FreeBSD sysctl, wasm32 address space (4 GB, so cap >= MAX_SAMPLES there).
The author's list matches mine. The convert.rs and job.rs probes are not in it, but they only see DNGs and are unchanged.

## Findings

1. P3 (the maintainer's finding is only partly fixed, and the reply line is not true). crates/raw/src/lib.rs:169-175 (within_error), used by files/load.rs:174 and files/probe.rs:239.
For every file whose header probe "reads samples" by header_reads_samples (craft-raw's planner gives Whole: NEF, NRW, ORF, PEF, ERF, MEF, ARW6, MRW, CRW and any file it can't plan), any RawError::Limit seen at the cap counts as OverCap. The declared sample count is never compared with the cap. So a file whose samples FIT the cap, but which hits a structural limit, still gets the memory error.
The author's report says limit (a) holds only "while it is also over the cap". The code doesn't check that.
Probe I ran (engine lib test, not pushed): a 64 x 48 uncompressed NRW whose tile tags read 4096, so check_image refuses it with Limit("image data chunks far larger than the image") at any cap. Results:
- decode_within(f, usize::MAX): Raw(Limit(..)).
- decode_within(f, 4000), where 3072 samples < 4000: OverCap.
- load_vec_within with a ceiling of 8000 bytes: "not enough memory to open this raw photo: its samples alone need more than LightCraft can ever get here". At the default ceiling it gets main's "limit exceeded: …" path.
- probe_bytes_within at the same ceiling: the import refuses it with the same memory message. At the default ceiling it is described as main does.
The same good file at cap 4000 decodes and imports, so only the structural fault separates them.
Scenario: a process with less than about 2 GB reachable (a small container, ulimit -v, a 32-bit build) opens or imports a damaged NEF, PEF or ARW6 that has a readable embedded preview. It gets a false memory error and no preview. On main it shows its preview with the limit notice, and on any larger computer it still does. This is the maintainer's P3 for these formats.
The PR text says "Only a raw whose header declares more samples than the ceiling holds is refused for memory", which isn't true for them. The REVIEW reply says "WithinError::OverCap only when the header declares more than the cap", which isn't true either.
Root cause: craft-raw reports `> limits.samples()` and its structural limits as one RawError::Limit. within_error guesses after the fact by re-running the header. For formats whose header unpacks samples it can't ask without the cap, so it guesses "cap".
Fix at the root: in craft-libs, return a distinct kind wherever the check is against limits.samples(), e.g. RawError::OverSamples { declared, allowed }. Split out the `== 0` / overflow parts that share those lines today (pef.rs:163, mef.rs:71, erf.rs:79, srw.rs:98, tiffraw.rs:36-38). Then move the rev in its own PR, and decode_within maps that one variant to OverCap, with no re-reads and no header_reads_samples.
Until then, "can't tell" must not be reported as "its samples alone need more". Two ways:
- Compare the declared width x height x cpp of the raw IFD with the cap from a plain TIFF IFD read, which unpacks nothing.
- Take main's path (the preview with its notice). That path is safe memory-wise: the capped decode unpacked nothing, and the preview is admitted on its own (load_embedded_preview_within).
Then correct the PR text and the reply. The tests only use a DNG (header plan Ready), so the half-right version shipped here passes them. Add the NRW/PEF case above within the cap.

## Nits
- crates/raw/src/lib.rs:185 header_reads_samples runs a full TIFF IFD walk (sparse::header_plan) for every raw the import probe sees, on every computer. It reads memory only and is cheap next to the probe, but it isn't needed when the cap >= MAX_SAMPLES. Asking max_samples < MAX_SAMPLES first in probe_info_within would keep ordinary imports exactly as main.
- The report's limit (a) wording: see finding 1.

## Root cause
Newest commit's fix (564f6a850): the cause is one error kind for two meanings, in craft-raw (crates/raw/src/lib.rs:351 there, Limit(&'static str)). The fix makes the loader's question typed (WithinError), which is the right place on the LightCraft side. But it fills the type in by guessing (header re-read at the cap and, where free, without it), not from the decoder.
Where the guess can't be checked (header_reads_samples), it falls back to "the cap", so it treats the symptom only for formats whose header reads nothing (DNG, CR2, CR3, RAF, RW2, ARW non-ARW6, SRW). I reached the same fault by another path (an NRW within the cap, finding 1).
That makes it a partial, symptom-level fix for the rest. The root fix is the craft-raw variant. Until it exists, use a decision that doesn't name memory when it can't tell.
Import probe (second point): probe_info_within holds the samples a header probe reads to the cap. Before, it unpacked with default limits only.
On ordinary computers (cap >= 2^30) the limits passed are identical to main's (Limits::default, same craft_raw::probe_info_with), so the probe's result is unchanged. I checked this by reading convert.rs decode_capped/decode_in against main's decode_with(Mode::Header).
A photo refused there is not imported. It is listed as failed with "not enough memory to open this raw photo: its samples alone need more…". On main that file would be unpacked during the import, which on such a process can end the app. So this refusal is acceptable, except for the false refusals of finding 1.
Merge of main in engine/src/files.rs (273375bf9): both re-exports kept (header_bin_factor, fs_frame_probe), correct, nothing lost. Main's new frame.rs:72 calls probe_info uncapped, which the author lists as a follow-up. It is main's own code, which this PR doesn't touch.

## Regression pass (whole diff against main; inputs whose result differs)
- Raw loader, cap >= MAX_SAMPLES (ordinary computers): decode limits are identical to main's. Development that can't be held (admit_raw) is now an error for every caller, including one with an embedded JPEG. Intended by #4790.
- Raw loader, low ceiling: over the cap gives a memory error (main: unpack, possible crash), intended. A structural limit in a DNG/CR2/CR3/RAF-type file gives the preview, as main does. A structural limit in a NEF/PEF/ERF/MEF/ARW6/MRW/CRW-type file gives the memory error: finding 1.
- Reduced copy (merged DNGs): a copy over raw_copy_samples is skipped for the whole decode, which is then priced. A copy refused at its own price is an error, not the larger picture. Intended, declared.
- Unsupported or damaged raw: its preview is now admitted as an image before it is decoded. On an ordinary ceiling admit_image admits it, as main shows it. The public load_embedded_preview uses Ceiling::default(), which admits all, so it is unchanged.
- Non-raw images: decode_within with the copy-pixel limit and the whole admission. A HEIF thumbnail past the ceiling falls back to the primary if that was admitted, otherwise an error. Ordinary computers: same picture as main.
- Import probe: unchanged for every raw on ordinary computers. Low ceiling: a header-reads-samples raw over the cap is refused (intended), and also within the cap with a structural limit (finding 1).
- Merge planning: probe_info became probe_geometry. ERF/MEF no longer estimate a white balance there (not used), and the size is the same.
- bin_factor: a factor whose binned_area is None is skipped for the next one or a full develop. Main picked it and then binned nothing (a full develop anyway). This changes the result only for crops smaller than the factor.
- raster get_clamped on a 0-sized image and zip_map of mismatched sizes: a default/overlap instead of a panic. Intended (never-crash).
- sysmem: new readers (address-space limit, cgroup swap, installed memory on Windows, FreeBSD sysctl). These only feed the ceiling.

## Out-of-scope follow-ups
- crates/engine/src/files/frame.rs:72 (main): uncapped probe_info in the sidecar geometry probe. Scenario: an ERF that declares 30000 x 30000 is read for its sidecar frame on a 1 GB container, and its samples are unpacked. Use probe_info_within as the import probe does. The author has it too.
- crates/engine/src/sidecar.rs:1015 (main): the same for Read Metadata.

## Checks
Run, Rust stable 1.101.0 (after rustup update stable), RUST_TEST_THREADS=2:
- cargo fmt --all --check: passes.
- cargo clippy -p lightcraft-raw -p lightcraft-engine --all-targets -D warnings: passes.
- lightcraft-raw lib tests: all pass (135, plus my local probe).
- lightcraft-engine lib tests with filters files::, load, probe, admission, memory, import: 250, 176, 39, 20, 57 and 615 passed, 0 failed.
- cargo xtask wasm: finishes, with warnings only in untouched manifests.
- Revert check: with within_error put back to the old rule (every Limit under a low cap is the cap), raw only_the_cap_itself_is_a_refusal_by_the_cap and engine a_raw_over_a_limit_of_its_structure_shows_its_preview_on_a_small_computer both fail.
- Probes, not pushed: the NRW with structural tiles within the cap (finding 1). A zero-width PEF/MEF is refused by the TIFF reader before the decoder (Invalid), so the zero parts of the "image too large" checks are not reachable that way.
- Hygiene: no CRLF, no scratch files, no other vendors' names in added lines or commit messages. No cfg(windows)/macos/wasm32 users of decode_within/probe_info_within/WithinError (whole-repo grep).
Not run: lightcraft-codecs/sysmem/raster tests (untouched since the last reviewed round), clippy for the desktop app and ui-egui, CLI/MCP end-to-end tests, the full engine suite, macOS, Windows, FreeBSD.
