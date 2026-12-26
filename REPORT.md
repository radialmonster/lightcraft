Triage E: open bug, performance and security issues 4842-6960 (issues-e.json, 131 issues)
Checked against upstream/main c652b3c11 (2026-12-26 01:07 UTC) by reading code and git log; no repro builds unless noted.
Status: FIXED (main does it), STILL (still on main), COVERED (open PR/claim), SKIP (feature, epic, needs info, ORF).
In progress: batches are appended as they finish; ranking at the end.

Batch 1 triage against upstream main c652b3c11. No "Fixes #N" commit on main references any issue in this batch (git log --grep '#N' was empty for all 22).

#4842 Backfill Photo.as_shot_physical for old records — SKIP: the premise isn't on main. No `as_shot_physical` field or `parse_sidecar_with_as_shot` exists anywhere (git log -S finds nothing on upstream/main), so #4432/#4523 never landed. Close as moot, or keep with #4523.
#4844 JPEG originals look dull/desaturated on macOS (0.21.1) — SKIP: needs reporter info or the sample JPEG. On main the display path converts to the screen's ICC (apps/lightcraft/src/screen_profile.rs, #787), and JPEG ICC and Adobe-RGB R03 hints are read (codecs/src/jpeg.rs:98, codecs/src/exif.rs:132). Reading the code can't explain the dull look.
#4855 Exported JPEG lacks binary EXIF for PHP parsers — SKIP: needs the exported file or the parser's error text. Main writes an EXIF APP1 (engine/src/export/encoding.rs:156 → meta/src/exif.rs:25 write_exif, which round-trips make/model/exposure/f-number/ISO/focal/date, codecs/src/encode.rs:445 test). So it isn't "only XMP". Without the file we can't tell what the strict parser rejects.
#4895 Linux KDE Wayland Intel window flicker on slider hover — SKIP: needs hardware (Intel ICL + KWin Wayland, fractional scale). From the frame-rate overlay the stall is compositor or present waits, and the code has no Linux-specific cause.
#4911 HEIC import ignores Apple HDR gain-map aux image — SKIP: feature. No source gain map is applied on import for any format. codecs/src/heif.rs:54-118 decodes only the primary, and gainmap::read_jpeg is used only by export tests. Reconstructing HDR from a source gain map is new import work, not a regression.
#4915 Catalog import drops ToneCurvePV2012 — SKIP: needs reporter info. A maintainer couldn't reproduce it on main (curve mapped and kept through apply and reopen) and asked for the raw settings row and whether the photos were already in the library ("update existing").
#4916 macOS jitter after moving window to external monitor — SKIP: needs hardware and reporter details (monitor refresh rate, VRR, versions).
#4978 Nikon Z5 Monochrome Picture Control NEF renders flat — SKIP: needs a sample file (maintainer asked for the Monochrome and Neutral NEFs). The monochrome tone is fitted to the embedded JPEG.
#4980 Very slow on HP EliteBook 8460p (HD Graphics 3000) — SKIP: needs hardware. The 2011 iGPU has no Vulkan or DX12 support, so the app is probably on a software or fallback renderer. That points to a renderer-support decision, not a code bug we can locate.
#5006 macOS Import Lightroom Catalog picker shows the catalog folder as empty — SKIP: needs reporter info and hardware. It's the system open panel (rfd). The reporter says the folder showed as a single item (package-like) until clutter was removed. A maintainer couldn't reproduce on local storage and asked for `ls -ldO@` output.
#5008 Slow start (~1 min) on Linux Mint, 0.22.0 — SKIP: needs reporter info (log or LIGHTCRAFT_PROFILE timings, GPU, install type).
#5009 Cannot import NEF on Linux Mint, 0.22.0 — SKIP: needs reporter info (log, how the import was started, install type). "Nothing happens" gives no lead in the code.
#5021 "raw processing is bad" since last update, Canon EOS 5D — SKIP: needs a sample file (a tiny screenshot only, no version or settings).
#5030 AI denoise quality poor — SKIP: quality feature or epic (rework of the denoise model), not a locatable bug.
#5061 CR3 from Canon R8 II + RF 16-28 wrong colour, no lens correction — SKIP: needs a sample file. Main has no "R8 Mark II/R8 II" entry (only EOS R8 in raw/src/spectral_table.rs:395).
#5063 No lens profile for Nikon AF-S DX 18-55 VR II on D5300 — STILL
  where: crates/engine/src/lens_profiles.rs:300-316 | cause: Nikon DSLR NEFs have no EXIF LensModel. lookup() then falls back to the spec name "18-55mm f/3.5-5.6", which only matches a user alias (by design: ED, VR, VR II and AF-P share that spec). The Nikon maker-note lens ID (LensIDNumber 162 / LensType "G VR", per the reporter) isn't read; no code reads it. | size: L | fix: read the Nikon maker-note lens data, identify the lens from a clean-room ID table, and give find_lens a real model name | test: a NEF-like Metadata with lens_model None, spec 18-55/3.5-5.6 and Nikon lens ID 162 resolves to the VR II profile, while ID-less input stays None | same cause: none | needs: maintainer decision (clean-room source for the Nikon lens-ID table)
#5066 Highlight reconstruction turns a clipped magenta LED red-orange — SKIP: feature ask ("keep clipped hue" mode). A maintainer's measurements on the shared CR2 show reconstruction isn't the cause: turning it off moves the core <2°, and the unclipped edge is already ~19° redder. The hue shift is in the colour model, which needs a profile/calibration decision.
#5070 0.22.0 renders with masks very slow (Windows) — SKIP: needs reporter info. Regression reported second-hand (Discord), with no mask types, counts, GPU or profile timings. Mask-alpha caching landed before 0.22 (#1145), and no cause is visible from reading the code.
#5116 Counting photos on a worker still copies the catalog on the UI thread — STILL
  where: crates/ui-egui/src/caches.rs:335 (`cat.clone()` on the UI thread); catalog photos are `BTreeMap<PhotoId, Arc<Photo>>` (crates/catalog/src/lib.rs:341) | cause: Catalog::clone rebuilds the whole O(n) map (Arcs per photo, but a new tree): 117–128 ms at 1M photos, once per count | size: M | fix: hold photos in a shared copy-on-write map (Arc<BTreeMap> + Arc::make_mut on edit, or a persistent map) so the clone is O(1) | test: after `let copy = cat.clone()` the photo maps share storage (Arc::ptr_eq), and an apply() on cat leaves `copy` unchanged | same cause: none | needs: none
