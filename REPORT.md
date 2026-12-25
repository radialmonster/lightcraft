Backlog triage D: open bugs #1300 to #4790 (135 issues, indexes 0-134)
Checked against storytold/lightcraft main 376b66176 (2026-12-25); latest release v0.24.0.

Totals: 28 FIXED (11 marked UNSURE), 19 ACTIONABLE (16 entries, some issues paired), 2 COVERED, 86 SKIP.
How: a first pass sorted every issue from its text, its comments and the merged PRs in its timeline. A second pass read the code and git log for the ones that could be FIXED or ACTIONABLE. Four read-only helper agents did part of the second pass, and I re-read the code behind the top items myself (#3434, #4790, #2251, #2472, #4182, #4609, #2683, #3184).
Checks: no build and no tests were run. Every verdict comes from reading code and git history, and no proposed failing test was run. Raw decoders, TIFF and some colour code live in craft-libs, which was not available here; verdicts that depend on it are marked UNSURE.
"Tag" means the first non-nightly release tag that contains the commit (git tag --contains). Nothing was posted on GitHub.

TOP 10 TO FIX NEXT (crashes, hangs, data loss and wrong results first)
1. #3434 + #3736: catalog import (from the other app) silently drops the catalog's latest edits (wrong result / data loss). S.
2. #4790: a raster allocation abort and two panics on hostile or empty images (crash). S-M.
3. #2556 (spots): no cap on spot count, so a hostile sidecar hangs the render (hang). S.
4. #2251: SAM 3 on Metal aborts the app on Intel/AMD Macs (crash; exact Metal call unproven). M.
5. #4182: Reload from Disk keeps stale lens and camera names (wrong metadata). S.
6. #2472: first launch opens under the taskbar on small screens and never recovers. S.
7. #4609: Edit in PhotoCraft fails inside the Flatpak. M.
8. #2866: local Moire/Noise masks tint dark noisy areas (wrong result; from the maths). M.
9. #4055: Blue Primary Saturation turns the hue (wrong result; fix in craft-libs). M.
10. #2683: the lock error names our own process as "another LightCraft". S.
After those: #3334/#4242 (Finder Open With for raws, S), #4451 (S), #3064 (S), #2568 CI audit (S), #1839/#2967 (M), #3264 (L).

ACTIONABLE (oldest first)
#1839 and #2967 (window position not remembered, Windows and macOS multi-monitor). Size: M. The window size is saved (afacec174, v0.9.1), and a maximized window reopens maximized on Windows (#2974, v0.22.0). Position is never saved: WindowPlace holds only {size, zoomed} (crates/ui-egui/src/window_place.rs:52-60, with the intent stated at :5-8), and apps/lightcraft/src/prefs.rs:32-41 never calls with_position. Fix: save outer_rect.min from the viewport info and restore it with with_position (not on Wayland). In StartPlace::step (window_place.rs:400), drop a position that is off every monitor. Test: WindowPlace round-trips a position, and an off-screen position falls back to the system placing the window. Caveat: two earlier attempts (#1961, #3019) were closed, so a maintainer may want to confirm.

#2251 (SAM 3 Describe mask crash, macOS 12 on an Intel iMac with an AMD GPU). Size: M. The crash log shows abort() from __rust_foreign_exception in the "sam3" thread under lightcraft_engine::segment::worker::Worker::submit. A non-Rust (Objective-C or Metal) exception crossed catch_unwind (crates/engine/src/segment/worker.rs:487). That can't be caught, so the CPU retry at worker.rs:445 never runs. best_device() picks Metal whenever Device::new_metal(0) succeeds (crates/segment/src/lib.rs:112-118), with no check of the GPU family or OS version. Which Metal call throws is not proven; this needs the hardware. Fix: use candle Metal only on Apple-silicon GPUs (or on a minimum Metal family and macOS version), and use the CPU elsewhere. Test: a unit test that the device-choice predicate returns CPU for a non-Apple-family or x86_64 description.

#2472 (first launch opens larger than a 1366x768 screen). Size: S. apps/lightcraft/src/main.rs:848 passes .remembered(opens_as.map(|w| w.size)), which is None on first launch. eframe clamps 1600x1000 to the full monitor size. StartPlace::step only fits a window that is larger than the screen (crates/ui-egui/src/window_place.rs:414-415), so a window exactly the screen's size runs under the taskbar. WindowWatch::note (window_place.rs:226-230) then won't remember a window that fills its screen, so this repeats on every launch. Fix: pass Some(opens_as.map_or(DEFAULT_SIZE, |w| w.size)), so the first launch is fitted too. Test: StartPlace::new(false).remembered(Some(DEFAULT_SIZE)) with a seen 1366x768 screen gives an InnerSize smaller than the screen.

#2556 (no caps on develop lists; only the spots part is still open). Size: S. Already done: colour-range samples are capped at 64 (#3379), red eye at 64 (#3398), mask planes are budgeted (#3699, #5610), and brush dabs are capped. Spots have no count cap: effective() at crates/pipeline/src/spots.rs:773 lays out every spot, and apply_signed (:902) heals each one. A sidecar with thousands of whole-frame spots hangs the render. Fix: add MAX_SPOTS and .take() in effective(), like MAX_RED_EYES, and report the dropped spots. Test: 10,000 spots of size 2.0 make effective() return at most the cap. Add the input to the hostile-input sweep.

#2568 (dependency advisories; only the CI part is still open). Size: S. The dependencies are fixed: rustls and webpki-roots in #2994 (v0.15.0), and rustls-webpki 0.103.16 in #3358 (v0.16.0). Cargo.lock now has rustls 0.23.49 and webpki-roots 1.0.12. Still open: there is no deny.toml and no cargo audit or cargo deny step in .github/workflows or xtask. Fix: add a deny.toml with the unreachable advisories listed, plus an advisories check, in a CI-only PR (rule 17). Test: the check fails on a lockfile pinned to rustls-webpki 0.103.15.

#2683 (library refused as "already open" by the launch's own process). Size: S. crates/catalog/src/lock.rs:150-153: on WouldBlock the error names whatever pid is in catalog.lock.owner, and nothing compares it with std::process::id() and the host. Why one launch took the lock twice is not found. Fix: when the owner is this process, say so (or treat the note as stale), and log both places that acquire the lock. Test: acquire the same directory twice in one process and assert the message names this process rather than "another LightCraft".

#2866 (local Moire and Noise masks blur the rgb/Y ratio). Size: M. Still on main. chromaticity = rgb/max(Y,1e-6) (crates/pipeline/src/masks.rs:1201-1204) is blurred at crates/pipeline/src/local.rs:345 and used at finish.rs:1355-1360; the GPU twin is in render.rs:952. A blurred mean of the ratio is weighted toward dark, noisy pixels, so masked shadows drift in colour. The global path moved to blur(rgb)/blur(Y) in #2598 (v0.23.0); this one did not. Fix: blur rgb and Y separately on the CPU and GPU, behind a new process version. Test: a flat grey patch with noise and a dark offset keeps its mean chroma near 0 under masked Moire +100. This comes from the maths; it was not measured.

#3064 (tests assert wall-clock speed). Size: S. Still on main at crates/engine/src/availability.rs:575 (< 150 ms), crates/fetch/src/http.rs:592, 640, 651 and 669, crates/fetch/src/tests.rs:383 and 401, crates/preview/src/tests.rs:401, crates/catalog/src/tests.rs:1095 and crates/raw/tests/it/robust.rs:114. The coverage allowances (#4323, #4705, #5555) only cover headless UI waits. Fix: for availability, block the probe on a channel and assert exists() returned while it was blocked (the test already checks on_caller == 0 at :587). Elsewhere keep the lower bounds and scale the upper bounds with the shared allowance. Test: run them pinned to one loaded core; they fail today.

#3264 (a camera aspect crop can't be expanded to the full sensor). Size: L (feature gap). RawImage has a single crop (crates/raw/src/lib.rs:167,188), so the in-camera 16:9 (or CR3 AspectInfo) crop becomes the photo's frame. Fix: keep the sensor frame as the frame and store the camera aspect as the default develop crop. This needs a catalog migration and craft-libs changes for ARW. Test: a 16:9 file imports at 3:2 with a 16:9 crop, and Reset Crop gives 3:2.

#3334 and #4242 (macOS Finder "Open With" refuses RAF and CR3). Size: S. packaging/macos/Info.plist.in:75-92 declares only the DNG raw-image UTI (#3596). Finder open events are handled since 86ac91244 (2026-12-24, after v0.24.0), whose message keeps the claim to DNG on purpose. Fix: add Viewer/Alternate document types for public.camera-raw-image (or each raw UTI, plus public.jpeg and public.tiff, which also covers #2446) and extend packaging/check-app-specific.sh:61-73. Test: the plist check asserts the UTIs. A maintainer may want to confirm the scope first.

#3434 and #3736 (catalog import from the other app keeps a raw's XMP settings over the catalog's). Size: S. Possible data loss: the user's latest catalog edits are dropped silently. crates/engine/src/lightroom_catalog.rs:1890: keep_develop = existing_id.is_some() && stored_edited && !update_existing. The record this job's own file step just made from the sidecar or embedded XMP is edited, so keep_develop is true and the catalog's settings are skipped (:1944, :1970). #3751, #5062 and #6248 fixed only the preserved count, at :1896. Fix: apply the :1896 rule (just imported and not promoted, so nothing to keep) to keep_develop itself. Test: a new library, sidecar Exposure +1 and an edited catalog row with 0.5, imported without updateExisting, should give 0.5 (today 1.0). Not run.

#4055 (Calibration Blue Primary Saturation shifts hue). Size: M. crates/pipeline/src/colorops.rs:182 delegates to craft_develop::colorops::calibration_matrix (craft-libs). Bruno-Alumn traced the cause on 2026-11-10: saturation is scaled as OkLCh chroma, and OkLab's curved blue region turns the hue (about +9 degrees for sky blue at +100). Fix in craft-libs: scale each primary toward its equal-luminance grey in linear light, behind a process version. Test: Blue Saturation +100 on sky blue changes hue by less than 2 degrees. Nobody has claimed it.

#4182 (Reload from Disk keeps a stale lens or camera name). Size: S. fill_missing_meta_for (crates/engine/src/cmd/convert.rs:798-812) only fills empty fields (fill_empty_meta), even when the file's bytes changed. Relink already lets the new file's names win (source_name, crates/engine/src/cmd/missing.rs:120, 344-356), and #4742 did not change this. Fix: in reload_ops_held (convert.rs:1021), when file_changed(), apply the source_name rule to camera, make, lens and lens maker. Test: a photo with lens "A", probed with a new hash and lens "B", reloads as "B"; with the same hash it keeps "A".

#4451 (ci --hardware reports a GPU run as ok when every GPU test skipped). Size: S. hardware_backends (xtask/src/ci_report.rs:161-171) treats any non-CPU adapter as hardware. Gpu::new refuses it (crates/gpu/src/ctx.rs:556-557, 585), and xtask/src/ci.rs:369-381 records ok when cargo test exits 0. DockSeed's claim from 11-17 looks stale (#4452 closed unmerged). Fix: probe each backend with gpu_probe, and record status "unusable" with its reason when it reports available:false. Test: a ci_report unit test with an available:false probe gives a non-ok status. A maintainer should check the claim is dead first.

#4609 (Flatpak: "PhotoCraft isn't installed"). Size: M. find_photocraft (apps/lightcraft/src/editors.rs:133-190) looks on PATH, in desktop entries and AppImages, then runs flatpak info directly (:185-189). Inside the LightCraft Flatpak there is no flatpak binary and the host's entries aren't visible, so it fails. The manifest already grants --talk-name=org.freedesktop.Flatpak (packaging/linux/flatpak/ai.storyteller.lightcraft.yml:29). Fix: when /.flatpak-info or FLATPAK_ID is present, probe and launch through flatpak-spawn --host (with file forwarding). Test: the command builders use flatpak-spawn --host when sandboxed.

#4790 (raster: allocation abort and two panics). Size: S to M. Verified in crates/raster/src/lib.rs. Image::new and filled (:64-68) use vec! on an unchecked width*height, so a huge header aborts the app. get_clamped (:85) does clamp(0, -1) on an empty image, which panics. zip_map (:153) uses assert_eq! on the sizes and slices with []. #3008 was closed unmerged. Fix: add try_new (checked_mul + try_reserve) for sizes that come from files; get_clamped returns the default on an empty image; zip_map handles a size mismatch without panicking. Test: Plane::new(0,0).get_clamped(0,0), and zip_map of 2x2 with 3x3, must not panic. Add both to the hostile-input sweep.

FIXED (one line each; "Reporter:" is a sentence you can post)
#1337 PR #3231 (73aa3cb72, first in v0.23.0), plus #5684 and #6398 (v0.24.0); apps/lightcraft/src/main.rs:941-981 (restart_after_gpu_lost). No comment says so yet. Reporter: "From v0.23.0, if Windows resets the graphics card, LightCraft restarts itself on the CPU instead of stopping." The GPU reset itself is not addressed.
#1364 UNSURE. #4669 (31f37ffe1, v0.24.0) adds a Temp slider scale setting, including an incremental scale like the other app's, and #5741 (v0.24.0) fixes it for JPEGs. As-shot Kelvin still differs for cameras without a colour model. Reporter: "From v0.24.0 you can switch the Temp slider to a scale that moves evenly, so it no longer jumps from warm to cold."
#1765 #2492 (12bfc4550, v0.23.0) reports omitted photos and pair-verification outcomes. Comments show the remaining join failure is specific to the scene. Reporter: "Since v0.23.0 the panorama preview tells you which photos it left out and why."
#1866 #1997 (296516150, v0.12.0): X runs crop.rotateAspect (crates/engine/src/cmd/develop.rs:1629). 81f02a694 (v0.11.0) keeps a custom W x H as given (develop.rs:1586). No comment says so. Reporter: "Since v0.12.0, X swaps the crop between landscape and portrait, and a custom 3:4 stays 3:4."
#1908 3accb5619 (v0.10.0) starts a crop drag in the zone the cursor showed at the press (crates/ui-egui/src/panels/detail/crop.rs:229-234). No comment says so. Reporter: "Since v0.10.0, a crop handle grabs where the cursor showed the resize arrow, without holding the button."
#1915 #2110 (9b6a26430, v0.22.0): a Hebrew fallback font is required in releases (crates/engine/build.rs:85-122) and tested in theme.rs (hebrew_folder_name_has_glyphs_in_every_ui_family). No comment says so. Reporter: "Since v0.22.0, Hebrew file and folder names show real letters, not boxes." Right-to-left layout is not handled.
#2215 UNSURE without the reporter. e880a8374 (v0.22.0) shows the mask's effect while painting (crates/engine/src/cmd/masks.rs:451), and process V8 26a8f4e70 (v0.23.0) makes Flow depend on distance travelled. chordpli's claim from 10-19 is stale. Reporter: "Since v0.23.0 the brush shows its exposure while you paint, and the result no longer gets stronger when you let go."
#2319 #4981 (61807a81b, v0.23.0) adds a "Photo" crop style that keeps the frame level and turns the photo under it. It is opt-in; the default is still "Frame" (crates/ui-egui/src/state/settings.rs:326). No comment says so. Reporter: "Since v0.23.0, choose the Photo style in the Crop panel: the frame stays level and the photo turns under it."
#2320 #3806 (fe632e05f, v0.19.0) builds the panorama canvas at the photos' own pixel density (test a_wide_angle_trio_keeps_the_photos_resolution). No comment says so. The later 360-degree comparison is unverified. Reporter: "Since v0.19.0 a panorama keeps the full resolution of your photos."
#2474 3af30bd37 "Hard-coded interface colours become theme tokens", #6481 (v0.24.0): the badge in crates/ui-egui/src/panels/grid.rs:1268-1271 now uses theme tokens. The issue comment points at the closed #2174, not this. Reporter: "Since v0.24.0 the file-type badge in the square grid is readable in the light themes."
#2767 4d8dbddb8 (v0.14.0): a menu item gives its key up to a focused text field (apps/lightcraft/src/native_menu.rs:657-668). The report is from v0.13.0. No comment says so; not tested on a Mac. Reporter: "Since v0.14.0, Cmd+C and Cmd+V work in text fields like Title."
#2936 Part 1 (start-up): #2942 (c2155326d, v0.17.0) builds the kernels on parallel threads (crates/gpu/src/ctx.rs:192-196). UNSURE whether the GPU is still slower than the CPU after start-up. No comment says so. Reporter: "Since v0.17.0 the GPU kernels compile in parallel, so start-up waits much less."
#2995 30a4f4624, PR #5887 (v0.24.0): changing library resets the face scan's peak and task (crates/engine/src/faces_index.rs:755-785). No comment says so. Reporter: "From v0.24.0, opening another library starts its face-scan counter from zero."
#2997 UNSURE (reporter should confirm). 4a93be627, PR #5625 (v0.24.0): face caches over 1 GiB load (up to 16 GiB) instead of being thrown away, and a failed load is never overwritten (faces_index.rs:348-400). No comment says so. Reporter: "From v0.24.0 a large library's finished face scan stays finished when you reopen it."
#3037 UNSURE on the reporters' hardware. #5553 (b89188ac7, v0.24.0) rejects incomplete GPU crop passes and falls back to the CPU (crates/gpu/src/render.rs; tests in crates/gpu/tests/it/fallback.rs). No comment says so. Reporter: "From v0.24.0, a crop the GPU didn't finish is detected and redrawn correctly; please try again with GPU rendering on."
#3184 44976fbb7 via PR #5746 (2026-12-17, v0.24.0): brush CenterWeight is read as hardness (feather = 1 - CenterWeight) and erase strokes get full density (crates/engine/src/crs_masks.rs:214-226). This is the fix #3194 proposed; no comment says it landed. Reporter: "From v0.24.0 brush masks imported from the other app keep their feathering and erasures; use Read Metadata From File to refresh photos imported earlier."
#3229 #2848 (c034f5bc5, v0.17.0): the Slideshow settings page no longer moves when the preview finishes. The issue comment says #2848 was working on it. Reporter: "The flaky test is fixed since v0.17.0."
#3545 UNSURE on speed. #3496 (9c9306e98, v0.19.0) reads signatures in parallel off the UI thread and reuses them (crates/engine/src/cmd/similar.rs:115-150). Reporter: "Since v0.19.0 Find Similar runs in the background on all cores and later searches are fast."
#3614 The x on a Survey tile: #3715 (f108f470e, v0.19.0); a comment already says so. Drag to reorder is a feature request. Reporter: "Since v0.19.0 the x removes a photo from Survey; reordering by dragging is a separate request."
#3865 UNSURE for the Z7 II file. 82a57e221 and 2b775144b ("Process V20 keeps camera chroma monotone per channel (#3865)"), merged via #5557 (v0.24.0), fix the colour reversal a maintainer traced on public D610 raws. Reporter: "From v0.24.0 (process V20 or later), strongly coloured highlights no longer turn darker as they get brighter; please update the photo's process version and check."
#3918 Profile part: 48bd70d2b, #5621 and #5722 (all v0.24.0). Imported profile XMPs become profiles, not presets (crates/engine/src/cmd/preset_files.rs:159), their colour table applies, and profiles and groups can be renamed and moved; preset groups can be created and renamed (cmd/preset_groups.rs:26,36). Drag and drop was not verified. Reporter: "From v0.24.0 imported colour profiles go to the profile browser in their own groups and apply."
#3950 UNSURE. The "saturated pixels" are most likely the clipping warning left on; #3909 (dae9b6b7d, v0.23.0) stops clipping warnings persisting across launches. Reporter: "From v0.23.0 the clipping warning no longer stays on after a restart; press J to turn it off if you see coloured pixels."
#3981 UNSURE (mitigated). #4201 (cdade4d8c, v0.23.0) cuts the harness's own CPU use; #4323, #4705 and #5555 add coverage allowances (crates/ui-egui/src/headless.rs:557-559). Reporter: "The headless tests use less CPU while waiting since v0.23.0; reopen if they fail again."
#4213 UNSURE (not timed). The lens sweep looks up each distinct lens once (crates/engine/src/cmd/lens_refresh.rs:222-246, #4007, v0.23.0), remembers misses (#5132, v0.23.0) and keeps its queue (#6341, #6012, v0.24.0). No comment says so. Reporter: "Since v0.23.0, opening a big library no longer looks up lens profiles photo by photo while the window waits."
#4456 UNSURE. 9b88f71af (#3947 fix) makes background preparation use the standard preview size, and #4093 (8f5defcb3) resumes an unfinished build; both are in v0.24.0. Reporter: "From v0.24.0 background preparation builds previews once and skips them on later launches."
#4483 #2381 (merge 5ced0a20d, v0.22.0): the file-date fallback uses local time (crates/engine/src/files/fs.rs:119-123). The comment says only "being worked on". docs/user/guides/import-photos.md:28 still says "today's date". Reporter: "Since v0.22.0, photos without a capture time are filed by the file's date in your own time zone."
#4530 40235d87a via #2527 (v0.23.0): the EOS M6 is in the Kelvin presets list (crates/raw/src/kelvin_presets.rs:101). A comment says #2527 "should add that". Reporter: "Since v0.23.0, EOS M6 raws show white balance in Kelvin."
#4718 2d8e78e87 via #5126 (v0.23.0) moves the packet as <file>.xmp when another catalogued file owns the stem (crates/engine/src/rename/moves.rs:20-40, 300-312); #5293 (dae408452, v0.24.0) protects an existing packet. No comment says so. Reporter: "Since v0.23.0, renaming a photo to a name another photo has no longer hands its XMP to that photo."

COVERED
#3552 Open PRs #3893 and #3343 (per a comment on 2026-12-08); the blocking folder picker is still at crates/ui-egui/src/panels/left/local.rs:698.
#4738 tmgreen claimed it on 2026-12-15 and is waiting for a maintainer decision; the cause is at crates/ui-egui/src/shortcuts.rs:725.

SKIP
#1300 Colour calibration for one body; samples only on a private Drive link. #1901 (v0.12.0) fixed the lens-distortion part only.
#1343 Colour match; the maintainer measured the two screenshots and found them nearly identical.
#1380 Needs the camera and file type; asked on 2026-10-13, no answer.
#1476 Security report, handled privately; nothing to check here.
#1478 Needs OS, version, GPU and a log; possibly #2545 (v0.17.0).
#1659 Auto settings saved by old versions overshoot on the new rendering; re-running Auto fixes it. Migrating them is a product decision.
#1774 macOS "clear" icon style needs a new icon asset; design work.
#1785 Contrast at -100 not reaching the base tone curve in V4+ is a process-version design decision (#3742 closed); colour needs data for the A7R body.
#1833 ArtCraft Launcher behaviour; there is no package-format code in this repo.
#1870 Freeze on Alt-Tab under Ubuntu with an NVIDIA GPU; shared by all apps and not reproduced elsewhere; needs hardware.
#1906 Three separate requests in one ticket; #2327 (v0.14.0) changed culling; the rest need their own tickets.
#1937 Colour match. The masked-columns part was fixed in 0.9.1 (2b3b6e78, per a comment).
#2112 Colour calibration for the 5D Mark III; no code defect located.
#2192 Needs a clean-room Canon LensType id-to-name table, a licensing and product decision. Workaround since v0.23.0: pick the profile by hand (#4215).
#2232 A collapsed stack rated as its top photo matches the other app. Changing it is a product decision; if wanted it is an S change via selected_with_stacks() (crates/engine/src/lib.rs:3597).
#2268 Cosmetic macOS full-screen transition; needs a Mac.
#2405 Layout preference for the presets panel; looks only.
#2446 Opening from another app on macOS is limited to DNG (see #3334); the PSD part is a format the app doesn't read.
#2462 UNSURE. TIFF decoding moved to craft-libs in #4244 (v0.22.0) and planar support can't be checked here. Ask the reporter to retry on v0.22.0 or later, or add a planar fixture test in craft-libs.
#2595 Colour match against another app's renders; no public sample.
#2646 There is no D5600 colour model (crates/raw/src/spectral_table.rs, assets/camera-profiles); building one needs measurements.
#2666 Likely the out-of-memory killer during an HDR merge; the maintainer asked for RAM size and dmesg, with no answer.
#2681 Not reproduced by a maintainer with a 28k library; needs the reporter's profile.
#2711 Feature: seam and colour blending for panoramas (#2029); #5758 (v0.24.0) handles flare only.
#2730 Taskbar icon set by the launcher install; the app sets its icon (apps/lightcraft/src/main.rs:713-715).
#2791 Fitting the starting look to the camera's picture style is a product decision; colour data is still being gathered.
#2795 Same product decision as #2791 (Panasonic).
#2813 Downstream AUR recipe, not in this repo; README.md:472-497 documents the override.
#2916 Black screen on Linux with AMD; needs hardware and logs.
#3040 Colour match for graded sidecars; the maintainer said this is expected for now.
#3048 One-line report; we need to know which "templates" (built-in slideshow templates are always listed by design, crates/engine/src/slide_template.rs:443).
#3051 Answered with where monitor and look profiles live; no defect.
#3161 Another app's feature (master pages); LightCraft has no Book module.
#3172 Colour calibration for the GFX100 II; no public sample.
#3313 UNSURE. CR2 decoding is in craft-libs (craft-libs#1336) and the pinned craft-raw rev can't be checked here. Ask the reporter to retry on v0.24.0.
#3327 Launcher install problem shared by all apps.
#3333 Upstream accesskit turns a VoiceOver select into a plain click; needs an upstream change.
#3355 SAM 3 mask quality plus a People-mask feature request.
#3472 Needs the reporter's LUT display profile. main already sends LUT profiles through the colour management system (crates/codecs/src/display.rs:136-158).
#3500 Old Intel iGPU, probably refused for too few storage buffers; needs hardware.
#3534 UNSURE. Blacks was recalibrated for raws (fc97c7286, v0.19.0; 3dd5b0cc1, v0.24.0); the JPEG/PNG curve now lives in craft-libs and wasn't checked.
#3548 The model unloads after 10 idle minutes by design (crates/engine/src/segment/worker.rs:45); whether memory drops then needs a Mac measurement.
#3568 Colour and highlight complaints after import; no files.
#3598 The XWayland scale part is tracked in #4891; an in-app UI scale is a feature.
#3611 Colour match for RAF; no sample.
#3631 Research on camera-look tone fitting; no public sample, follow-up PRs #3635 and #3618 closed.
#3634 Colour calibration for the a6700; files asked for, not public.
#3668 Colour match with another app; no sample.
#3691 Linux icon cache left by the launcher install (traced in a comment).
#3844 Needs the raw file for the lens profile.
#3965 Partly fixed: Locate Missing File fills the exposure since #6538 (9f3272f1f, v0.24.0). Find Missing reading files is a maintainer decision; Reload from Disk is the workaround.
#3968 Demosaic quality on one body; files on a private link.
#3976 Likely #5740 (6c7e80427, v0.24.0), which smooths spikes in fitted camera tone curves; needs the reporter to retest.
#4002 DCP on a tungsten frame; needs the profile and files (private link).
#4060 Needs a Mac. The PNG is self-consistent (Rec.709 curve in both pixels and ICC); the likely cause is the viewer treating the curve as video.
#4077 One cold-start failure in 37 runs on one GPU; needs that hardware.
#4092 main already uses the median of same-colour neighbours (crates/raw/src/hotpixel.rs:162-180); needs the raw file.
#4124 Needs the reporter's profile. JPEG and PNG get the same pixels and ICC (crates/engine/src/export/encoding.rs:152-179).
#4130 Nikon DSLRs record only a lens spec; matching needs a lens-ID table. Workaround: choose the profile by hand (#4215, v0.23.0).
#4155 MTP device paths in the Windows picker; needs the hardware.
#4267 Canon writes only "24mm" for some third-party lenses; matching needs a lens-ID table. Workaround: choose the profile by hand.
#4281 NEF regression report without a file.
#4303 Needs macOS mouse hardware. Likely an accelerated line delta x 100 points (crates/ui-egui/src/theme.rs:761); unconfirmed.
#4393 Missing letters on Windows; needs version and logs.
#4415 UNSURE. Both routes on main pass folder (crates/ui-egui/src/panels/grid.rs:1978, panels/left/folders.rs:290), and Local photos get a clear refusal (crates/engine/src/cmd/browse.rs:521). Needs steps on v0.24.0.
#4433 Needs machine, file and a LIGHTCRAFT_PROFILE trace.
#4446 "Error code 2" with no details.
#4453 Vague; samples on a private link.
#4458 Presets are saved per library (crates/engine/src/library.rs:1609); needs platform, version and how the preset was added.
#4475 Feature: show which preset is applied.
#4477 Infrared-converted body; needs files.
#4493 Colour match plus a HEIF request; no files.
#4495 Colour calibration for the 550D; no public sample.
#4513 UNSURE, likely fixed by 1b3563ddc (#1328, v0.22.0), which takes the clip mask from the mosaic; the rebuild is in craft-libs and the files are private. Ask the reporter to retest.
#4554 Same as #3976: likely #5740 (v0.24.0); needs a retest.
#4559 Duplicate of #3634 (a6700 colour).
#4606 Several problems in one ticket; German colour-label names fixed by #5069 (v0.24.0); the colour parts need files.
#4647 Stylus events in the upstream windowing library; needs hardware.
#4648 Colour match; no public sample.
#4654 HDR edit; files on a private link, not investigated.
#4665 Feature with a design choice pending #4367.
#4672 Blank window on an AMD iGPU; needs logs.
#4685 folder.sync never starts preparation (crates/engine/src/sync.rs); commenters think an unfinished queue was resuming.
#4703 The thumbs cache and its marker are recreated by design (crates/preview/src/disk.rs:51); needs file names and sizes.
#4722 Vague performance report.
#4770 UNSURE, leaning actionable: catalog-imported records take the other app's width/height (crates/engine/src/lightroom_catalog.rs:1864-1871), and Reload from Disk fixes it. Needs a sample catalog; e918cbc67 (2026-12-23) may cover it.
