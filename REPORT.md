Backlog triage A: issues #74 to #497 (oldest-issues.json indexes 0 to 33)
Checked against storytold/lightcraft main at 376b66176 (2026-12-25). Latest release tag: v0.24.0.

Checks: read-only code and git-log review only. No build, no tests, no cargo xtask run. Release tags from `git tag --contains` (nightly tags ignored). GitHub search used twice to look for open PRs on #260 and #438 (none found).

FIXED
- #253 Masking (brush, radial, color, subject): Brush as a new mask in paint mode, Merge PR #527 c5551783d (v0.6.0). Color Range Pick, Merge PR #957 bb4cdeed2 (v0.7.1). Radial handles, Merge PR #155 136c1a0d8 (v0.4.0). Subject/Background with SAM 3, Merge PR #4531 3cf09d4e5 (v0.24.0), docs/parity-checklist.md:310. A 2026-12-12 comment (codeiou) already covers the first three, not Subject. UNSURE: Subject without the SAM 3 model installed is still heuristic (the parity row is still 🟡), and "brush does nothing when clicked" was never reproduced.
- #377 SAM segmentation for Subject, Background, Sky: Sky d2d51667b, Subject/Background 303f8cc91 (Merge PR #4531), both first in v0.24.0; crates/engine/src/cmd/masks.rs add_sam_subject. Only with the SAM 3 model installed; without it, the heuristics remain. No comment says it is fixed.
- #400 Sort photos without metadata by file date: 978312b5c (2026-10-12, v0.8.0). Files with no capture date take the file's modified time as capture date at import (crates/engine/src/import/job.rs:926-929, scan.rs:461-462), so Sort > Capture Date orders them by file date. The only comment (bflatastic, 2026-10-08) predates this and says file dates aren't used. UNSURE: photos imported before v0.8.0 likely keep their import time until re-imported or refreshed (open PR #4376 does a backfill).

ACTIONABLE
#260 Desktop app: failed startup leaves nothing on disk (radialmonster). Most of it is on main: log file (7fb24029f/#286, v0.5.0), failure dialog (#370, v0.5.0), window-renderer marker and fallback chain (apps/lightcraft/src/window_gpu.rs:1-16), Help > Open Log Folder. What's left is the rewritten body's proposal: a start that dies or hangs after the window renderer is up (opening the library, first frame, restoring the last view) leaves no record, and the next launch repeats it. Nothing on main for startup.marker, a hang watchdog or --safe (grep of apps/lightcraft/src and crates/ui-egui/src). Fix: write a startup-stage journal (log lines plus <settings>/startup.marker), cleared after the first frame and last-view restore; a watchdog thread that logs the stage at 10 s and 30 s; then a one-launch safe start when the marker is left behind. Test idea: a pure function that takes a leftover marker and returns a launch plan (safe, which stage) and asserts that a leftover marker yields safe mode and a cleared one doesn't. Size: L overall. Stages 1+2 (journal and watchdog) are M and can land first. No open PR or claim found.

#438 Prompt to add a desktop shortcut (installer). The Windows MSI creates only a Start-menu shortcut (packaging/windows/lightcraft.wxs:164); the custom UI (LightcraftUI, from line 65) has no desktop-shortcut choice. packaging/windows/check-install-policy.ps1:324 already names a 'DesktopShortcutDlg' that doesn't exist, which suggests this was planned. Fix: an opt-in "Create a desktop shortcut" checkbox on the install-folder page that sets a DESKTOPSHORTCUT property, and a component with a desktop Shortcut conditioned on it, per-user or per-machine to match ALLUSERS. Test idea: extend check-install-policy.ps1 to assert the checkbox exists, defaults off, and that the shortcut component's condition references the property. This needs a Windows runner, so it could not run here. Size: S. No open PR or claim found.