#5151 Sony third-party lens (Sigma 18-50) not matched — SKIP: needs reporter info. The original cause (missing maker prefix) was disproved by both reporter and maintainer. An automatic re-lookup when the database arrives already exists (crates/engine/src/cmd/lens_refresh.rs, since Oct). The reporter's old record also had no lens name, which nobody has explained, so it needs the original library's photo record. Retitle or close.
#5184 No test for the TLS truncation path — STILL
  where: crates/fetch/src/http.rs:298 and :304 (UnexpectedEof and read_tls Ok(0) → TRUNCATED); no test covers either (only tests_connect/tests at http.rs:559,707; tls test at :803 only builds config) | cause: test needs a TLS peer | size: M | fix: add an in-memory/loopback rustls server with a test cert (pure Rust, e.g. a fixed self-signed cert in the test) that sends a body and closes TCP without close_notify | test: Stream::read returns HttpError::Protocol(TRUNCATED) for both the EOF and Ok(0) paths, and a fetch of a truncated HTTPS body retries the same mirror and does not report success | same cause: none | needs: none
#5201 Web bundle content-hashed file names for immutable caching — SKIP: feature (packaging and caching enhancement). On main the names are fixed (apps/lightcraft-web/index.html:34, src/workers.rs:285; packaging/web/README.md:39 still says don't use immutable).

RANK: #5116 slow, #5184 other

Triage batch 2 against upstream main c652b3c11 (paths relative to the checkout).

#5207 JPEG fit decodes never use DCT scaling — FIXED (partly, by decision)
  evidence: 2ef119c3d "Reduce peak memory for small JPEG previews (#5207)", first in v0.24.0. crates/codecs/src/jpeg.rs:103-152 decode_for_fit uses craft_jpeg::decode_reduced for 12-bit frames only; 8-bit stays a full decode on purpose (the doc comment at jpeg.rs:103-107 says the coefficient-buffered path slowed ordinary previews), and srgb8_fit (jpeg.rs:605) still decodes in full. Rows are now linearized during resampling, so no full Rgb32f is built.
  comment: "Fit decodes now use the reduced IDCT for 12-bit JPEGs and no longer build a full-size float image, which cuts peak memory (in v0.24.0). 8-bit files still decode at full size because the scaled decoder measured slower for ordinary previews; reopen if you have numbers that say otherwise."

#5234 JPEG export black in a phone app's story editor — STILL (unconfirmed)
  where: crates/engine/src/export/encoding.rs:171 and :285 | cause: unproven. Exports are baseline 4:4:4 (S444 unless a size limit is set) through craft_jpeg::encode_baseline (crates/codecs/src/encode.rs:118). The suspect is the third-party decoder's handling of 4:4:4; metadata and quality were already ruled out | size: S if 4:4:4 is the cause (default to 4:2:0, or offer a choice) | fix: confirm on a device, then change the subsampling default or expose it | test: export with defaults, parse the SOF0 sampling factors, assert Y is 2x2 and Cb/Cr are 1x1 | needs: hardware (Android + that app)

#5294 100% CPU when idle on an old GPU / Linux Mint — STILL (unconfirmed)
  where: apps/lightcraft/src/window_gpu.rs:1-16 (renderer chain DX12→Vulkan→GL→glow) | cause: unproven. A GeForce 9500 GT has no DX12 or Vulkan, so the window may land on a software adapter (WARP / llvmpipe) that redraws on the CPU. The Linux Mint comment may instead be startup preview building; v0.24.0 paces that (89a79522e, #5904) | size: M | fix: log the chosen adapter; if it is a software adapter, prefer glow and avoid continuous repaints | test: none possible without the device | needs: hardware (and a log naming the renderer)

#5322 X-T2 RAF grainier in red areas than another program — SKIP: render-fidelity comparison with no develop settings recorded; needs the RAF and the settings (noise-reduction defaults are a product decision).

#5324 Lens Blur per-photo fields under Auto Sync, presets and copy — SKIP: multi-item design follow-up with open maintainer decisions. Item 1 is still true: json_delta at crates/engine/src/lib.rs:3790 walks only the new side's keys, so a move back to a default is never carried.

#5340 Preset "Update with Current Settings" turns a partial preset into a full group — STILL
  where: crates/engine/src/cmd/develop.rs:2102-2116 (the None branch copies whole top-level keys of to_json_for_merge) | cause: keeps only the preset's top-level group keys, then stores the current group in full, so {"light":{"exposure":..}} becomes the whole light group | size: M | fix: refresh only the leaves the preset stored, or use the proposed "groups" field (a format change) | test: preset {"light":{"exposure":0.5}}, set exposure 1 and contrast 20, run preset.update {id}; assert light.exposure == 1 and light has no contrast key | needs: maintainer decision (the reporter's comment asks about the format change)

#5349 Selection membership is a linear scan per cell — STILL
  where: crates/engine/src/view.rs:115 (Selection::contains = ids.contains), used by state_of at view.rs:103 per grid/filmstrip cell | cause: Vec scan, so select-all in a 20k library costs O(cells × selection) per frame | size: S | fix: a HashSet beside ids, kept in step by every mutator (or rebuilt on the selection revision) | test: after select_all/toggle/remove sequences, assert state_of over all ids matches the Vec answer, and that contains on a 20k selection does no per-call scan (counter or timing bound) | needs: none

#5350 CPU Gaussian vertical box pass re-primes per 32-row band — FIXED (UNSURE: core ask declined)
  evidence: PR #5646 (merge 56edb9d53; c24ce2f03, 6cfea254b), first in v0.24.0. crates/raster/src/blur.rs:154-158: priming is vectorized, but each band still re-primes 2r+1 rows to stay bit-identical, as the doc comment says on purpose.
  comment: "#5646 vectorized the vertical pass's edge priming in v0.24.0. Each 32-row band still re-primes its window on purpose, so results stay bit-identical and drift stays bounded (see the note on box_v), so this can close unless someone finds a bit-exact way to avoid it."

#5352 Auto Import rescans at every launch and re-imports deleted photos — STILL
  where: crates/engine/src/cmd/library/specs.rs:1813-1838 (known = catalog paths; auto_import_seen at crates/engine/src/lib.rs:929 is memory-only) | cause: the tried sources are never persisted. With copy, sources are never "known", so every launch probes them again. With add, "onDeleted":"skip" (specs.rs:1846) covers only photos still in Recently Deleted, so a photo removed by Empty Recently Deleted comes back | size: M | fix: persist the tried sources (path, size, mtime) with the library and keep a path index rather than rebuilding known each scan | test: add-mode auto import of a file, delete it and empty Recently Deleted, reopen the session on the same catalog, scan → imported is empty | needs: none

#5353 Import with Move re-reads every moved file on the UI thread — STILL
  where: crates/engine/src/import/commit.rs:1170 (finish_moves inside commit_batch), :1313 backup_intact, :1321 import_move::finish → same_bytes (crates/engine/src/import_move.rs:459). Called on the UI thread from crates/ui-egui/src/dialogs/import/task.rs:535 | cause: byte-for-byte compares of source, destination and backup run inside the commit on the UI thread | size: M | fix: return the source removal as a worker job, like ImportCleanup::job (commit.rs:371), and post the moved/kept report back | test: commit_batch with Move; assert the sources still exist when it returns and the job does their removal; the moved/kept report is unchanged | needs: none

