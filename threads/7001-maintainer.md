## REVIEW wanikhawar 2026-12-27T16:18:48Z 98a794886
Review against `storytold/lightcraft:main@d646a0da8f67` at head `98a794886fe6`.

**Code ready by inspection. No new findings.** Reviewed head `98a794886fe658c1876240d39e79ff130d6361fe`. GitHub base `main@189649f6b42843a3a7377b3ec07ecb1056f53492`. GitHub reports clean and live main merge-tree passed.

Existing immediate refusals stay immediate. A request waiting on the saved folder transfers its reply sender to the completion callback and receives the foreground result, background acceptance, dialog or error. The callback still shows the UI error. Library/selection snapshot, task spawn error, an already-running check, retained dialog and late answer delivery were checked. New tests exercise a real local socket and timed-out response followed by another request. The headless transport tests check foreground success, changed preferences, a file in the place of the folder and missing-folder dialog. The background/queued result flows through the same callback and is documented, with no separate desktop MCP runtime verification. All five review threads resolved. [Control handler](https://github.com/storytold/lightcraft/blob/98a794886fe658c1876240d39e79ff130d6361fe/crates/ui-egui/src/control.rs#L655-L670) · [Folder task](https://github.com/storytold/lightcraft/blob/98a794886fe658c1876240d39e79ff130d6361fe/crates/ui-egui/src/menus/run.rs#L2616-L2684) · [Socket tests](https://github.com/storytold/lightcraft/blob/98a794886fe658c1876240d39e79ff130d6361fe/apps/lightcraft/src/control_server.rs#L537-L596) · [#5729](https://github.com/storytold/lightcraft/issues/5729)

CI attached to the head passed Ubuntu lint/four shards/gate and Windows lint/build/four shards/gate, and SonarCloud scan passed (coverage shards skipped). macOS nightly skipped. The Linux job checked out `6f8242f932e056d2216ad019db7f7d596d32f119`, with the reviewed head as second parent and the reported base first. [Linux](https://github.com/storytold/lightcraft/actions/runs/52105005214) · [Windows](https://github.com/storytold/lightcraft/actions/runs/52105005185) · [SonarCloud](https://github.com/storytold/lightcraft/actions/runs/52105005316)

<!-- reviewer:radialmonster:7001:98a794886fe658c1876240d39e79ff130d6361fe -->


## COMMENT wanikhawar 2026-12-27T16:25:58Z
@autocraftbot review and merge

## COMMENT autocraft-bot[bot] 2026-12-27T16:26:11Z
_Automated reply_

@wanikhawar Approved for merge by wanikhawar if the full review finds no blocker; AutoCraft makes its fixes and merges on green CI.

