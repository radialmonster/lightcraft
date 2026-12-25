Backlog triage C: oldest-issues.json indexes 67-99 (#958 to #1281)
Checked against storytold/lightcraft main 376b66176 (2026-12-25) and craft-libs at its pinned rev ef61dfcc. Release tags from `git tag --contains`, ignoring nightlies. Open/closed PR states come from the data file. The GitHub API for storytold was not reachable from this session, so they were not re-checked live. No build or test was run: every verdict below comes from reading code and git history.

FIXED
- #972 (crop/straighten icons): the Crop panel's rotate-left, rotate-right and flip buttons are now icon buttons with tooltips (crates/ui-egui/src/panels/right/crop.rs:690-712, plus lock and swap icons at :631/:640). Added by commit 69a5b99e3, "Lay out the crop panel in clear groups", merged as PR #6111. First release: v0.24.0. UNSURE whether the mockup's Geometry and Masks rows are fully covered. No comment on the issue says it is fixed.
- #1001 (presets pointing to profiles): profile XMP files (Look type) now import as profiles, and presets that name them resolve to them (crates/engine/src/look_profiles.rs:51 is_look, :190 read_xmp; crates/engine/src/profile_refs.rs:97 resolve). The colour table is applied too. Merged as PR #5619 (5afb550cf) and PR #5621 (998192aa0), first release v0.24.0. radialmonster's 2026-12-19 comment already says both are merged; the reporter has not yet confirmed. Open PR #6359 is a separate follow-up about renamed profiles.
- #1228 (loupe GPU renders without CPU readback): the window renders GPU-resident views as native wgpu textures through the ScreenTextures trait (crates/ui-egui/src/render.rs:335; apps/lightcraft/src/main.rs:193-210, register_native_texture / update_egui_texture_from_wgpu_texture). Introduced by 077f4a507 (PR #1065, "loupe drafts from GPU textures"), first release v0.19.0. UNSURE whether every 1:1 zoom window (Before/After, Compare, Reference) uses this path. No comment on the issue says it is fixed.

COVERED
- #1005 PTP-only cameras: open PR #1635 (ingolfteetz), which includes #1169.
- #1058 per-component render cache versions: open PR #4057 (eliets2); still marked needs-decision.
- #1109 Auto Import subfolders: open PR #1117 (bitshiftza), who claimed it on 2026-10-11. Main still lists only the top level (crates/engine/src/cmd/library/import.rs:6-16). The PR is two months old and may be stale.
- #1116 folder paths relative to a root / Update Folder Location: the engine part was merged as PR #2860 (v0.22.0). The app part is open PR #2895 (nledford).
- #1129 luminance NR: the Contrast part is FIXED by PR #1259 (433c2bc38, "Honor luminance noise-reduction contrast", first release v0.23.0; crates/pipeline/src/local.rs:151-187). The weak shadows and darkening are covered by open PR #1349 (PiMinusMax).
- #1224 select several folders: open PRs #1153 and #3106 (nledford). library.source on main still takes a single path (crates/engine/src/cmd/library/specs.rs:188).
- #1230 RAW+JPEG paired culling: open PR #4046 (faisalmirza).
- #1234 catalog import table caps: open PR #1232 (bitshiftza, claimed 2026-10-12). Main still has MAX_TABLE_PAYLOAD 256 MiB and MAX_ROWS 1,000,000 as hard errors (crates/engine/src/lightroom_sqlite.rs:85, :91, :311, :328). This is high priority, and the PR may be stale.
- #1251 Assisted Culling blocks the UI: open PR #6831 (Eppy-xDYS).
- #1274 Nikon: the E8800 and P330/P7700/P7800 parts are fixed (#672 in v0.23.0, #671). What remains is the D1X Ver.1.01 file, which writes square 600/600 resolution tags: craft-libs crates/raw/src/nef.rs:266 pixel_aspect_of still returns 1.0 for it. Open PR #1359 (DAnaeto) covers this.

SKIP
- #958 reorganize tool workspaces: a UI and product decision.
- #973 no GUI on a Googlebook: an environment problem (no GPU render-node permission). A workaround is in the comments, and PR #3884 is closed.
- #988 film simulation: a feature that needs a maintainer go-ahead. mattsivak has a branch but there is no PR.
- #1016 custom face detector: a feature. The detector is still fixed.
- #1022 soft JPEG at 100%: waiting for the reporter's answers.
- #1030 default sharpening strength: labelled needs-decision. The scale is a calibration choice.
- #1050 tests in CI: partly done. Linux gate shards and a Windows leg exist (ci.yml, ci-windows.yml; PRs #6220/#6222 in v0.24.0). macOS tests, GPU-equivalence tests (software adapters refused at crates/gpu/src/ctx.rs:541-552) and a CI corpus are still missing. These are CI policy and workflow changes.
- #1110 Fuji DR400 chroma noise and lifted blacks: needs the reporter's RAF to verify, and has no fix PR.
- #1130 live gallery during import: a vague UX request. PR #2054 is merged (v0.12.0) and PR #2047 is open.
- #1133 engine off the UI thread: an architecture decision (needs-decision).
- #1134 PCIe error / crash on Windows: needs hardware and logs.
- #1157 Canon 1200D shadows and colour cast: needs samples (a 200D file was requested) and colour-science work.
- #1167 per-photo Auto: still true on main. Only Exposure is measured; Contrast, Highlights, Shadows and Vibrance are fixed constants (craft-libs crates/develop/src/auto.rs:91-103). This is a large calibration project, and PR #1414 was closed.
- #1201 focus and astro stacking: a feature.
- #1207 calibration-first colour: a design proposal.
- #1217 separate-module interface: a product decision.
- #1277 DNG darker than native raw: partly fixed by the DNG tone/chroma fit (PR #1316, af8843bf0, v0.9.1; crates/engine/src/camera_preview.rs:81). DNGs with too small an embedded preview still need a calibration approach, which is research work.
- #1279 Sony ZV-E10 colours: needs the reporter's file to verify. The related PR #1953 has not been verified on it.
- #1281 colour science question: a discussion.

ACTIONABLE
#1278 (Blackmagic lossy CinemaDNG fails to import). Still true at main's craft-libs rev. The DNG tile path sends every compression-7 tile to the lossless-JPEG decoder (craft-libs crates/raw/src/dng_lines.rs:152 and :285). That decoder rejects SOF0, SOF1 and SOF2 with "JPEG process SOF1 (not lossless Huffman)" (crates/raw/src/ljpeg.rs:397-398). These files have no embedded preview to fall back to, so import fails.
Root cause: compression 7 is assumed to always mean lossless Huffman (SOF3), but the Pocket 4K and Micro Cinema Camera write 12-bit extended-sequential DCT tiles (SOF1) under the same tag.
Proposed fix, in craft-libs: in dng_lines, peek at the tile's frame marker (craft-jpeg already offers a marker and precision probe). Send SOF0 and SOF1 tiles with 12-bit precision to craft-jpeg, whose README lists SOF0/SOF1 at 8 or 12 bits. Then apply the LinearizationTable and black level as for other tiles, and keep the existing per-tile size budget. The raw crate does not depend on craft-jpeg today, so this adds an in-repo dependency.
Test idea: encode a small synthetic 12-bit SOF1 CFA tile with craft-jpeg's test helpers or a hand-built stream, wrap it in a minimal DNG with compression 7, and assert that it decodes to the encoded values within the DCT error. On main it fails with the SOF1 Unsupported error.
Size: M. radialmonster claimed it on 2026-10-12, but their PR #1305 is closed with no successor in the data. Check with them before starting.

Top 3 to fix next
1. #1278: a failed import with a clear root cause, and the 12-bit DCT decoder already exists in craft-libs.
2. #1234: large Lightroom catalogs lose every edit. Revive or land #1232, or ask bitshiftza whether it is still live.
3. #1109: a small, well-scoped engine change. #1117 has been open since October; check whether it is still live before reviewing or replacing it.
