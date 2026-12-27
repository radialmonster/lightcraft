## REVIEW wanikhawar 2026-12-27T16:18:42Z 3fc85959e
Review against `storytold/lightcraft:main@d646a0da8f67` at head `3fc85959e84d`.

Reviewed current head `3fc85959e84d1ccd4dd6201c3780d872f188026e` against GitHub-associated `main @ 5c895eda86239b2ffa5a8e7fd047f662e0b93899` and live `main @ d646a0da8f672cd97b7deb21e74e4579ed895307`. The inventory head `59b5a57d913b307fd5c1da7f7c6595835c51b89a` was replaced during review. The new head is one PR-specific commit on main and the four-file diff agrees with GitHub's files list. The earlier release-notes conflict is resolved. Both old review threads are resolved and outdated. [Author's scope update](https://github.com/storytold/lightcraft/pull/6979#issuecomment-8124644823).

**Draft, mergeable and awaiting CI.** No introduced code finding. Main now handles cached-XMP crops. The new scope turns cached-XMP heal and clone spots into the catalog and user frame, applying the affine orientation to the point and its linear part to the source offset. The `Orientation::then` call is equivalent to the previous flip-then-rotate composition. `sidecar::merge_develop` turns the crop but does not turn spots, so there is no double transform. An untouched entry still ignores develop data, and valid develop text leaves cached XMP spots in place. The new tests check positions, source offsets, invariance under crop straightening, and retained user flips. No real-catalog file was exercised. [Issue #6950](https://github.com/storytold/lightcraft/issues/6950) · [crates/engine/src/lightroom_catalog.rs:1333](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/lightroom_catalog.rs#L1333) · [crates/engine/src/lightroom_catalog.rs:1767](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/lightroom_catalog.rs#L1767) · [crates/engine/src/sidecar.rs:639](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/sidecar.rs#L639) · [crates/geom/src/lib.rs:349](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/geom/src/lib.rs#L349) · [crates/engine/src/lightroom_catalog/tests.rs:2196](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/lightroom_catalog/tests.rs#L2196) · [crates/engine/src/lightroom_catalog/tests.rs:2259](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/lightroom_catalog/tests.rs#L2259).

- **P3 follow-up, preexisting, no matching thread found. Stored portrait spots can still be too large.** With an ellipse on an image stored as 2:3, an XMP horizontal half-size of 0.015 is 0.010 of the long edge. The sidecar mapper always passes the default 3:2 aspect and spot decoding uses `min(aspect, 1)`, yielding 0.015. The new transform preserves that already-decoded size. Carry the catalog stored aspect into spot parsing when known, with a fixture whose stored width is less than height. Existing rotation tests keep all stored dimensions at 30×20. [crates/engine/src/sidecar.rs:440](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/sidecar.rs#L440) · [crates/engine/src/crs_masks.rs:352](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/crs_masks.rs#L352) · [crates/engine/src/lightroom_catalog/tests.rs:2277](https://github.com/storytold/lightcraft/blob/3fc85959e84d1ccd4dd6201c3780d872f188026e/crates/engine/src/lightroom_catalog/tests.rs#L2277).

**CI on the new head.** Linux and Windows in progress at the check. SonarCloud completed successfully with instrumented tests skipped. Nightly macOS skipped. No new-head failure log exists yet. [Linux CI](https://github.com/storytold/lightcraft/actions/runs/52135405003) · [Windows CI](https://github.com/storytold/lightcraft/actions/runs/52135405316).

**Superseded failure evidence.** The inventory head's Linux shard 4 and gate failed at generated merge `6a24634fcd2ddc3e9516e1acff95c6ba17c7cf18` against `ed55d2f8db8de307cd97dbfdbf71604045f237b2`. The accessible log shows `tests::panels::a_count_overtaken_by_edits_still_shows_a_file_that_is_gone`, line 2718, with “the check has not returned.” The row had appeared before the test released the held probe. This differs from the author's description of a timeout waiting for the row, and the cause is still unverified. This run is evidence for the inventory head only. [Failed shard log](https://github.com/storytold/lightcraft/actions/runs/51937866985/job/160584898647).

<!-- reviewer:radialmonster:6979:3fc85959e84d1ccd4dd6201c3780d872f188026e -->


## COMMENT coderabbitai[bot] 2026-12-26T05:19:41Z
<!-- coderabbit-ai-generated:v1 -->

<!-- This is an auto-generated comment: summarize by coderabbit.ai -->
<!-- review_stack_entry_start -->

<a href="https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/6979?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA&amp;cs_source=review_comment"><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change-dark.svg"><source media="(prefers-color-scheme: light)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg" alt="Explain Change →" height="32"></picture></a>

<!-- review_stack_entry_end -->
<!-- recent_review_status_start -->

No actionable comments were generated in the recent review.

<!-- recent_review_status_end -->
<strong>Merge Risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-low-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> Low</strong> · up to <code>59b5a</code>

<!-- final_review_risk_start -->
<!-- final_review_risk_label
**Merge Risk:** **🔵 Low** · up to `59b5a`
-->
<!-- final_review_risk_coverage:{"sourceCommitId":"59b5a57d913b307fd5c1da7f7c6595835c51b89a","coveredCommitId":"59b5a57d913b307fd5c1da7f7c6595835c51b89a","kind":"reviewed"} -->

Cached-XMP crops now use the photo-frame transformation already used for develop-text crops. Coverage is broad, but does not distinguish competing usable crops, leaving a bounded precedence-testing gap suitable for follow-up.

[View Merge Risk details in Change Stack](https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/6979/overview?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA)
<!-- final_review_risk_end -->
<details>
<summary><strong>Architecture risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-low-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> Low</strong> · up to <code>b2c94</code></summary>
<dl>
<dd>
<br>

<!-- architecture_review_start -->
<!-- architecture_review_label
### Architecture Summary

**Architecture risk:** **🔵 Low** · up to `b2c94`
-->

Catalog import now transforms cached-XMP crop coordinates to match the photo’s catalog and user orientation instead of leaving the crop in upright-image coordinates.

**Changed areas:** `crates/engine`, `docs`

<details>
<summary><strong>Review details</strong></summary>
<dl>
<dd>
<br>

**Systems and components**
- _observed_ — 2 changed files mapped to crates/engine.
- _observed_ — 2 changed files mapped to docs.

</dd>
</dl>
</details>
<!-- architecture_review_end -->

</dd>
</dl>
</details>
<!-- walkthrough_start -->

<details>
<summary><strong>Walkthrough</strong></summary>
<dl>
<dd>
<br>

Catalog import now transforms cached-XMP crops into the photo frame, matching the transformation used for develop-text crops. A regression test covers orientation, crop angle, image dimensions, and develop-text availability. Documentation describes crop and mask orientation behavior.

**Changes: Catalog crop orientation**

|Layer / File(s)|Summary|
|:---|:---|
|**Transform cached-XMP crops into the photo frame** <br> `crates/engine/src/lightroom_catalog.rs`, `crates/engine/src/lightroom_catalog/tests.rs`, `docs/lightroom-catalog-import.md`, `docs/whats-new.md`|`merge_catalog_xmp` applies `catalog_crop` to the packet crop before transforming masks. The regression test compares cached-XMP crops with equivalent develop-text crops across the described cases. The documentation describes the transformations and records the change.|

<!-- change_assessment_start -->




**Estimated code review effort:** 2 (Simple) | ~10 minutes

<!-- change_assessment_commit:"59b5a57d913b307fd5c1da7f7c6595835c51b89a" -->
<!-- change_assessment_priority:{"version":1,"urgency":"p3","manual":false} -->
**Change:** Bug fix · **Severity of issue fixed:** Low
<!-- change_assessment_end -->

**Possibly related issues**

- storytold/lightcraft#1806 — This change transforms cached-XMP crops into the photo frame. The summaries do not establish fixes for the reported aspect, size, or mask issues.

**Suggested reviewers:** `wanikhawar`

</dd>
</dl>
</details>

<!-- walkthrough_end -->
<!-- pre_merge_checks_walkthrough_start -->

<details>
<summary><strong>Pre-merge checks: <sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-passed-14-v2.svg" width="14" height="14" align="middle" alt="Passed" title="Passed"></picture></sup> 3 · <sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-failed-14-v2.svg" width="14" height="14" align="middle" alt="Failed" title="Failed"></picture></sup> 1</strong></summary>
<dl>
<dd>
<br>

<strong><sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-failed-14-v2.svg" width="14" height="14" align="middle" alt="Failed" title="Failed"></picture></sup> Failed checks: 1 warning</strong>

| Check | Details |
| :- | :- |
| ![Warning](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-warning.svg)&nbsp;Title check | The title names catalog import and heal and clone spots, but the changeset and objectives concern transforming the cached XMP crop into the photo's frame (crop handling, with masks also covered by the…<br><br>**Resolution:** Retitle the PR to describe the crop change, for example: "Catalog import: turn a crop from the cached XMP into the photo's frame". Also correct the PR number in the title so it matches the PR being merged (the objectives cite `#6979`, and `#69`… |

<details>
<summary><strong><sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-passed-14-v2.svg" width="14" height="14" align="middle" alt="Passed" title="Passed"></picture></sup> Passed checks: 3 passed</strong></summary>
<dl>
<dd>
<br>

| Check | Explanation |
| :- | :- |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Linked Issues check | Details from the previous assessment are unavailable. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Out of Scope Changes check | Details from the previous assessment are unavailable. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Description Check | Check skipped - CodeRabbit’s high-level summary is enabled. |

</dd>
</dl>
</details>

<details>
<summary><strong>Full details: Title check</strong></summary>
<dl>
<dd>
<br>

**Explanation**

The title names catalog import and heal and clone spots, but the changeset and objectives concern transforming the cached XMP crop into the photo's frame (crop handling, with masks also covered by the merge). The title's reference to heal and clone spots does not match the described change, which centers on crops. The title also cites `#6950` while the objectives reference PR `#6979`, so the number conflicts with the stated PR.

**Resolution**

Retitle the PR to describe the crop change, for example: "Catalog import: turn a crop from the cached XMP into the photo's frame". Also correct the PR number in the title so it matches the PR being merged (the objectives cite `#6979`, and `#6950` is the linked issue).

</dd>
</dl>
</details>

</dd>
</dl>
</details>

<!-- pre_merge_checks_walkthrough_end -->
<!-- finishing_touch_checkbox_start -->

<details>
<summary><strong>Finishing Touches</strong></summary>
<dl>
<dd>
<br>

<details open>
<summary><strong>Generate unit tests</strong></summary>
<dl>
<dd>
<br>

- [ ] <!-- {"checkboxId": "f47ac10b-58cc-4372-a567-0e02b2c3d479", "radioGroupId": "utg-output-choice-group-unknown_comment_id"} --> Create a new PR

</dd>
</dl>
</details>

</dd>
</dl>
</details>

<!-- finishing_touch_checkbox_end -->

<!-- autopilot:start -->
- [ ] <!-- {"checkboxId":"2708ad07-9f24-4260-9c11-7dc76a49f2e3"} --> <strong title="Keep fixing CodeRabbit findings and required CI, and resolving merge conflicts">Autofix</strong> · Keep fixing CodeRabbit findings and required CI, and resolving merge conflicts
<!-- autopilot:end -->
<!-- tips_start -->



Thanks for using [CodeRabbit](https://coderabbit.ai?utm_source=oss&utm_medium=github&utm_campaign=storytold/lightcraft&utm_content=6979)! It's free for OSS, and your support helps us grow. If you like it, consider giving us a shout-out.

<details>
<summary><strong>Share</strong></summary>
<dl>
<dd>
<br>

- [X](https://twitter.com/intent/tweet?text=I%20just%20used%20%40coderabbitai%20for%20my%20code%20review%2C%20and%20it%27s%20fantastic%21%20It%27s%20free%20for%20OSS%20and%20offers%20a%20free%20trial%20for%20the%20proprietary%20code.%20Check%20it%20out%3A&url=https%3A//coderabbit.ai)
- [Mastodon](https://mastodon.social/share?text=I%20just%20used%20%40coderabbitai%20for%20my%20code%20review%2C%20and%20it%27s%20fantastic%21%20It%27s%20free%20for%20OSS%20and%20offers%20a%20free%20trial%20for%20the%20proprietary%20code.%20Check%20it%20out%3A%20https%3A%2F%2Fcoderabbit.ai)
- [Reddit](https://www.reddit.com/submit?title=Great%20tool%20for%20code%20review%20-%20CodeRabbit&text=I%20just%20used%20CodeRabbit%20for%20my%20code%20review%2C%20and%20it%27s%20fantastic%21%20It%27s%20free%20for%20OSS%20and%20offers%20a%20free%20trial%20for%20proprietary%20code.%20Check%20it%20out%3A%20https%3A//coderabbit.ai)
- [LinkedIn](https://www.linkedin.com/sharing/share-offsite/?url=https%3A%2F%2Fcoderabbit.ai&mini=true&title=Great%20tool%20for%20code%20review%20-%20CodeRabbit&summary=I%20just%20used%20CodeRabbit%20for%20my%20code%20review%2C%20and%20it%27s%20fantastic%21%20It%27s%20free%20for%20OSS%20and%20offers%20a%20free%20trial%20for%20proprietary%20code)

</dd>
</dl>
</details>

<!-- tips_end -->

<!-- verify_invitation_start -->
<details>
<summary><strong>CodeRabbit Verify</strong></summary>

<!-- verify-organization-approval -->
<!-- verify-funding-notice:start -->
Verify needs a billing update. Ask a billing admin to review Agent access. [Open billing](<https://app.coderabbit.ai/settings/billing?orgId=f31c48a7-a366-41c8-9779-16d22d795da2&orgProvider=github>)
<!-- verify-funding-notice:end -->

</details>
<!-- verify_invitation_end -->

<!-- recent_review_start -->

<h6>
<details>
<summary><strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/info.svg" width="12" height="12" align="absmiddle" alt=""></picture> Recent review info</strong></summary>
<dl>
<dd>
<br>

<!-- review_info_content -->
<details>
<summary><strong><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/cog-dark.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/cog.svg" width="16" height="16" align="absmiddle" alt=""></picture> Run configuration</strong></summary>
<dl>
<dd>
<br>

- **Source mode**: Auto
- **Repository**: [storytold/lightcraft](<https://github.com/storytold/lightcraft>)
- **Branch**: [main](<https://github.com/storytold/lightcraft/tree/main>)
- **File**: [.coderabbit.yaml](<https://github.com/storytold/lightcraft/blob/ed55d2f8db8de307cd97dbfdbf71604045f237b2/.coderabbit.yaml>)
- **Commit**: [ed55d2f](<https://github.com/storytold/lightcraft/commit/ed55d2f8db8de307cd97dbfdbf71604045f237b2>)
- **Layers**: Repository YAML
- **Review profile**: CHILL
- **Plan**: Advanced
- **Run ID**: `259e18cc-a915-4157-ad3b-1e5e02e05546`

</dd>
</dl>
</details>

<details>
<summary><strong><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/git-commit-horizontal-dark.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/git-commit-horizontal.svg" width="16" height="16" align="absmiddle" alt=""></picture> Commits</strong></summary>
<dl>
<dd>
<br>

Reviewing files that changed from the base of the PR and between b2c94e96fd850e5055a10739172f9ffd63505f80 and 59b5a57d913b307fd5c1da7f7c6595835c51b89a.

</dd>
</dl>
</details>

<details>
<summary><strong><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/file-plus-corner-dark.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/file-plus-corner.svg" width="16" height="16" align="absmiddle" alt=""></picture> Files selected for processing: 1</strong></summary>
<dl>
<dd>
<br>

* `docs/whats-new.md`

</dd>
</dl>
</details>

<details>
<summary><strong><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/file-similar-dark.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/file-similar.svg" width="16" height="16" align="absmiddle" alt=""></picture> Files skipped from review as they are similar to previous changes: 1</strong></summary>
<dl>
<dd>
<br>

* docs/whats-new.md

</dd>
</dl>
</details>

**Included review availability:** This review used your included allowance. Your plan provides up to 10 included reviews per hour; 2 remain after this review.

</dd>
</dl>
</details>
</h6>

<!-- recent_review_end -->