COVERED
- #154 Bracket-aware batch HDR: detection and merge.hdrBatch are on main (crates/engine/src/cmd/merge.rs:43-93); the group review UI is open PR #4889 (smolpupperino, claim 2026-11-29).
- #205 XMP Upright transforms dropped: still only detected and warned about (crates/engine/src/crs.rs:721-729); open PR #1386 (AlexChambers).
- #220 Samsung SRW: uncompressed SRW is in (#459); compressed SRW is open PR #8230 (radialmonster) in craft-raw.
- #230 WebGL context loss blanks the web editor: no context-loss handling on main; open PR #1422 (skybluu).
- #251 MIDI / external controller API: open PR #2143 (costin-zaharia).
- #332 JPEG next to a raw imported twice: per-type import toggle on main (#389, v0.5.0); raw+JPEG pairing is open PR #4046 (faisalmirza); PiMinusMax also posted a plan (2026-10-10).
- #410 Window before GPU device / hang watchdog: hang still unhandled (window_gpu.rs:13-14 says a hung start keeps the lock); open PR #3117 (THEtheChad), claim by wanikhawar 2026-12-02.
- #461 Sony A200/A230/A350 ARW: now flagged preview-only (#482); real decoding is open PR #8245 (radialmonster) in craft-raw.
- #487 WinGet manifest: nothing on main; open PR #1566 (notdezzi), a CI/workflow change.

SKIP
- #74 Tablet editing: product decision (needs decision); mobile app is open PR #818.
- #146 Default raw tone curve flatter than reference: needs a maintainer decision on versioned defaults (LOOK_VERSION / Process V2).
- #186 Calibration sliders too subtle: empty report; needs reporter information (asked 2026-12-04).
- #209 Auto + Clarity +80 differ: Auto half done (8b9a02008, v0.6.0); the Clarity part is a fidelity comparison that needs samples.
- #211 Nikon Z 8 NEF highlights and colour: CropArea honoured since 024e983a7 (Merge PR #257, v0.5.0); the decoder has since moved to craft-raw, so current behaviour is UNSURE. Colour fit improved by #499/#528/#1586; the rest needs the reporter's sample.
- #231 Plugins / publish services: feature and product decision.
- #274 CR2 shadow/highlight recovery: needs the attached sample and a fidelity comparison (attachments not opened).
- #275 Apple ProRAW JPEG XL DNG: needs a ProRAW JXL sample (maintainer asking since 2026-10-31).
- #294 Networked catalogs / multi-user: product decision; sync is open PR #5225.
- #303 Plugin system: product decision (needs decision).
- #329 Lens profiles and profile generation: product decision; many partial PRs.
- #378 Sony ILCE-7C saturation under coloured light: needs samples (none public with that light).
- #380 Fujifilm film-simulation profiles: product decision; open PRs #2445 and #3339 (JackalCOB, ppound).
- #436 Write crs: develop settings to XMP: product decision (needs decision); main writes lc:settings only (docs/xmp-interop.md:137).
- #446 Spatial (stereo) HEIC detection: feature. PR #1684 closed; a joint branch (danielcamposramos/mlindgren, Oct 2026) was never opened as a PR.
- #450 Align masking with the reference app's behaviour: broad spec that needs observation and a decision; Hanmo123 asked to be assigned (2026-10-09), no work since.
- #454 Sony ILCE-7 posterized, cold cast: needs the reporter's samples (raw.pixls.us upload pending).
- #463 Lytro LFR: needs samples; light-field format.
- #490 Blacks/Whites beyond ±100: product decision (crates/develop/src/controls.rs:244-245 limits them to ±100); notdezzi claim of 2026-10-13 is stale with no PR.
- #497 Timelapse video export: feature. Slideshow video export (AV1 MP4/WebM, slideshow.export, crates/engine/src/cmd/slideshow.rs:486) exists; PR #1241 closed.

Top 3 to fix next
1. #260 stages 1+2 (startup journal and hang watchdog, M): high priority, it turns silent launch failures into reports.
2. #230 review and land PR #1422 (high priority, web editor blank after context loss).
3. #438 opt-in desktop shortcut in the MSI (S), quick install win.
