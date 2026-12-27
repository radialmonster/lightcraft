Reviewed: 296c8f1533205dd2fad2e15b9ddb92d7dfdf44eb
Verdict: NOT CLEAN

Pull request #5593 (Edit In), whole diff against merge base 076d19650 with upstream main, newest commit 296c8f153 read closely.

Own neighbour list (made before reading the author's report)
- library.import's path index (import/job.rs look_up_library, sort_by_library): every record with a file, Recently Deleted and browsed (Local) records included. FINDING 1.
- import's content index (by_hash, raw hash): switched off for the render by new_by_content. Checked, fine.
- Recently Deleted restore by path or content: onDeleted "skip" plus held names. Fine.
- The XMP sidecar import reads next to the render's name: main does the same, follow-up.
- Export placement for every other caller (Disk::native, Placer): unchanged; COPY_NUMBERS refactor is the same 1..1_000_000 loop.
- Undo: new one-step merge in edit_external. Probe: earlier steps are kept (see nits).
- Find Missing on the gone copy: missing.rs skips files another photo uses, so the gone record is never relinked onto the new render's file. Fine.
- Virtual copies (file_owner), stacks (stack.group), Recently Deleted: covered by the 18-case table.
- CLI, MCP, control channel, app menu: one engine command. Web: fold_key now compiled for wasm, pure function.
- Windows/macOS: Path equality takes both separators; folder identity uses from_path_any (opens folders) with a canonical-path fallback; names folded for case and Unicode form. Plain-text search: fold_name, edit_copy_records, own_copy, matches_export_name are used only in cmd/convert.rs and export/place.rs; no cfg(windows)/macos/wasm-only uses.
- Background import or Auto Import running during Edit In; two sessions on one library: same as main (follow-up).
- Cost with 50,000 photos: one pass of string tests, no file system call for other names. Fine.
The author's list leaves out browsed (Local) records and the sidecar name.

Findings
1. (P2) A browsed (Local) record is still matched by its path and handed to the editor with its own edits. crates/engine/src/cmd/convert.rs:716 (edit_copy_records: `s.catalog.photos().filter(|p| !p.local)`).
   Scenario, run as a probe test at this head: beach.png in the library. The user browses its folder in Local, where a file beach-Edit.tif is, and sets exposure -2 on it. That file is then deleted outside the app. library.browse's forget_gone keeps a changed Local record (browse.rs:85), shown as missing. The original's exposure is set to +1.5, then Edit In. The list leaves the Local record out, so beach-Edit.tif counts as free. The render is written there, and import's by_path finds (id, local=true). sort_by_library/promote turn that record into a library photo. Result: Edit In returns id 2, the browsed record, now in the library with exposure -2 on top of a render that already has +1.5. Its stored facts are replaced. Probe output: "PROBE result ... id 2 ... beach-Edit.tif", record after: local gone, exposure -2.0, content hash changed.
   This is the path match the brief's point (1) asks about. The PR body ("no record is ever taken for the render because of its path") and What's New are not true for it. The `!p.local` filter is code this PR adds. main does the same through the code the PR replaces, but the PR's new rule exists to rule this out.
   Fix at the cause: the held names must come from the same set import's path index uses, not a second hand-kept subset. Hold the names of browsed records too, and never open one: drop the `!p.local` filter and use `file_owner(s, p).filter(|o| !o.local)` as the owner. Tried here: the probe passes, and all external_edit/edit_copy/convert tests pass (45). Add the probe as a test (browsed, changed record whose file is gone: render on another name, record unchanged and still local).

Root cause
My own reading before the author's: Edit In gives its render to library.import. Import has two identity rules, a record at the same path and a record with the same content, and neither answers Edit In's question. The content rule is now switched off for the render (new_by_content). The path rule is avoided by never writing the render on a name a record holds. That removes the cause for the record kinds the list covers. It does not remove it completely: the list is a second copy of import's by_path set, kept in step by hand, and it already differs from by_path (finding 1). Other paths I tried to the same fault: a record spelled through a link or in another letter case (listed by folder identity and folding, so held); a trashed record (held); a record in another folder (by_path compares the exact spelling, so it cannot name the render). Only the Local record gets through. So the fix is at the right layer and nearly complete, but by the rule it is a partial fix until both sides use one predicate.
The maintainer's 12-26 P2 (unrelated stale entry reloaded) is settled at its root: Edit In no longer reloads, relinks or restores any record but the photo's own copy holding the render's exact bytes. Thread PRRT_kwDOU1ac_M7JQY_E is moot: crates/ui-egui is not in the diff, and Edit In no longer adds warnings or notices about other photos. The reply line is true.

Regression pass (whole diff, inputs whose result differs from main)
- Copy whose file is gone (library, Recently Deleted, master or virtual): main handed over or restored the old record. Now the render is added under the next name and the record is untouched. Intended.
- Saved-over copy (#4252): main opened the saved-over copy, or failed. Now the render is added. Intended.
- Unrelated photo with the render's bytes, in the library: main failed and removed the render. Now it is added beside it. In Recently Deleted: main restored it (#6114). Now untouched. Intended.
- Unrelated stale record elsewhere (maintainer's P2): untouched. Intended.
- A gone record at an Edit In name that was not this photo's copy, or one differing only in letter case: the render is numbered. Intended, conservative.
- A same-bytes photo named beach-Edit-backup.tif or beach-Edit.psd beside the original: main's prefix test could open it. Now the render is added. Acceptable (not an export name).
- Only trashed virtual copies left at the name: main restored the virtual copy. Now the render is added. Intended.
- Browsed (Local) record at the free name: unchanged from main, still matched by path. Finding 1.
- Several photos: main had one undo step per photo action; now one step. Intended, probe-checked.
- Failure text: "the edit copy could not be added to the library: <reason>". Cosmetic.
- Export for every other caller: no difference.

Nits
- edit_external's merge counts commits (convert.rs:618) while import_finished may already have folded import's own commits into one entry. Today import makes one commit here (probe: commits +2, undo +1, the earlier rating kept after one undo). An import that made two would make the outer merge fold one unrelated earlier step. Counting undo entries before and after would be sturdier.
- own_copy reads the render, then import reads it again when a same-size copy exists (author's follow-up).

Out of scope follow-ups
- Stray sidecar: a leftover beach-Edit.xmp with no record (its photo removed, its image deleted) is read by import for a render written at beach-Edit.tif. import/job.rs import_sidecar. main does the same. Not run.
- A background import of the original's folder already in progress can add a second record for the render when it commits. Main same. Not run.

Checks run (head 296c8f153, RUST_TEST_THREADS=2)
- cargo fmt --all --check: clean.
- cargo +stable clippy -p lightcraft-engine --all-targets -- -D warnings with rustc 1.101.0 (rustup update stable): clean. The desktop app was not clippy'd: no ui-egui or app file changed.
- cargo test -p lightcraft-engine --lib -- xmp import export missing trash convert undo (rustc 1.98.1): 1397 passed, 1 failed, 1 ignored. The failure was my probe for finding 1. Without the probes, 44 passed for external_edit edit_copy convert:: and the import test.
- Probe tests, not committed: the browsed record (fails at head, passes with the proposed fix); the undo merge keeps earlier steps (passes).
- Half-right check: held names compared without folding: 2 tests fail, as the author says.
Not run: wasm32 check (target not installed here), full engine suite, ui-egui and CLI end-to-end tests, the app, Windows and macOS builds, the author's revert run (not repeated).
