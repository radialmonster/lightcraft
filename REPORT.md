Backlog triage B: oldest-issues.json indexes 34-66 (issues #506 to #934)
Checked against upstream main 376b66176 (2026-12-25) and release tags up to v0.24.0. Method: reading code and git log only. No build or test ran, and none was needed to decide these. UNSURE marks a claim I did not prove.

FIXED, COVERED and SKIP
#506 COVERED: open PR #6439 (Bruno-Alumn) adds Finder "Open With" for photo types. Already on main: DNG only (packaging/macos/Info.plist.in:78, commit a99ad5cb4) and open-document handling (86ac91244). Neither is in a release yet (newest is v0.24.0).
#515 SKIP: per-body colour-fit quality. Needs samples and calibration (#5019 merged); not one concrete defect.
#521 SKIP: slider strength is a tuning decision that needs reference measurements; nobody has supplied numbers.
#523 COVERED: live Highlights tuning work by smi-leonivkovic and noddings (#4100 merged, newest comments 2026-12-24/25).
#535 SKIP: umbrella Sony survey. Its items are split into other issues and claims.
#548 FIXED, UNSURE: maintainer comment of 2026-10-22 says v0.16.0 fixed it via #586 and #692 (crates/raw/src/highlight.rs, saturation.rs; both on main). I did not re-render the reporter's file. A Nikon NEF report from 2026-11-10 has no sample: needs a file.
#638 SKIP: waiting on the reporter (version, radial-mask steps, failing photo).
#639 FIXED, UNSURE: Wayland file drops come from the storytold/winit fork, pinned since 50df64618 (first release v0.15.0; Cargo.toml:323). The 2026-11-04 comment says it works. I did not check that the pinned winit rev contains the drop commit. Left open: when no dropped item has a path, the drop is ignored with no notice (crates/ui-egui/src/app/input.rs:65-69). Browser image drops are not delivered.
#649 FIXED: What's New now carries a version and date per release. Release commit c20ab2aa2 ("Release: bump to 0.23.0") turned "## Unreleased" into "## 0.23.0 (2026-12-13)", and v0.24.0 did the same (docs/whats-new.md:17 on main). First release: v0.23.0. No comment says so yet.
#654 SKIP: waiting on the reporter's details (Mac, display, file, preview-size setting) since 2026-10-12.
#707 COVERED: open PR #818 (fmsouza). Labelled needs decision.
#709 COVERED: open PR #1400 (AlexChambers), opt-in lossless smart previews (#850, quality 97, merged).
#730 FIXED: cameras with spectral matrices edit in Kelvin since 76e633c9e (crates/catalog/src/model.rs:551, relative_wb_camera; first release v0.7.1). Sony preset Kelvin followed in d9006c96f (v0.8.0). A maintainer comment already asked for a retest on 0.7.1. The remaining cameras without matrices (e.g. Rebel T5) are open PR #2527.
#763 COVERED: open PR #2188 (cyberhirsch). Reset part fixed by #792. The rest needs samples.
#783 COVERED: open PR #3885 (eliets2), GL by default on Linux. Also a nouveau driver/hardware issue.
#801 SKIP: grain redesign is a quality and design decision. PRs #1060 and #2330 were closed.
#832 COVERED: open PRs #2211 (lightcraft-fork) and #7145 (posticka256). Labelled needs decision on the content-hash trade-off. Imports already run in batches (import/commit.rs:72).
#835 SKIP: feature request (agent-setup flow).
#839 SKIP: translations live in storytold/craft-i18n. carlnes has an unshared nb patch (2026-11-08).
#840 SKIP: umbrella noise report. The DNG export parts are fixed (#1666, #1750) and #2598 is merged. Each open lead has its own issue (#2865, #1030, #1129, #1345), all needing measurement.
#859 COVERED: open PR #8223 (radialmonster), IIQ decoding.
#860 SKIP: waiting on the reporter's retest since the 2026-10-22 request.
#861 SKIP: feature request, needs decision.
#865 COVERED: open PR #1206 (AlexChambers).
#866 SKIP: needs the maintainer to review the provenance of the ILCE-7M2 profile donaldklak attached on 2026-11-26. No PR; main has no assets/camera-profiles/ILCE-7M2.json.
#867 COVERED: open PR #5153 (AlexChambers), Sony DRO-off dark toe.
#880 SKIP: large product decision. Related open PR #5225 (Pareilart) covers LAN sync only.
#881 SKIP: UI design decision. Main has an integrated title bar on macOS only (apps/lightcraft/src/main.rs:811); PRs #882 and #894 were closed.
#895 SKIP: installer decision. Deleting user libraries on uninstall is destructive; PR #931 was closed.
#911 FIXED, UNSURE: the steps to reproduce (mask right-click menu) are fixed by 6cde09f38 (crates/ui-egui/src/panels/masking.rs:1026 menu_label; first release v0.8.0). Many listed strings were fixed later (#2726, #4251, #4487, #6640). I did not audit the whole list.
#934 COVERED: open PR #4056 (eliets2) writes crs: back. #6186 (folder save/read) is merged.

ACTIONABLE
#650 (size S): crates/ui-egui/src/widgets.rs:387 (preview_only_explanation) and preview_only_notice say a raw is preview-only but give no next step. The decoder reason is already there, so the gap is only guidance. Fix: add one translated line and a link button to the raw.pixls.us upload page to the preview-only notice (Edit and Info). Don't show it for codecs we can't license, such as Nikon HE. Test: an egui harness renders the notice for a preview-only reason and asserts that a link widget is registered; for the HE reason, it asserts there is none. Note: notdezzi claimed it on 2026-10-13. No PR followed, so the claim is likely stale; check standards/claims.md before taking it.

#903 (size M): crates/engine/src/library.rs:452 thumbs_dir() always returns <library>/thumbs; there is no folder setting, unlike smart previews. Fix: an optional absolute per-library thumbnail folder in the library prefs, with the same rules as the smart-preview folder (absolute paths only, a missing drive reported with no silent fallback), and the cache moved when it changes. Needs an engine command, a settings row and a parity row. Test: set the folder through the command and assert new thumbnails land inside it and not in <library>/thumbs; a relative path is refused. Note: PR #1002 by itrycodinganditsbad was closed. Find out why before starting.

Top 3 to fix next
1. #650: small and user-facing, and it feeds more camera samples into the colour work.
2. #903: clearly specified and helps libraries kept on a NAS.
3. #506: review and land the open PR #6439. Main already handles Finder open events, so only the type declarations are missing.

Checks: no cargo build, test or ci ran (read-only triage). Commits and tags were checked with git log -S and git tag --contains. Not checked: the storytold/winit rev (#639) and render results (#548).
