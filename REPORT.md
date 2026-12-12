LaneD — storytold/craft-libs #770

Pushed and verified radialmonster/craft-libs scratch/issue-770
Head 33e4fcac5e3002e2d91e319e4a5ff05a94659811
Base 16710d1c1c737e6db2151264b25f998275843f30
Report branch radialmonster/lightcraft scratch/report-laneD

Root cause and fix

The craft-proof parser explicitly rejected COMPLEXPREFIXES. On upstream main a synthetic Unicode dictionary failed at line 2 with “COMPLEXPREFIXES is not supported”. Dropping the directive would leave the two-affix continuation walk on the wrong end of each word.

The reader now indexes the chainable side as prefixes when requested, allowing two licensed prefixes and one suffix. Lookup, generation and compound analysis operate on the appropriate Unicode word edge. Stems, conditions and public prefix searches stay in reading order. Compact dictionaries preserve the directive and physical rule kinds.

Two more tests exposed shared bugs. An outer rule supplying the opposite affix’s flag let an inner non-crossing rule pass. The checker now tracks permission separately from flag satisfaction. A one-step generation budget produced a second direct form after exhaustion. Direct rules now consume budget and expansion stops on exhaustion. These two corrections also affect ordinary dictionaries.

Selection and duplicates

I screened open issues in both repos in ascending number order, omitting the supplied skip lists and feature-only proposals. #770 was open, unassigned and unclaimed. The reporter offered to test. No linked PR, relevant open PR mention or matching scratch branch existed on either fork. The #770 link in craft-libs #5507 concerned RustCrypto/RSA. Searches across open and closed work found no duplicate. Merged #497 concerned compounds. No provenance-flagged item encountered.

Earlier candidates, craft-libs

#3 requires a macOS Touch Bar reproduction.
#17 tracks upstream font fallback and bidi support.
#55 requires changes to app bundles outside these repos.
#65 already fixed on main for the shared bridge by #66, 9f89fe8f6d. mac.rs exports install. The October claim is stale.
#97 main already addresses the frame and fill paths in e4d2fc38fb and 30481cf22a. Both panel paths use Frame::NONE and three fills use theme tokens. No visual test of consumers.
#100 main handles empty and image paste in 13ae5452f4 and 7e97036522. The proposed clipboard placeholder needs app policy.
#101 needs a shared dependency pin decision.
#111 needs macOS quit semantics and platform validation.
#124 referenced by #4940 and #5357.
#126 referenced by #129.
#153 already fixed on main by #147, 7906dfffdd. The current planner rejected a 16,000,000-point sheet.
#191 already fixed on main by #28, 754f4d70e0. Zero tracked windows_print.ps1 files remain.
#198 tracks suite-wide language work.
#368 requires macOS and upstream window behavior.
#466 covered by #491.
#471 covered by #510.
#511 already fixed on main by #831, 85f30007d7. The retention guard accepted exactly 16,904,280 words including overhead, then rejected another allocation.
#569 covered by #570.
#597 marked needs decision.
#619 already fixed on main by #621, b0b6a9d712. Source inspection found 13 Unix guards in the current test file, including the fontconfig include test. No Windows run.
#628 covered by #629.
#714 groups 13 AAC findings.
#735 referenced by #494.
#759 targets the external egui repository.

Earlier candidates, lightcraft

#400 uses edit time as designed. A filesystem date fallback needs product direction.
#410 claimed and referenced by #3117.
#450 claimed and referenced by #955.
#463 requests a new LFR/LFP decoder.
#515 referenced by #732 and #5019.
#521 needs a slider response target.
#523 referenced by #1181 and #4081.
#535 tracks multiple Sony issues and PRs.

Overlap

I compared six open heads with git merge-tree against both main and the fix. No duplicate or new textual conflict remained.
#550 (528bde473a) — none. Romanian exclusion checks and tests merge cleanly.
#554 (a49395f31f) — textual conflicts only. The same five files conflict on main, including the older affix.rs layout.
#598 (23f3b78758) — interacting change, clean merge. Hungarian terminal compound checks reuse suffix_analyses and charge its work. With COMPLEXPREFIXES that walk follows prefixes. Test the combined behavior if both land.
#3170 (809c50b607) — none in proof at the fetched merge base. All 14 unrelated conflicts also occur on main.
#4019 (3169d1f6d8) — none. The forbidden-word query merges cleanly.
#6281 (e0c8b5907c) — textual conflict only in CHANGELOG.md, also on main.

Checks and limits

PASS — five new regression tests, including the original failure, Unicode round trip, compound placement, numeric flags, cross permissions and generation budget.
PASS — cargo test -j 4 --locked -p craft-proof, 167 unit and 4 integration tests passed, 0 failed, 7 ignored, 0 doctests.
PASS — all-target craft-proof clippy with warnings denied and cargo check of the sole dependent craft with feature proof.
PASS — workspace cargo fmt --check, coverage.py --check, facade features table (1 passed, 5 filtered), git diff --check and final upstream rebase. No feature changes.
PASS — isolated Rust measurements for #153 and #511 used current main’s functions with stand-in surrounding types. These were not full print or decoder runs.

Synthetic inputs only. The reported Sorani pack is CC BY-SA, so I did not fetch it. Six ignored tests need Language data and one needs a French dictionary. Real Sorani coverage and combined behavior with #598 remain unverified. Unknown-directive policy and the separate digit-handling question are unchanged.

Draft PR title

craft-proof: support Hunspell COMPLEXPREFIXES in lookup and form generation

Draft PR body

Dictionaries declaring COMPLEXPREFIXES failed to load. The reader now applies the existing bounded continuation walk to prefixes and allows one suffix, keeping stems in reading order. Compact dictionaries retain this mode. Cross products still require permission after a flag is supplied, and generation stops at the shared work limit.

Synthetic Unicode and numeric-flag tests cover accepted and rejected forms, compound placement, compact round trips and budget exhaustion. All 171 runnable craft-proof tests passed. Seven data-dependent tests were ignored.

Part of #770.
