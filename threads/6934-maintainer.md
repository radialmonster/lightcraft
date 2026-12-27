## REVIEW wanikhawar 2026-12-27T16:18:33Z 521f408d9
Review against `storytold/lightcraft:main@d646a0da8f67` at head `521f408d9cf9`.

**Verdict: product behavior ready from this review, with a new P3 test portability issue and CI pending.** The inventory head `1a6652dd1499d814ee261835a54d95820410f7f2` was verified and reviewed first. During final verification the head advanced to the direct child `521f408d9cf9e65674effb2be63301490b29ce88`. The full delta changes two files and was reviewed. The final six-file diff uses merge base `fe6ee4a86d6ca494109a8dfd9af496bacaec4b73`, also GitHub's PR base. GitHub reports MERGEABLE / UNSTABLE and the current-target simulation has no conflicts. The other five heads and the target tip did not move.

- **P3 — The new socket helper can panic in Unix test runs with a temp directory on a separate volume.** [crates/engine/src/smart/tests.rs:30](https://github.com/storytold/lightcraft/blob/521f408d9cf9e65674effb2be63301490b29ce88/crates/engine/src/smart/tests.rs#L13-L32). The new helper binds in hardcoded `/tmp` and then renames into a test directory under `std::env::temp_dir()`. With `TMPDIR=/dev/shm` on Linux, or another Unix temp directory on a different mount, the rename returns `EXDEV`; its unwrap panics before the migration assertions in all three tests. A lightweight socket-bind/rename probe across the two mounts returned errno 18 here. Use a short common base for those three tests and bind directly to the test destination so no cross-volume rename is needed. Introduced in the final commit, no duplicate found on that commit. The original macOS long-path failure is fixed for directories on the same volume.

The earlier [same-folder false positive](https://github.com/storytold/lightcraft/pull/6934#discussion_r5067108702) is fixed by identity-only comparison at [previews.rs:2242](https://github.com/storytold/lightcraft/blob/521f408d9cf9e65674effb2be63301490b29ce88/crates/engine/src/cmd/previews.rs#L2237-L2252). Distinct case-sensitive folders no longer enter the alias shortcut after a case-fold comparison, and unknown Unix inodes no longer qualify. The [prior socket-length report](https://github.com/storytold/lightcraft/pull/6934#discussion_r5067108707) concerns the old direct long-path binds. Both threads are still unresolved but marked outdated.

Checked issue #6896, aliases and actual-path calls, sharded and legacy migration, the read/probe helpers, log/prefs ordering and tests for alias Move/Discard, ownership, crash recovery, unreadable entries and concurrent publication. Earlier reports that the alias switch leaves old publishers active or fails to count eligible aside files are addressed by retiring under the gate and `stats` chaining the aside files. The final file-replacement race between classification and rename is acknowledged in the PR and prior discussion. No macOS run or actual Windows case-sensitive-volume reproduction.

Exact final head CI: [Linux CI](https://github.com/storytold/lightcraft/actions/runs/52135247986) and [Windows CI](https://github.com/storytold/lightcraft/actions/runs/52135248046) in progress, [SonarCloud](https://github.com/storytold/lightcraft/actions/runs/52135248042) passed, Nightly macOS skipped. The earlier head passed Linux CI and Windows CI. No failure log was available at the final head at the check.

<!-- reviewer:radialmonster:6934:521f408d9cf9e65674effb2be63301490b29ce88 -->


## COMMENT coderabbitai[bot] 2026-12-25T20:10:52Z
<!-- coderabbit-ai-generated:v1 -->

<!-- This is an auto-generated comment: summarize by coderabbit.ai -->
<!-- review_stack_entry_start -->

<a href="https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/6934?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA&amp;cs_source=review_comment"><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change-dark.svg"><source media="(prefers-color-scheme: light)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg" alt="Explain Change →" height="32"></picture></a>

<!-- review_stack_entry_end -->
<!-- This is an auto-generated comment: review paused by coderabbit.ai -->

> [!NOTE]
> ## Reviews paused
> 
> It looks like this branch is under active development. To avoid overwhelming you with review comments due to an influx of new commits, CodeRabbit has automatically paused this review. You can configure this behavior by changing the `reviews.auto_review.auto_pause_after_reviewed_commits` setting.
> 
> - Last reviewed commit: b15aec6b1e179742d58cffa732bcc86e0f10d79d
> - Latest commit, not reviewed: dc03da2558bcfc8c50b147442baf02d831fef775
> 
> Use the following commands to manage reviews:
> - `@coderabbitai resume` to resume automatic reviews.
> - `@coderabbitai review` to trigger a single review.
> 
> Use the checkboxes below for quick actions:
> - [ ] <!-- {"checkboxId":"7f6cc2e2-2e4e-497a-8c31-c9e4573e93d1"} --> Resume reviews
> - [ ] <!-- {"checkboxId":"e9bb8d72-00e8-4f67-9cb2-caf3b22574fe"} --> Trigger review

<!-- end of auto-generated comment: review paused by coderabbit.ai -->
<strong>Merge Risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-normal-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> Moderate</strong> · previous review <code>b15ae</code>

<!-- final_review_risk_start -->
<!-- final_review_risk_label
**Merge Risk:** **🟡 Moderate** · up to `b15ae`
-->
<!-- final_review_risk_coverage:{"sourceCommitId":"b15aec6b1e179742d58cffa732bcc86e0f10d79d","coveredCommitId":"b15aec6b1e179742d58cffa732bcc86e0f10d79d","kind":"reviewed"} -->

The change protects Smart Previews selected through alternate folder names and improves interrupted-migration recovery. A narrow concurrent-publication overwrite window and an error-reporting defect remain. Because migration can delete or replace existing previews, the data-integrity policy makes this a moderate merge risk requiring explicit acceptance or resolution.

[View Merge Risk details in Change Stack](https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/6934/overview?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA)
<!-- final_review_risk_end -->
<details>
<summary><strong>Security architecture risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-high-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> High</strong> · up to <code>b15ae</code></summary>
<dl>
<dd>
<br>

<!-- architecture_review_start -->
<!-- architecture_review_label
### Security Architecture Review

**Security architecture risk:** **🟠 High** · up to `b15ae`
-->


This update carried forward earlier architecture findings. See [earlier review 1](https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6513711726), [earlier review 2](https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6510180109).

**Architecture findings**
- **Major · security · inferred:** A pending Discard can delete a matching Smart Preview that another library relies on, even though the user never selected that folder for deletion. [Earlier review](<https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6513711726>)
- **Minor · security · inferred:** Migration recovery can silently undo a successful repair by another LightCraft process. [Earlier review](<https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6513711726>)
- **Minor · architecture · inferred:** A caller can switch to a different Smart Previews folder without being asked what to do with recoverable previews. [Earlier review](<https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6510180109>)
- **Minor · reliability · inferred:** A pending Build can report success while leaving the selected folder without the new proxy. [Earlier review](<https://github.com/storytold/lightcraft/pull/6934#pullrequestreview-6510180109>)

Full findings are in **Security review details** below.

<details>
<summary><strong>Security review details</strong></summary>
<dl>
<dd>
<br>

The change protects previews when two folder names point to the same files. But a pending Discard can still delete another library’s only offline preview if the old folder name is redirected after the switch. Wait for Build or Discard to finish before repointing an old link or mount, and avoid concurrent writers during recovery on a shared preview folder. If a migration was interrupted, explicitly choose Move or Leave on the next location change: an apparently empty folder can still contain recoverable previews.

**Findings in full**
- **Major · security · inferred:** A pending Discard can delete a matching Smart Preview that another library relies on, even though the user never selected that folder for deletion. This requires a recognized alias switch and redirection of the old spelling before the worker first inspects the candidate. The shortcut saves the new spelling without retiring the job. The worker can then snapshot and recheck the same replacement file under SMART_WRITE; retention is based on the initiating library’s catalog, not the other library’s. If the deleted proxy was its only offline copy, restoring the link does not recover it. The merge base’s epoch advance would reject the pending delete after the switch.
- **Minor · security · inferred:** Migration recovery can silently undo a successful repair by another LightCraft process. When hard-link publication falls back to exclusive create followed by rename, the restore reserves the name with an empty placeholder. A Build targeting that same name can replace the placeholder through its normal repair path. The fallback then renames the aside over the completed repair without verifying that the reserved name still belongs to it. The hard-link path does not use this placeholder, and the fallback does reject a name taken before reservation. Neither protects the fallback from a replacement after reservation. The merge base did not invoke this helper to restore set-aside Smart Previews.
- **Minor · architecture · inferred:** A caller can switch to a different Smart Previews folder without being asked what to do with recoverable previews. If an interruption left only eligible aside files, the location command counts zero ordinary previews and defaults an omitted action to Leave. Migration then restores those previews in the old folder and the command saves the new location. Even with no recovery errors, the recovered previews are unavailable from the new location. Their bytes remain in the old folder, but the caller must know to go back for them. At the merge base, Leave did not recover any files that could invalidate the empty-folder decision.
- **Minor · reliability · inferred:** A pending Build can report success while leaving the selected folder without the new proxy. After the recognized-alias switch, the job still uses the old spelling. If that spelling is redirected while the job is pending, the candidate checks can see no file both before preparation and at commit. With the old epoch still valid, Build can publish and count the proxy in the redirected folder. This is a wrong-target write and a false success, not the deletion of an existing copy. The merge base rejected work from the previous spelling after a successful Leave switch; no wrong-target write is established while both spellings remain equivalent.

**Security Blast Radius**
- _inferred_ — The established exposure is to Smart Preview files at candidate names the LightCraft process can modify. A redirected old path can affect matching proxies in another library; the restore conflict requires another writer to the same folder and proxy name. Loss of a sole proxy can interrupt offline editing and preview-size export until the original or another copy is available.

**Trust Boundaries and Controls**
- _observed_ — SMART_WRITE serializes mutations inside one process. The epoch check rejects retired jobs, and the candidate identity check detects changes between inspection and commit. Neither check binds the path to the originally selected directory when the epoch is unchanged, and the mutex does not coordinate another LightCraft process.

**Before / after behavior**
- _observed_ — The merge base routed different spellings through the normal location change. Head saves a system-recognized equivalent spelling without migration; other location changes scan for crash-left aside files, even when the effective action is Leave.

**Public contracts**
- _observed_ — The documented location command requires Move, Leave or Discard when existing previews are present. Its implementation uses the ordinary preview count to supply an implicit Leave, while a later migration scan separately discovers aside files.

**Dependencies**
- _observed_ — Migration uses the Engine regular-file opener to recheck destination names and the catalog’s publish_new helper to restore an aside.

**Resilience and Maintainability Implications**
- _inferred_ — After an interrupted migration, explicitly choose Move if the recovered previews should follow the library. Recovery runs on the source folder before migration acts, but after the command chooses the action. Check the returned failures and retain the source folder until previews are verified at the chosen location. An empty failure list can still mean a successful restore followed by implicit Leave.
- _inferred_ — For a shared preview folder, pause other LightCraft writers during migration and recovery. That avoids the competing publisher on the fallback path; the app does not enforce cross-process isolation. A successful restore is not evidence that a concurrent repair survived, and rerunning the restore cannot recover the repair’s overwritten bytes.

**Rollout and rollback**
- _inferred_ — The location command checks destination writability before saving either kind of switch. A switch through migration retires pending jobs; a recognized alias switch does not. Until those jobs finish, the operator must keep the prior link or mount stable. After an interrupted migration, the head code attempts recovery when the affected folder is the source of a migration; the merge-base code has no such recovery step. Saving or restoring a location preference alone does not undo completed file changes.


</dd>
</dl>
</details>

<!-- security_architecture_risks new=0 open=2 worst=major partial=1 -->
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

The changes preserve Smart Previews when the selected folder refers to the folder already in use. Migration checks destination files before removing source previews and restores eligible aside previews left by an interrupted migration.

**Changes: Smart Previews folder safety**

|Layer / File(s)|Summary|
|:---|:---|
|**Aside preview recovery** <br> `crates/engine/src/smart.rs`, `crates/engine/src/smart/tests.rs`|Scanning recognizes valid aside preview names in flat and sharded layouts. Recovery restores eligible previews without overwriting occupied names. Tests cover interrupted recovery and unrelated files.|
|**Verified preview migration** <br> `crates/engine/src/smart.rs`, `crates/engine/src/smart/tests.rs`|Migration checks destination paths before removing source previews. It reports uncertain or non-regular destinations and replaces only damaged regular preview files. Tests cover aliases, unreadable destinations, and source preservation.|
|**Same-folder selection handling** <br> `crates/engine/src/cmd/previews.rs`, `crates/engine/src/tests/import.rs`, `docs/whats-new.md`|The command validates the existing choice, checks writability, saves equivalent folder selections, and reports zero handled previews. Integration tests cover alternate paths, links, nested folders, and reopening. Documentation describes the behavior.|

<!-- change_assessment_start -->
















**Estimated code review effort:** 3 (Moderate) | ~30 minutes

<!-- change_assessment_commit:"b15aec6b1e179742d58cffa732bcc86e0f10d79d" -->
<!-- change_assessment_priority:{"version":1,"urgency":"p2","manual":false} -->
**Change:** Bug fix · **Severity of issue fixed:** Medium
<!-- change_assessment_end -->

**Possibly related issues**

- storytold/lightcraft#6816: The issue concerns waiting on the Smart Preview write lock during a folder change. This change does not address that lock wait.

<!-- This is an auto-generated comment: fix attribution related PRs by coderabbit.ai -->

**Possibly related PRs**

- [storytold/lightcraft#26](https://github.com/storytold/lightcraft/pull/26): Introduced the defect this PR fixes, 82 days before this PR was opened.

<!-- end of auto-generated comment: fix attribution related PRs by coderabbit.ai -->

**Suggested reviewers:** `ni-zav`, `echelon`, `radare`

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
| ![Warning](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-warning.svg)&nbsp;Linked Issues check | Details from the previous assessment are unavailable. |

<details>
<summary><strong><sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-passed-14-v2.svg" width="14" height="14" align="middle" alt="Passed" title="Passed"></picture></sup> Passed checks: 3 passed</strong></summary>
<dl>
<dd>
<br>

| Check | Explanation |
| :- | :- |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Out of Scope Changes check | Details from the previous assessment are unavailable. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Description Check | Check skipped - CodeRabbit’s high-level summary is enabled. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Title check | The title states the main behavior change: choosing the Smart Previews folder that is already in use under another name no longer deletes its previews. The changeset does this through migration checks… |

<details>
<summary><strong>Full details: Title check</strong></summary>
<dl>
<dd>
<br>

**Explanation**

The title states the main behavior change: choosing the Smart Previews folder that is already in use under another name no longer deletes its previews. The changeset does this through migration checks in smart.rs, the location command in previews.rs, regression tests, and a docs note. The title is specific and matches the linked issue `#6896` and the PR objectives. It is slightly long at 83 characters, but it is not vague or misleading.

</dd>
</dl>
</details>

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



Thanks for using [CodeRabbit](https://coderabbit.ai?utm_source=oss&utm_medium=github&utm_campaign=storytold/lightcraft&utm_content=6934)! It's free for OSS, and your support helps us grow. If you like it, consider giving us a shout-out.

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