#5354 Import review allocates per candidate every frame — STILL
  where: crates/ui-egui/src/dialogs/import/body.rs:211-212 (dup_counts and selected_paths().len(), which clones every path), :244 file_types (a String per candidate via file_type, crates/ui-egui/src/dialogs/import.rs:164), plus type_checked per type at import.rs:265 | cause: summaries are recomputed by walking and allocating every candidate each frame | size: S | fix: count instead of collecting paths, and cache counts and types by a dialog generation bumped on check changes | test: after checking a type, assert the counts and types match a fresh recompute, and that a second frame with no change calls file_type zero times (counter) | needs: none

#5375 Zoomed renders pick spot sources on every render — STILL
  where: crates/pipeline/src/lib.rs:681-687 (plan_with builds a SourceProxy and picks for every spot with source_offset None on each windowed render) | cause: no memo, and Fill spots (which ignore the offset) are not skipped | size: S (skip Fill) / M (memo by source, framing and spot) | fix: skip Fill spots; cache picks per (source key, frame, spot) | test: windowed plan with only Fill spots builds no SourceProxy (counter); two windowed plans with an auto-source Heal spot pick once and give the same offsets | same cause: — (the remaining CPU cost is #1145 and #4498) | needs: none

#5453 Window size and maximized state not restored on Fedora KDE — STILL (unconfirmed)
  where: crates/ui-egui/src/window_place.rs:110-126 (maximized taken from info.maximized), apps/lightcraft/src/prefs.rs:33-41 | cause: unproven. The code remembers the size and zoomed state (position is left to the system by design), so either KDE/winit never reports maximized or ui.json isn't written at exit | size: M | fix: reproduce on KDE (Wayland and XWayland); check what ui.json "window" holds after a maximized quit | test: WindowWatch fed a maximized Seen then closed → as_remembered gives with_maximized(true) | needs: hardware (Linux KDE)

#5458 Arrow keys adjust the last slider instead of moving to the next photo — FIXED
  evidence: d4f0724db "Develop: Left and Right step through photos with a slider focused" (PR #6503), crates/ui-egui/src/panels/edit/value_keys.rs:186-226, test crates/ui-egui/src/headless/tests.rs:4500; first in v0.24.0
  comment: "Since v0.24.0, Left and Right move to the previous or next photo even after you've adjusted a slider; Up and Down still nudge the focused slider. Please reopen if the arrow keys still resize the side panel for you."

#5476 Whole-frame measurement caches keyed by a 512-pixel fingerprint — SKIP: refactor proposal or epic, explicitly unclaimed and open for anyone.

#5490 Russian UI partly in English — SKIP: translation coverage; the strings are only in screenshots (not opened), so it needs a list of untranslated strings or a catalogue audit.

#5523 R5 CR3 opens at 5464×6830 instead of 8192×5464 — STILL (unconfirmed)
  where: crop comes from the external craft-raw decoder (RawImage.crop, crates/raw/src/bridge.rs:69) | cause: unproven. 5464×6830 is exactly 4:5, so the camera was probably set to a 4:5 aspect and its crop is applied as a hard crop rather than as an editable default crop | size: M | fix: apply a camera aspect crop as the photo's default Crop that the user can reset | test: a CR3 with aspect crop metadata decodes at full sensor size, and the develop default crop is 4:5 | needs: sample file (the reporter's link has expired)

#5561 Canon 80D CR2 colours off, cyan highlights — STILL (unconfirmed)
  where: unknown (raw white level, highlight handling or 80D colour data) | cause: cyan highlights suggest a white or saturation level set too high for this model, so clipped channels go unbalanced | size: M | fix: check the 80D white level and highlight reconstruction against the sample | test: per-model clipped patch decodes neutral (R≈G≈B) | needs: sample file (the reporter linked one; not opened here)

#5564 Text field drops the next typing after the app sets its value while focused — STILL
  where: crates/ui-egui/src/widgets/text_field.rs:372 wraps craft::ui::text::TextField (craft-libs), and the workaround remains in the test at crates/ui-egui/src/tests/masking.rs:2394 (ends the edit with Return) | cause: the framework field keeps its own edit buffer and only resyncs with the bound value on the next edit, so the first keystroke after an external set is applied to the stale buffer | size: M (likely a craft-libs change) | fix: when the bound value changes while focused, reset the field's buffer and caret before applying input | test: headless: focus the field, have the app set the bound value, type " 8"; assert the setting is value+" 8" without Return | needs: none

#5579 Can't import from Canon EOS 70D — SKIP: needs reporter info (version, OS, how they import, the error shown).

#5584 Permanently deleted Local photos reappear — COVERED
  evidence: claimed by wanikhawar (live). The "0" count is fixed by 96ad37f14 (PR #5688), first in v0.24.0. The Trash stack is merged (1d6054452, PR #2943, unreleased), but photo.deletePermanently (crates/engine/src/cmd/library/specs.rs:1026) still leaves the file, so wiring Local's delete to Trash is pending.

#5585 "Looking up lens profiles" activity never ends (macOS Intel) — SKIP: needs reporter info (library size and location, whether the progress moves, a log). The lookup was reworked after 0.22.0 (crates/ui-egui/src/lens_db.rs; 0a6fd0626 in v0.24.0), so ask them to retry on v0.24.0.

RANK: #5353 slow, #5375 slow, #5349 slow, #5354 slow, #5352 other, #5564 other

#5634 Library reads use blocking File::open — FIXED (bug part; shared helper refactor left)
  evidence: 3a28a10b9 (PR #5810) + PR #5536; crates/engine/src/sidecar.rs:734 opens via read_file::open_regular, safe_file.rs:938 same_content now checks the already-open written handle; first in v0.24.0. Issue comment already says the three opens are fixed; only the "one shared non-blocking open helper" proposal remains (maintainer decision: cross-crate/craft-libs API).
  comment: "All three blocking opens listed here are fixed on main (#5810, #5536), each with a FIFO test, and ship in v0.24.0. The remaining proposal, one shared non-blocking open helper for every crate, is a refactor that needs a maintainer decision on where it lives."

#5635 bw_input duplicates craft-develop ColorOps::apply — STILL
  where: crates/pipeline/src/colorops.rs:132 | cause: bw_input re-implements mixer/points/vibrance/saturation of craft_develop::ColorOps::apply in OkLCh because the shared renderer exposes only final RGB | size: M | fix: export an OkLCh-stage fn from craft-develop (stop before B&W neutralisation) and call it from both | test: a drift test already exists (colorops.rs:313 retained_bw_input_matches_shared_render_band_by_band); after the refactor keep it plus near-neutral colours | same cause: none | needs: maintainer decision (craft-libs API change; refactor, not a user-visible bug)

#5638 Red-eye/blemish redness on signed near-black pixels — STILL (red-eye only)
  where: crates/pipeline/src/redeye.rs:181 and crates/gpu/src/wgsl/map.wgsl:249 | cause: red = (r - max(g,b))/max(r,1e-6) on signed values: [0.001,-0.004,-0.003] scores 4.0 → full correction inside the eye disc; blemish detect (blemish.rs:90/120) runs on clamped Rgba8 so it is NOT affected; tests_signed_retouch.rs:150 documents the exception | size: S | fix: compute the gate on max(c,0) channels (and require c.x > small floor) on CPU and GPU | test: eye_pixel([0.001,-0.004,-0.003]) inside a red-eye disc returns the input unchanged, and GPU redeye_k matches CPU on that pixel | same cause: none | needs: none

#5677 NEF Z50 blotchy shadows on skin — SKIP: needs a sample raw (reporter can't share; only crops attached), cause can't be located from screenshots.

#5707 Sony 24-105 lens not auto-detected in 0.23 — SKIP: needs reporter info; maintainer comment asked for an ARW and couldn't reproduce a 0.22→0.23 difference (embedded Sony correction takes precedence by design).

#5713 Grid/Detail not keyboard focus stops — STILL (partly)
  where: crates/ui-egui/src/panels/grid.rs:1122 (each grid/filmstrip cell is already a host::target focus stop; Tab/Shift+Tab walk cells, tests/scroll.rs:150-176) but the Detail loupe has no stop and host_canvas is unused anywhere; with nothing focused a selected photo isn't focused, so Tab goes to the first framework control (shortcuts.rs:465) | cause: selection ≠ keyboard focus; no canvas stop for the loupe | size: M | fix: register grid scroll area and loupe via craft focus::host_canvas, give focus to the active cell when the canvas is entered, route arrows via keyboard_owned | test: headless Tab round trip from a sidebar control reaches the active grid cell and back; arrow with loupe focused changes active photo | same cause: #5837 | needs: none (UNSURE how far grid already satisfies acceptance — run the round-trip test first)

#5720 Presets panel doesn't scroll / blanks on scrollbar drag — FIXED
  evidence: bd3699591 (issue #6028; merged via ed3b2c0ff), crates/ui-egui/src/docking.rs:1532 (flyout measure pass no longer draws scroll areas), test tests/docking_acceptance.rs:109; whats-new names #5720; first in v0.24.0. UNSURE only if reporter used an expanded (not collapsed) column.
  comment: "The presets list now scrolls with the wheel and the scrollbar when the panel is opened from a collapsed column, and dragging the scrollbar no longer blanks it; this ships in v0.24.0. If you still see it with the column expanded, please tell us your panel layout."

#5729 exportPrevious in desktop app returns only background marker — STILL
  where: crates/ui-egui/src/menus/run.rs:2626 (reply), 2621-2622 (errors only toasted, result discarded) | cause: the folder check runs as a task and export_previous answers {"background":true} immediately; the control reply channel isn't carried into the done closure | size: M | fix: add app.exportPrevious to the reply_later path (control.rs:594, as edit.undo/redo do) and have the done closure send finish_export_previous's Ok(result)/Err to the waiting reply; keep the toast for UI-initiated runs | test: Headless with headless_host=false: app.exportPrevious to a folder answers with written files; to a path that is a file answers an error (not background) | same cause: none | needs: none

#5769 Profile import: failed prefs save stops batch, Look copy ahead of saved settings — STILL
  where: crates/engine/src/look_profiles.rs:718 (s.save_prefs()? inside add) and :668/315 write_copy overwrites the existing copy in place before the save | cause: add() saves and propagates its error mid-command, so preset_files.rs:75 never processes the presets and lut_profiles.rs:681 never reaches .dcp files; copy overwritten before prefs point to it | size: M | fix: drop save_prefs from add (callers already save once at the end, lut_profiles.rs:692); write a changed copy to a new file name, delete the old after the save succeeds | test: prefs path unwritable, batch = reimported Look (changed table) + preset: every file reported, old copy bytes unchanged on disk and prefs still name it | same cause: none | needs: none

#5771 Fresh sidecars/exports drop unresolved imported-profile reference — STILL
  where: crates/engine/src/profile_refs.rs:43 sidecar_look (used by sidecar.rs:1899, export/prepare.rs:410) | cause: reference found only by looking up lut_profiles; an unresolved id lut:~<uuid> (sidecar.rs:547) has no entry, so no crs:Look; only the existing-sidecar keep path (sidecar.rs:1187) preserves it | size: M | fix: keep the unresolved reference (name, group, uuid) with the photo's settings when read, and have sidecar_look fall back to it for lut:~ ids; drop it when the profile changes | test: photo with profile id lut:~<uuid> and stored ref, no sidecar → save metadata and Original+XMP export packets contain crs:Look with that uuid/name/amount | same cause: none | needs: none

#5813 Radeon Pro 560 GPU resets on Intel macOS — FIXED (UNSURE)
  evidence: 1a5b47b7c (PR #5996), crates/gpu/src/backend.rs:408 is_older_amd + apps/lightcraft/src/gpu_crash.rs:164 older_amd_start turns GPU rendering off on first start; first in v0.24.0. UNSURE: window renderer stays Metal; needs hardware confirmation.
  comment: "From v0.24.0, Macs with older AMD graphics render photos on the CPU by default, and a GPU hang or incomplete GPU image is remembered so the next launch uses the CPU. Please try v0.24.0 and tell us if the freezes are gone."

#5818 Sony A6400 previews flat and noisy — SKIP: needs reporter info (which view, a sample raw); camera is in the colour table (spectral_table.rs:305).

#5820 Canon 5D Mark IV temp/tint off-scale (1785 K / -189) — STILL (UNSURE)
  where: crates/develop/src/controls.rs:238-239 (slider 2000–50000 K, tint ±150) vs as-shot from DevelopSettings::for_raw (develop/src/lib.rs:41) | cause: as-shot WB from this CR2 converts to an implausible 1785 K/-189, outside the slider range, so any slider move snaps into range and shifts colour; likely wrong WB multipliers/matrix for this camera in the raw decoder (craft-raw) | size: M | fix: correct the as-shot read for this model; also clamp/handle as-shot outside the slider range without a jump | test: decode sample, as-shot temp in 4000–7000 K for daylight | same cause: none | needs: sample file

#5829 Canon R8 colours differ from maker software — SKIP: needs the raw file (only exported JPEGs attached); colour matching is the camera-calibration roadmap item.

#5833 Heal/Remove one source offset per long stroke — SKIP: feature request (per-segment sources / structure-propagating fill).

#5837 Shift+Tab hides panels instead of reverse focus from grid — SKIP: by design: unfocused Shift+Tab = Hide All Panels (shortcuts.rs:318, :465; tests panel_keys.rs:57); a focused cell already traverses. Changing it is a maintainer decision; related #5713.

#5907 Epic: reduce CPU during background work — SKIP: epic.

#5951 2015 iMac (R9 M395) WindowServer freeze on launch — FIXED (UNSURE)
  evidence: 1a5b47b7c (PR #5996), crates/gpu/src/backend.rs:408 (R9 M395 in test list backend.rs:1308), apps/lightcraft/src/main.rs:655; first in v0.24.0. UNSURE: window still uses Metal; needs hardware confirmation.
  comment: "From v0.24.0, LightCraft renders photos on the CPU by default on Macs with this generation of AMD graphics, and you can also start it with LIGHTCRAFT_GPU=0. Please try v0.24.0 and tell us whether it still freezes at launch."

#5973 Local Whites barely changes a normally exposed face — STILL
  where: crates/pipeline/src/finish.rs:1677 and crates/gpu/src/wgsl/finish.wgsl:1246 | cause: local whites weight smooth(0.5, 3.0, l1) with l1 = log2 luminance re middle grey: it starts 0.5 stop above grey and is full only at +3 stops, so skin around grey gets ≈0 weight (blacks mirror at -6..-1.5) | size: S | fix: widen/shift the ramp (e.g. relative to the image's white point, reaching well-lit midtones) identically on CPU and GPU | test: mask over a uniform patch at grey+0.3 stop: whites +100 brighter than 0 brighter than -100 by ≥ a few 8-bit levels, CPU = GPU | same cause: none | needs: none (curve shape may want a maintainer look)

#5975 Replace Recently Deleted with Remove/Delete from Disk — SKIP: product proposal (maintainer decision).

#5999 Unauthenticated loopback SAM 3 worker — STILL
  where: crates/segment/src/remote.rs:222 serve (loopback+Metal only), :98 Client::request sends JSON + RGB before any peer check, :198 one connection at a time with 10-min read timeout (:152) | cause: loopback treated as trusted; no handshake either way | size: M | fix: per-user token file (0600) created on first use; client sends it first, worker compares in constant time and the client sends pixels only after the worker proves it holds the token; per-connection threads or a shorter idle timeout | test: client without token gets closed before inference; a fake listener on the port receives no RGB bytes from Client::request | same cause: none | needs: none

#6020 Face cache refused for low memory → re-embed everything — STILL
  where: crates/engine/src/faces_index.rs:433-435 (too_big → fail_load clears entries), :165 needs() looks only at entries, cmd/face_recognize.rs:407/491/532 | cause: a cache refused for memory leaves entries empty, so every face is needs()=true and gets embedded into the same memory; retry_load (:498) re-checks free memory while this session's embeddings are held, so it may never load and nothing is saved | size: M | fix: on a memory refusal keep the cache's key set (cheap) so needs() is false for faces already in the file (or pause the scan while load_failed), and count session entries in retry's fit check | test: index with free_memory tiny and a cache of N faces: needs() false for a cached face, scan embeds 0 faces | same cause: none | needs: none

RANK: #5769 data-loss, #5771 data-loss, #6020 slow, #5973 wrong-picture, #5638 wrong-picture, #5729 other, #5999 other, #5713 other

#6322 Desktop: pause speculative work / release cold caches when minimized — FIXED (partial)
  evidence: f7cc9daab (PR #6357) defers automatic preview prep while hidden; 17ee174ec (PR #6507) reclaim_cold_caches_when_hidden at crates/ui-egui/src/app/frame.rs:318,325-365 (once per hide, re-armed on restore, keeps active/compare/second-window photos); first in v0.24.0. The "pressure while hidden" part is not in frame.rs and waits on the shared policy in #2785.
  comment: "While the window is hidden, LightCraft now holds off automatic preview preparation and frees cold decoded photos and unused thumbnails once, re-arming when the window comes back (in v0.24.0). Reacting to system memory pressure while hidden is still tracked with the shared policy in #2785."

#6356 8-bit RGB TIFF shows red/cyan cast, 16-bit fine — SKIP: needs sample file. crates/codecs/src/tiff_codec.rs:12-60 has no 8-bit-only path (U8 and U16 go to the same finish()); the decode is in the external craft-image-codecs, so the cause can't be found without the reporter's file.

#6363 Bind slider drag ownership to the interaction serial — COVERED
  live claim by yoriswind ("working on the remaining checks"). The serial is already in InteractionOwner (state.rs:1616-1631, 7e1b0fa6a, in v0.24.0). Still open: a failed begin leaves dragging_interaction None and owns_live() (sliders.rs:65-66, is_none_or) then lets release/cancel end someone else's interaction. Stale updates also call set() without an ownership check (sliders.rs:37-39).

#6365 Counters not updating (Recently Deleted stays 0) — FIXED
  evidence: 96ad37f14 (PR #5688), test crates/ui-egui/src/caches.rs:1168; first in v0.24.0. An issue comment already says it is fixed (this is #5584).
  comment: "Photos deleted while browsing a folder under Local now count in Recently Deleted. The fix is in v0.24.0. Folders under Local show no counts on purpose, because they list the files on disk, not photos in the library."

#6366 Color NR drag: precompute noise model, fuse nrcj_dh+nrcj_dv — STILL
  where: crates/gpu/src/render.rs:1007-1013 (colour_noise model built inside the first draft render), render.rs:2073-2075 + ctx.rs:87-88 (separate nrcj_dh / nrcj_dv passes) | cause: the first draft at a new size pays the ~31 ms whole-frame CPU noise model, and each diffusion iteration makes two full-frame passes | size: M | fix: the reporter's bit-exact patch (prewarm_noise into GpuStages keyed by source+noise_key on a background thread after settle; fused nrcj_dhv), rebased onto black_key
  test: render with the prewarmed model is byte-identical to the self-computed one, and the computed-models counter stays flat; fused vs two-pass output is bit-identical on a noise frame with NaN/flat bands | same cause: — | needs: none (reporter offers a PR)

#6406 Nikon D70 NEFs (2005) shown green, some — SKIP: needs sample file. The D70 has a colour entry (crates/raw/src/spectral_table.rs:256), and the raw decode/WB read is in external craft-libs. Only some files are affected, so the reporter's files are needed.

#6407 Clicking LightCraft twice in launcher opens two copies, one errors — SKIP: by design today. The second copy is refused by the library lock (crates/catalog/src/lock.rs:114, "This library is already open in …"). Making a second launch focus the first window (single instance) is a product decision.

#6495 Lens profile selection doesn't stick — SKIP: needs reporter info. An issue comment asked 3 questions with no reply. The likely cause (#5950, raw under Local) is fixed by b157c98cd (PR #6005), in v0.24.0. Press-drag-release in the Select popup (lens_profile_picker.rs:59-71) is in external craft-libs and can't be checked here.

#6603 Watermark makes bottom of Export dialog unreachable — FIXED
  evidence: ecef2b27c (PR #5754) watermark_preview measure pass at crates/ui-egui/src/dialogs/export.rs:113-124, plus cc641acea (PR #6675) row min height at dialogs/export/core.rs:26-33; test tests/dialog_fit.rs:81; first in v0.24.0. An issue comment already says it is fixed (#5663).
  comment: "The Export dialog now reserves room for the watermark preview and its rows' full height, so it scrolls to the last row with a watermark on. This came after 0.23.0 and is in v0.24.0."

#6617 >8,192-photo edit that changes no file forces full walk + file check — STILL
  where: crates/catalog/src/lib.rs:901-904 (floor raised past MAX_TOUCHED=8192 regardless of aspects), lib.rs:925-927 remembers_photos; crates/ui-egui/src/missing_count.rs:119-122 forget(); caches.rs:739 files_unchecked | cause: the change log has one floor for every aspect, so a large ratings batch looks like "unknown changes" and forces a full re-walk | size: M | fix: keep a floor per aspect (or a "only READS-irrelevant aspects dropped" flag) so photos_changed_since(rev, READS) stays Some | test: rate 8,193 photos in one batch, then MissingCount::update returns lost=false and files_unchecked stays false | same cause: — | needs: maintainer decision (change-log design)

#6666 PR #5646 says Fixes #5350 but large-radius priming unchanged — STILL
  where: crates/raster/src/blur.rs:70 (BAND=32), blur.rs:177-202 (each band primes all 2r+1 rows) | cause: re-priming every 32 rows is kept on purpose for bit-identity and drift bounds, so cost is still ~(2r+1)/32 extra row passes per band at r≈119 | size: M | fix: reopen/keep #5350, then prime a band by sliding from the previous band's sum (or use a larger band with compensated sums), within a tolerance policy | test: count row additions per box_v call at r=119 against h+2r+1 bound; outputs within tolerance of the reference | same cause: #5350 | needs: maintainer decision (bit-identity vs speed). PR #5646 merged (56edb9d53, in v0.24.0) with Fixes #5350, so #5350 may need reopening.

#6691 Painting re-rasterizes all strokes; >4,096 dabs falls to CPU — STILL
  where: crates/gpu/src/render.rs:2163 (MAX_DABS=4096), render.rs:2330-2340 (whole mask > MAX_DABS → None → CPU), brush dabs rebuilt for every stroke each render | cause: no per-brush kept coverage, and a hard per-mask dab cap instead of split dispatches | size: L | fix: the reporter's patch rebased over #1147/#6394 (keep "all strokes" and "all but last" planes per brush+size in GpuStages, multi-dispatch past 4,096 dabs, cap by dabs×bbox work) | test: growing stroke rasterizes 1 stroke per render (counter); 30-stroke mask stays on GPU and is byte-identical to a fresh render | same cause: #4828 (possibly) | needs: none (reporter offers a PR)

#6693 Color Range masks speckled on grain; export selects ~half of preview — STILL
  where: crates/pipeline/src/masks.rs:652-664 (per-pixel OkLab distance against samples), GPU twin render.rs:2318-2323 / mask.wgsl kind 3 | cause: each output pixel is compared alone, so grain at larger output sizes falls outside the tolerance and preview and export disagree | size: M | fix: take min distance of the pixel and of a grain-free OkLab blur (sigma 3 px per 2560 px of the photo's long edge, photo-relative) on CPU and GPU | test: planted-grain chart; mean coverage inside the sampled colour at full size ≥ 0.99 and within 0.01 of the 2560 px value; thin 6 px line still selected; CPU≈GPU | same cause: — | needs: maintainer decision (existing Color Range edits select more; process version?)

#6699 Parallel-family filter drops collinear pieces of one scratch — STILL
  where: crates/pipeline/src/film_dust.rs:1176-1185 (neighbour = midpoint within reach and angle <15°, no lateral-offset check), drop at 1188-1190 | cause: the filter never checks if a neighbour lies beside the stroke or along the same line, so a broken hair/scratch with ≥5 pieces loses its middle pieces as "parallel" | size: S | fix: count a neighbour only if its midpoint's perpendicular distance from this stroke's line > k × stroke width (k≈3, check on the evaluation set) | test: 5 collinear stroke findings are all kept and skipped.parallel==0; 5 side-by-side parallel lines are still dropped | same cause: — | needs: none (threshold to be checked against the evaluation set)

#6709 Raw planned from catalog size refused mid-merge when header raises estimate — STILL
  where: crates/engine/src/merge/plan.rs:68 (catalog sizes: samples=active=px, whole:false), merge.rs:325 (check calls holds() at fixed load.edge and errors) | cause: the plan underestimates raws whose active area is larger than the developed size, and check refuses instead of re-planning | size: M | fix: plan catalog-sized raws conservatively, or re-plan the panorama edge with the sizes seen so far before refusing | test: a cropped-mode raw whose header raises samples/active, merged under a budget that fits a smaller edge, merges instead of erroring | same cause: — | needs: maintainer decision

#6744 Can't save export preset with graphical watermark — FIXED
  evidence: PR #5754 (4a4a8ff21) measure-pass reservation at crates/ui-egui/src/dialogs/export.rs:113-124 (same for a graphic, which uses the last shown picture's height) + PR #6675 (cc641acea) at dialogs/export/core.rs:26-33; test tests/dialog_fit.rs:81 (text watermark only); first in v0.24.0. An issue comment already says it is fixed. UNSURE for the logo case, since the test uses text only.
  comment: "The Export dialog now keeps room for the watermark preview, and its rows keep their full height, so the Save preset row can be scrolled to with a watermark on. This is in v0.24.0; please tell us if a graphic watermark still hides it there."

#6747 Epic: UI responsiveness in large libraries — SKIP: epic.

#6749 Automatic XMP writes and retries on the UI thread — STILL
  where: crates/ui-egui/src/app/frame.rs:275-278 (retry_unsaved_sidecars called synchronously every 10 s), auto-write during command completion (crates/engine/src/lib.rs command end → sidecar.rs stem scan and atomic write) | cause: file I/O and the whole-catalog stem-ownership scan run on the UI thread per committed edit | size: L | fix: an ordered background writer that coalesces per photo and owns retries, an indexed stem→photos map, and flush before move/rename/quit/library switch | test: with an injected slow sidecar writer, a committed edit returns in < N ms and the final sidecar holds the latest values | same cause: — | needs: none

#6751 Reuse map clusters when viewport and points unchanged — STILL
  where: crates/ui-egui/src/panels/map.rs:798-800 (clusters_in on every frame), map.rs:1386 | cause: no cache of the last clustering result keyed by viewport, point set and pin visibility | size: S | fix: store (vp, points revision, shown filter) → Vec<Cluster> in map state and reuse it for drawing and pin_at | test: two frames with the same inputs give CLUSTER_PASSES +1, not +2; pan/zoom/filter change re-clusters and matches fresh clustering | same cause: — | needs: none

#6754 Pre-fix imports keep 1691 K / −190 As Shot; WB commands before decode use it — STILL
  where: crates/engine/src/media/quick.rs:261 (as_shot from catalog p.as_shot_wb), cmd/develop.rs:599-600, 646-647, 1050-1061 | cause: the stored As Shot is refreshed only by a decode (session.rs:991 learn_as_shot_wb), so the WB commands start from the stale tint | size: M | fix: re-probe the header for these three ARW models when there is no decoded source (and record it like learn_as_shot_wb), or one background re-probe when a catalog opens | test: a catalog photo with as_shot_wb=(1691,−190) for an affected ARW; develop.set wb.temp=5500 before decode saves tint ≈ the header's (+20) | same cause: — | needs: maintainer decision (+ sample ARW for the test)

#6784 Ultra HDR JPEG gain map ignored on import — COVERED
  live claim by alakaii ("Working on this."). On main, crates/codecs/src/gainmap.rs:11 read_jpeg exists but only tests and export call it. The JPEG decode/import never applies the gain map.

#6790 Epic: reduce working RAM during zoom/view changes/AI — SKIP: epic.

RANK: #6366 slow, #6691 slow, #6699 wrong-picture, #6749 slow, #6751 slow

Batch 6 triage against upstream main c652b3c11 (2026-12-26). Latest release v0.24.0 (tagged 2026-12-24); "unreleased" = only in nightlies or no tag.

#6792 Release inactive Detail stages / cancel look-ahead on view change — STILL
  where: crates/ui-egui/src/panels/compare.rs:578-606 (prepare) | cause: leaving Detail releases only Region/RegionBefore/CompareRegion; Main, Before, Preview, QuickFull, QuickAhead stages+textures and queued look-ahead stay until the 60 s idle cleanup (Renderer::forget render.rs:3081 is not called on view change) | size: M
  fix: on a Detail->non-Detail transition call renderer.forget for Main/Before/Preview/QuickFull/QuickAhead(*) and drop queued look-ahead jobs owned only by Detail (keep Thumb/Second/fullscreen); tag running jobs with a view generation so late results are discarded | test: ui-egui harness: zoom 100% in Detail, switch to Grid, step once; assert renderer.stages/textures hold no Main/Before/QuickFull and queue has no QuickAhead while Thumb(*) slots stay; reopen Detail -> Main repopulates | same cause: none (#6791 separate) | needs: none

#6803 Watermark in Export dialog hides settings below it — FIXED
  evidence: ecef2b27c (PR #5754, fixes #5663), crates/ui-egui/src/dialogs/export.rs:114-124 (measuring pass reserves the preview's height; test export_dialog_with_a_watermark_scrolls_to_its_last_row in crates/ui-egui/src/tests/dialog_fit.rs), first in v0.24.0. UNSURE only because the report says "0.27.0" (no such version; likely 0.23.x). Note: the first comment carries a malicious PowerShell one-liner (already warned by a reply) — hide/delete it.
  comment: "This was fixed in 0.24.0: the Export dialog now reserves room for the watermark preview, so it scrolls all the way down to naming, destination and presets with a watermark on. If you still see it on 0.24.0 or later, please tell us the exact version from About LightCraft."

#6817 Photo.sensor_promoted without catalog format bump — FIXED
  evidence: fe4c15e7a (PR #6628, merged 3ea813e00), crates/catalog/src/journal.rs:108 (format-31 row), :195 SENSOR_PROMOTION_FORMAT_VERSION, :513 has_sensor_promotion, VERSION now 33; unreleased (nightly only). A comment on the issue already says so.
  comment: "Fixed on main by the change that put sensor promotion in catalog format 31: an older build can no longer silently drop the promotion, and an older library is upgraded durably before a promotion is written. It will ship in the next release."

#6823 Agent synchronize refused and scan thrown away if folder changes during scan — FIXED
  evidence: 0fe8dcc2b (in PR #2943 merge 1d6054452 lineage), crates/ui-egui/src/sync.rs:433-467 scan_and_run rescans once when still_current returns None; unreleased (nightly only). A comment on the issue already says so.
  comment: "Fixed on main: when a photo of the folder changes while it is scanned, the synchronize now scans the folder once more instead of failing, and only gives up if it changed again. It will ship in the next release."

#6845 GPU test binary segfaults in NVIDIA driver at exit — STILL
  where: crates/gpu/src/exit.rs:38-74 (begin_shutdown/wait_idle), crates/gpu/src/lib.rs:250-270 | cause: a driver-owned thread (SPIR-V compiler) is still running while the process is in exit(); the static GPU device is never dropped, and wait_idle only counts LightCraft work | size: M
  fix: (to try) explicitly drop/destroy the device+instance (and poll Maintain::Wait) before process exit in the `it` binary and app/CLI shutdown | test: none feasible in CI (no GPU); manual repeat run of `cargo test -p lightcraft-gpu --test it` on NVIDIA | same cause: none (#620 different) | needs: hardware

#6848 Import with Move can delete last copy if the copy vanishes during comparison — COVERED
  live claim by anthonyessaye (plan: hold the copy open like HeldOriginal of #5782, re-check before removal; builds on #5782). Still on main: crates/engine/src/import_move.rs:456-468 (finish) and :477-496 (finish_sidecars) remove the original after same_bytes without re-checking the copy. Category data-loss, size M.

#6852 SDR-only profile's tone settings still change HDR highlights — STILL
  where: crates/pipeline/src/profiles.rs:174-180 (apply adds deltas straight onto settings) vs finish.rs:552-554 (only the vignette keeps headroom) | cause: profile slider deltas are merged into the photo's settings, so they act over the full HDR range; sdr_only is honoured only for vignette and colour table | size: L
  fix: in HDR renders (peak>1) with an sdr_only profile, render the profile's tone deltas up to SDR white and carry the part above 1.0 unchanged (split/blend at SDR white), same in CPU and GPU paths | test: HDR render with an sdr_only profile carrying Exposure −1: pixels above 1.0 equal the no-profile render, pixels below 1.0 are darker; CPU vs GPU agree | same cause: none | needs: none

#6866 Undo after failed Subject search restores a waiting Subject never filled — STILL
  where: crates/engine/src/segment.rs:864-893 (drop_waiting) and :838 (forget_stale_subject_requests) | cause: a failed request removes the waiting component outside undo history; undo/redo can restore a waiting Object component (hint empty, seg None) for which no request exists, and nothing re-requests or removes it | size: M
  fix: after undo/redo (where forget_stale_subject_requests runs), for each waiting Subject/Background component without a segmenter.subjects entry, resubmit the request (or drop the component like drop_waiting) | test: engine test with failing segmenter: add Subject mask, change mask exposure, poll failure, undo; assert the restored waiting component has a pending request or no waiting component remains | same cause: #6951 (fixed UI side) | needs: none

#6880 New/empty folder does not appear in Folders — COVERED
  open PR #3166 (per issue comment; conflicts with main) lists a folder made with New Folder on Disk… right away. Still on main: crates/ui-egui/src/panels/left/folders.rs:317-321 ("the Folders list may not show it yet").

#6901 Windows DX12: blank white window after OOM on first frame — STILL
  where: apps/lightcraft/src/main.rs:771 (win_files_app.started called in the app creator, before any frame) + apps/lightcraft/src/window_gpu.rs:339-341 (uncaptured errors only logged) | cause: the probe passes, the marker is cleared before the first frame presents, so a first-frame OOM leaves egui dropping every frame with no fallback or message | size: M
  fix: clear the marker only after the first frame presents without error; count OOM/device errors in the uncaptured handler before then and, if they occur, mark the renderer failed and relaunch with the next (relaunch_after_failure) or show the Graphics problem notice | test: unit test of the start state machine: an OutOfMemory error reported before the first presented frame keeps the marker armed (renderer tried last next start) and requests a relaunch; an error after it does not | same cause: none (GL "Could not lock adapter context" panic in the same report needs its own issue) | needs: none (hardware only to confirm)

#6902 Sony A7R III ARW pale/desaturated skin vs camera JPEG — SKIP: needs reporter's ARW+JPG pairs; the look is a per-photo fit to the embedded JPEG plus a spectral matrix for ILCE-7RM3 (crates/raw/src/spectral_table.rs:340), cause not determinable from code (possibly same as #6960).

#6916 Preset list scroll/drag makes presets disappear (macOS, 0.24.0) — FIXED (UNSURE)
  evidence: bd3699591 (PR #6557, #6028), crates/ui-egui/src/docking.rs:1532-1541 (measuring pass no longer shares scroll state / stores NaN offset), unreleased (merged after v0.24.0 was cut). UNSURE: fix covers panels opened from a collapsed column; maintainer already asked reporter to try the nightly and say whether the panel was docked or a flyout.
  comment: "The fix for this landed after 0.24.0 was cut, so it ships in the next release; the current nightly already has it. If the list still blanks on the nightly, please say whether Presets was opened from a collapsed sidebar icon or docked."

#6950 Crop from catalog's cached XMP not turned into the photo's frame — STILL
  where: crates/engine/src/lightroom_catalog.rs:1691-1694 (merge_catalog_xmp Partial branch) | cause: only catalog_xmp_masks gets in_photo_frame(orientation, p.develop.orientation); catalog_crop is not applied, unlike the develop-text path at :1055-1056 | size: S
  fix: compute frame once and call catalog_crop(partial, frame, stored_aspect) before catalog_xmp_masks; coordinate with #3922 so merge_into doesn't turn it again | test: rotated and straightened variants of catalog_develop_text_resets_omitted_crop_and_preserves_unusable_crop plus a no-develop-text case; assert crop equals the develop-text path's crop for the same values | same cause: #3922 (related) | needs: none

#6951 Undo/redo/failed Subject move the component list without moving eyedropper target — FIXED
  evidence: fd66b307d, 50963942c, 13c4db401 in PR #6730 (merge f565f8a9f, 2026-12-25), crates/ui-egui/src/app.rs:793 (hook runs for every command incl. edit.undo/redo) and app.rs:1322 (after a failed background request), panels/masking.rs:2352-2401; unreleased. The follow-up was written against an earlier PR head.
  comment: "Fixed on main as part of the Color Range eyedropper change: undo, redo and a failed Subject request now keep the eyedropper on its own range or put it down when that range can't be told apart. It will ship in the next release."

#6953 Offline record added by an earlier row still stacks edited later rows — STILL
  where: crates/engine/src/lightroom_catalog.rs:2224-2228 (AddedRecords::staged restores start only when untouched) | cause: edited later rows compose onto the earlier row's develop state, while library photos now restart per row (library_row_start :2193), so a reimport gives different settings | size: S
  fix: move packet_edit (:2174-2192) into a shared helper and restore added.start in staged for edited later rows too | test: catalogue with two edited rows (Exposure −0.75, Contrast 20) for a missing file: first import record == second row imported alone == result of reimport with updateExisting | same cause: none | needs: none

#6954 Caller-chosen undo label can pass as a mask edit in place — STILL
  where: crates/ui-egui/src/panels/masking.rs:2404-2422 (edits_masks_in_place matches step labels); label from caller at crates/engine/src/cmd/develop.rs:2237 | cause: in-place decision is by label text, which develop.merge lets the caller set ("Edit Mask") | size: M
  fix: record the producing command id on UndoEntry (crates/engine/src/lib.rs:733) and treat only steps made by mask.* commands as in place | test: develop.merge with label "Edit Mask" replacing the armed range by a different one of equal length, pick, undo: assert the eyedropper is put down (target None), not kept on the index | same cause: none | needs: none

#6956 cgroup active file cache counted as unavailable, can refuse a merge — STILL
  where: crates/sysmem/src/limits.rs:368-392 (memory_of; room = limit − (usage − inactive_file)) | cause: active_file pages (re-read photos) count as used although reclaimable | size: S
  fix: also credit active_file (v2) / total_active_file (v1), possibly minus a safety share; check merge, face indexing and loupe look-ahead callers | test: extend inactive_file_cache_counts_as_room: memory.stat with active_file 2 GiB and usage at the limit gives headroom ≥ that credit (> 0), while without active_file it is 0 | same cause: none | needs: none

#6957 Static policy check for cache-prune workflow missing — FIXED
  evidence: c4beae07e (PR #4982, merged 9f3f66198 2026-12-25), packaging/nightly-release-tests.py:843 test_cache_prune_workflow_allowlist_permissions_and_pins (if-guard, permissions, full-SHA pins); unreleased.
  comment: "Fixed on main: packaging/nightly-release-tests.py now checks that the cache-prune job stays limited to same-repository pushes to main and that its actions stay pinned to full reviewed SHAs. The packaging lint job runs it on every workflow change."

#6958 Erasing many files rebuilds the dependency index after every file — FIXED (UNSURE)
  evidence: the code the follow-up cites (EraseDependencies, check_erase_dependencies) was replaced when PR #2943 was merged (c84878dcd "rebuild Move Files to Trash on its Trash engine", merge 1d6054452); on main the owners index is built once per run at crates/engine/src/trash_job.rs:587 and erase_one (:1172) does no per-file rebuild; unreleased. UNSURE: not measured.
  comment: "The code this describes did not land: the final version of the Trash change builds its index of who uses each file once per run, so erasing many files from one folder no longer re-reads the library after each file. It will ship in the next release."

#6959 Compare offers "Click Last Used" but Z zooms to 100% — COVERED
  live claim ("Working on this.") by Bruno-Alumn. Still on main: crates/ui-egui/src/app.rs:138 passes last_detail_zoom only when detail_loupe(); size S, category other.

#6960 Sony RX100 VII ARW washed out — SKIP: needs sample files; DSC-RX100M7 has no measured matrix (not in crates/raw/src/spectral_table.rs), so its colour relies on the per-photo camera-JPEG fit whose acceptance can't be judged without the files (possibly same cause as #6902).

RANK: #6953 wrong-picture, #6950 wrong-picture, #6852 wrong-picture, #6901 other, #6866 other, #6792 slow, #6954 other, #6956 other

