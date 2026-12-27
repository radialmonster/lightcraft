## REVIEW wanikhawar 2026-12-27T16:19:06Z 6e02eac2c
Review against `storytold/lightcraft:main@d646a0da8f67` at head `6e02eac2c60c`.

**Verdict.** Keep draft while exact-head Linux and Windows checks run. The current head is mergeable. No new standalone code finding verified.

- Reviewed head `6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d`. Base and diff base `main` at `d646a0da8f672cd97b7deb21e74e4579ed895307`. The original inventory head was `e01b2edaddb2ecc47c123bdc36b67b6775b0ff68`. The intervening merges retain main's import orientation notice, deletion timestamp and Upright test module. The intermediate non-merge commit clarified cleanup comments and extended the in-place reservation test to check that an unreserved second original still moves. The final merge resolves the new What's New overlap. GitHub reports mergeable / unstable, still draft, with no unresolved inline thread at this head. [PR #7030](https://github.com/storytold/lightcraft/pull/7030)
- On desktop, the commit saves and flushes the log before handing off the originals. The worker compares the copy and any backup, rechecks ownership after claiming the name, and checks filesystem stamps immediately before removal. The engine's calling-thread path leaves a reserved original in place instead of waiting. The PR tests cover those paths plus undo, relink, cancel, later batches and file replacement. [Save before handoff](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/import/commit.rs#L1581) [Claim and unlink](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/import/commit.rs#L1981) [Stamp check](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/import_move.rs#L787) [Tests](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/tests/import_move.rs)
- Retained limits are material for release wording. Imports sent through the window control channel still compare originals inline. The sidecar path still lacks the last stamp check, and the original unlink is still by path. The author discloses these existing limits. The correct scope for #5353 is the regular desktop import job. [Calling-thread branch](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/import/commit.rs#L1096) [Sidecars](https://github.com/storytold/lightcraft/blob/6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d/crates/engine/src/import_move.rs#L803) [Issue #5353](https://github.com/storytold/lightcraft/issues/5353)
- **CI.** exact-head Linux and Windows workflows in progress. SonarCloud scan passed and nightly macOS was skipped. No pinned fork workflow. The PR author's listed local checks are unverified in this review. [Linux](https://github.com/storytold/lightcraft/actions/runs/52135171042) [Windows](https://github.com/storytold/lightcraft/actions/runs/52135171039) [SonarCloud](https://github.com/storytold/lightcraft/actions/runs/52135171172)

<!-- reviewer:radialmonster:7030:6e02eac2c60c8c2b3237253c5aa7cf2f08597b7d -->


## COMMENT coderabbitai[bot] 2026-12-26T12:07:49Z
<!-- coderabbit-ai-generated:v1 -->

<!-- This is an auto-generated comment: summarize by coderabbit.ai -->
<!-- review_stack_entry_start -->

<a href="https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/7030?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA&amp;cs_source=review_comment"><picture><source media="(prefers-color-scheme: dark)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change-dark.svg"><source media="(prefers-color-scheme: light)" srcset="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg"><img src="https://storage.googleapis.com/coderabbit_public_assets/review-stack-buttons-v1/explain-change.svg" alt="Explain Change →" height="32"></picture></a>

<!-- review_stack_entry_end -->
<!-- This is an auto-generated comment: skip review by coderabbit.ai -->

> [!IMPORTANT]
> ## Draft PR not reviewed
> 
> Draft PRs are not automatically reviewed by default.
> 
> - [ ] <!-- {"checkboxId":"e9bb8d72-00e8-4f67-9cb2-caf3b22574fe"} --> Trigger a manual review
> 
> To automatically review draft PRs, update your CodeRabbit configuration:
> 
> ```yaml
> reviews:
>   auto_review:
>     drafts: true
> ```

<!-- end of auto-generated comment: skip review by coderabbit.ai -->

<strong>Merge Risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-normal-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> Moderate</strong> · previous review <code>759a1</code>

<!-- final_review_risk_start -->
<!-- final_review_risk_label
**Merge Risk:** **🟡 Moderate** · up to `759a1`
-->
<!-- final_review_risk_coverage:{"sourceCommitId":"759a1998765df3f3d1027ea2ec4c4717a3a163e8","coveredCommitId":"759a1998765df3f3d1027ea2ec4c4717a3a163e8","kind":"reviewed"} -->
<!-- final_review_security_pass:561763f9-592e-4cb2-a416-5ca6cf67db75:eb723142-5b75-43d7-916a-091abff698f8:high -->

Move cleanup leaves several concurrency and lifecycle gaps: originals can be removed despite cancellation or library closure, new Local imports can lose their referenced files, and a replaced source can be deleted without verification. Resolve these issues or explicitly accept the remaining risk before merging.

[View Merge Risk details in Change Stack](https://app.coderabbit.ai/change-stack/storytold/lightcraft/pull/7030/commits/759a1998765df3f3d1027ea2ec4c4717a3a163e8/runs/561763f9-592e-4cb2-a416-5ca6cf67db75/overview?scope=ghh_OusAJGA4HG8ljoOV0wJvVx8NmnZIjc2DdjmxOu0xZWA&cs_focus=merge-risk)
<!-- final_review_risk_end -->
<details>
<summary><strong>Security architecture risk:</strong> <strong><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/review-comment-icons-v1/risk-high-16.svg" width="16" height="16" align="absmiddle" alt=""></picture> High</strong> · up to <code>759a1</code></summary>
<dl>
<dd>
<br>

<!-- architecture_review_start -->
<!-- architecture_review_label
### Security Architecture Review

**Security architecture risk:** **🟠 High** · up to `759a1`
-->


**Architecture findings**
- **Inline context · architecture · inferred:** [The desktop task delegates irreversible deletion to a worker that does not observe accepted activity cancellation until the UI relays it.](<https://github.com/storytold/lightcraft/pull/7030#pullrequestreview-6514452101>)
- **Inline context · architecture · inferred:** [Library replacement now relies on retiring the old cleanup identity, but it does not revoke a claim a Move worker has already obtained.](<https://github.com/storytold/lightcraft/pull/7030#pullrequestreview-6514452101>)
- **Major · security · inferred:** [The deferred worker separates proof that the files match from authority to unlink the source path.](<https://github.com/storytold/lightcraft/pull/7030#pullrequestreview-6514452101>)

<details>
<summary><strong>Security review details</strong></summary>
<dl>
<dd>
<br>

Desktop Move imports no longer block the window while checking copies. However, an accepted cancellation can still be followed by removal of originals the worker had not yet reached, and replacement of the engine’s open library does not revoke a removal claim the worker already holds. The worker also checks file contents separately from deletion, so changes to source or destination paths can invalidate what it verified. If retaining the source matters, use Copy rather than relying on cancellation, Undo, or a library switch to preserve it. Those actions do not restore an original already removed.

**Security Blast Radius**
- _inferred_ — The demonstrated change concerns local files selected for Move and their copies, backups, and sidecars, within the desktop process’s existing filesystem permissions. The worker reuses the application’s local authority; no new network recipient or credential grant was established.

**Trust Boundaries and Controls**
- _observed_ — The library claim protects tracked catalog changes such as Undo, removal, and relinking once they are published. It does not protect independent filesystem mutations. The desktop receives moved and kept results and logs kept paths and reasons locally; the old commit already produced kept-path reporting inputs.

**Before / after behavior**
- _observed_ — Both versions save and flush the library before removing source files. Base removes photos and their sidecars inside the commit flow; head leaves source removal pending after commit and writes the commit-time automatic sidecars before handing off the removal work.

**Public contracts**
- _observed_ — Successful commit_batch no longer means Move removals are complete. A caller that wants the full Move outcome must take and run the cleanup and consume its result. The desktop task does so across ticks. The engine’s commit_prepared wrapper still runs cleanup inline and merges the results before returning to callers such as the import job, Lightroom, and Synchronize Folder.

**Service and deployment topology**
- _observed_ — The new handoff is in-process. Native desktop builds use a named thread and channels; the wasm branch runs the same cleanup inline. The evidence does not establish whether a deployed wasm target offers Move import.

**Data and control flow**
- _observed_ — The worker receives placed paths, photo IDs, backup outcomes, a weak library claim, and ownership notifications. It does not read the catalog. Tracked ownership edits publish under the same mutex, and removal drains those notifications before deciding. Sidecars for already removed photos are handled afterward, even after stop, with their own copy, backup, and shared-sidecar checks.

**Resilience and Maintainability Implications**
- _observed_ — A save or flush failure prevents handoff. A worker that cannot start or accept a batch removes nothing from that batch. A normally returned worker result distinguishes moved from kept; a missing batch result is instead counted as kept. That fallback is not proof that every source still exists if execution stopped after a deletion but before acknowledgment. Per-file panic handling narrows that possibility, and source inspection did not establish a reachable mid-batch failure that loses the whole result. After an interrupted or unacknowledged batch, check the files rather than rely on the aggregate toast.

**Rollout and rollback**
- _observed_ — Catalog save remains the prerequisite verified by the engine before cleanup can start. Pending removal work is held in memory, not shown as a durable retry queue. Dropping an unrun batch leaves the saved copies and source entries in place; it does not roll back the import. Cancellation is intended to stop future removals, not reverse completed ones, and sidecars can still follow a photo already removed. After interruption, verify the source and destination before manually cleaning up; do not treat restarting, Undo, or changing libraries as restoration of an already removed source.


</dd>
</dl>
</details>

<!-- security_architecture_risks new=1 open=1 worst=major partial=1 -->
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

Import with Move now defers original-file verification and removal until after the library batch is saved. The import task runs Move work outside the UI thread on non-wasm targets, coordinates removal with library changes, and reports originals that were removed or kept.

**Changes: Import with Move**

|Layer / File(s)|Summary|
|:---|:---|
|**Queue and run Move cleanup** <br> `crates/engine/src/import*`, `crates/engine/src/import/commit.rs`, `crates/engine/src/tests/import_move.rs`|Batch commits save Move placements and expose them through `MoveFiles`. The worker checks backup and destination copies before removing originals. Tests cover successful removal, cancellation, and cases that keep originals.|
|**Coordinate removal with library changes** <br> `crates/engine/src/lib.rs`, `crates/engine/src/library.rs`, `crates/engine/src/tests/import_move.rs`|The session publishes relevant ownership changes to Move workers and coordinates the cleanup claim. Tests cover undo, removal, relinking, library changes, and claim contention.|
|**Run cleanup from the import task** <br> `crates/ui-egui/src/dialogs/import/task.rs`, `docs/whats-new.md`|The import task dispatches Move batches, tracks cancellation and completion, and reports removed or kept originals. The notes document the status and conditions that keep originals.|

<!-- change_assessment_start -->








**Estimated code review effort:** 4 (Complex) | ~45 minutes

<!-- change_assessment_commit:"759a1998765df3f3d1027ea2ec4c4717a3a163e8" -->
<!-- change_assessment_priority:{"version":1,"urgency":"p2","manual":false} -->
**Change:** Bug fix · **Severity of issue fixed:** Medium
<!-- change_assessment_end -->

### Sequence Diagram(s)

```mermaid
sequenceDiagram
  ImportTask->>MoveFiles worker: Dispatch committed Move batch
  MoveFiles worker->>Filesystem: Verify backup and destination copy
  MoveFiles worker->>Library: Check library identity and recorded changes
  MoveFiles worker->>Filesystem: Remove eligible original
  MoveFiles worker-->>ImportTask: Return removed and kept results
  ImportTask->>ImportTask: Update status and completion
```

<!-- This is an auto-generated comment: fix attribution related PRs by coderabbit.ai -->

**Possibly related PRs**

- [storytold/lightcraft#1500](https://github.com/storytold/lightcraft/pull/1500): Introduced the defect this PR fixes, 73 days before this PR was opened.

<!-- end of auto-generated comment: fix attribution related PRs by coderabbit.ai -->

**Suggested reviewers:** `radare`, `bruno-alumn`, `aiongg`

</dd>
</dl>
</details>

<!-- walkthrough_end -->
<!-- pre_merge_checks_walkthrough_start -->

<details>
<summary><strong>Pre-merge checks: <sup><picture><img src="https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-counter-passed-14-v2.svg" width="14" height="14" align="middle" alt="Passed" title="Passed"></picture></sup> 4</strong></summary>
<dl>
<dd>
<br>

| Check | Explanation |
| :- | :- |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Linked Issues check | Details from the previous assessment are unavailable. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Out of Scope Changes check | Details from the previous assessment are unavailable. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Description Check | Check skipped - CodeRabbit’s high-level summary is enabled. |
| ![Passed](https://storage.googleapis.com/coderabbit_public_assets/pre-merge-checks-passed.svg)&nbsp;Title check | The title names the main change: byte-for-byte comparison of moved originals and their backups now runs on a worker instead of the UI thread. The changeset matches this: MoveFiles::run runs verificati… |

<details>
<summary><strong>Full details: Title check</strong></summary>
<dl>
<dd>
<br>

**Explanation**

The title names the main change: byte-for-byte comparison of moved originals and their backups now runs on a worker instead of the UI thread. The changeset matches this: MoveFiles::run runs verification and source removal on a worker, and the desktop UI dispatches Move batches to it. The title is specific and short, and the issue reference (`#5353`) matches the linked issue. The title's claim of comparing moved originals is accurate, though the PR objectives mention PR `#7030` while the title references `#5353`; this is a numbering discrepancy, not a title problem.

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



Thanks for using [CodeRabbit](https://coderabbit.ai?utm_source=oss&utm_medium=github&utm_campaign=storytold/lightcraft&utm_content=7030)! It's free for OSS, and your support helps us grow. If you like it, consider giving us a shout-out.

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

