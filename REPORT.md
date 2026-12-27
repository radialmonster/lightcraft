Reviewed: 0cc1bbb1fb0c72961f5193bf99ddd76c1c00b95d
Verdict: NOT CLEAN

Review of pull request #6885 at claude/6885-d7, against its merge base 03aa29a7b with upstream main.

Neighbour list (my own, made before reading the author's report)
Places that write a photo's develop settings, and whether they leave a History step:
- Sliders, Reset, Paste, Sync, Auto Sync, presets, snapshots and version restores, commands, CLI, control channel, MCP: go through develop_op_supplied (lib.rs:3157-3167), which adds a step. Read Metadata from File too (sidecar.rs:1977, cmd/xmp.rs:52).
- Import dialog preset and adjustments: add a step (import/commit.rs:1213-1231). The preset has added one since it was introduced (852e8fca4, before v0.9.1).
- Clear History keeps one step (cmd/develop.rs:2186). Trimming keeps the newest steps (catalog model.rs:587). An undo puts history and settings back together.
- Photo Merge: Auto Settings and Auto Crop run as commands (merge.rs:1037-1046), so they add steps.
- File import and Local browse reading the sidecar or embedded XMP (sidecar.rs:478-497 merge_into, import/commit.rs:377): set `edited`, no step. That is true for another app's crs: settings and also for LightCraft's own lc:settings (DevelopPatch::Full, sidecar.rs:303).
- Synchronize Folder reading new sidecar contents (sync.rs:827): no step.
- Duplicate (cmd/convert.rs:1390): keeps the settings and `edited`, clears History.
- Lens choice (cmd/lens_choice.rs): no step on main; this head adds one. Libraries written by main since df23d4edb (2026-11-13) have choices with no step. No released tag has the feature (the newest tag, v0.9.1, is from 2026-10-17).
- Lens refresh (convert.rs:1088), mask refresh (segment.rs:597, masks.rs:670), the upgrade snapshot (library.rs:630): system writes.
- Catalogue import: new records and virtual copies. A copy is cloned from its master with the master's History (lightroom_catalog.rs:1836-1849), unlike a copy made in LightCraft, which starts with its own single step (cmd/organize.rs:134).
Compared with the author's list: the author lists Duplicate only as a follow-up and mentions the inherited History of a catalogue copy without drawing a conclusion. The list leaves out LightCraft's own sidecar settings read into a new or rebuilt library, and Synchronize Folder.

Regression pass (inputs whose result differs from main)
1. stored_edited at lightroom_catalog.rs:1825, from `edited.is_some()` to `edited_here()`:
   a. Settings only from another app's XMP (file import, Local browse, retry after a cut): main kept them and counted them, this head replaces them. Intended (#3434).
   b. Settings from an earlier catalogue import, untouched in LightCraft: main kept them, this head replaces them on reimport. Intended, and the new doc text says so (docs/lightroom-catalog-import.md:84-87). It also fits main's "Existing LightCraft edits are preserved".
   c. A person's LightCraft settings restored from LightCraft's own sidecar (lc:settings) into a new or rebuilt library: main kept them, this head replaces them with nothing counted. NOT intended: finding 1.
   d. A Duplicate's edits: main kept them, this head replaces them. NOT intended: finding 2.
   e. A lens choice made with a main build from before this change: main kept it, this head replaces it. Finding 4 (low).
   f. History with no edit time (the History cursor moved back to Import): main replaced the settings, this head keeps them. Safe side, fine.
   g. A catalogue copy of a master edited in LightCraft: kept on both. Finding 3, which the new rule claims to settle and doesn't.
2. The preserved count (lightroom_catalog.rs:1941): the just_imported exception is gone. A record the file step just added has no History, so keep_develop is false and the count matches main for such records. It differs only through 1c to 1g.
3. packet_on_import_look (lightroom_catalog.rs:1953, :2159): new. It resets the photo to its import look before an edited row's usable packet, for a photo that is not untouched and has no History. Differs from main for 1a, 1b (intended), and 1c and 1d (the person's settings are reset before the packet is merged; part of findings 1 and 2). A packet with nothing usable leaves the settings alone, as main does.
4. library_row_start (lightroom_catalog.rs:2207): the same predicate, moved into packet_edit. No difference.
5. lens_choice.rs:72-84: a step and, for a first edit, an Import step. The undo is still one step (one batch). Copies get their own steps. No other difference.
6. The removed bookkeeping from earlier rounds (format 34/36 marker, one-record batching, FileOnly…): this head matches main there. journal.rs and lightroom_job.rs have no diff against main.

Findings
1. HIGH: a person's LightCraft edits that come back from LightCraft's own sidecar are replaced with no notice. This loss is new in this pull request.
   Where: lightroom_catalog.rs:1825 (stored_edited = edited_here()) and :2159-2162, with sidecar.rs:478-497 (merge_into sets `edited` and adds no step for DevelopPatch::Full, our own lc:settings). The same happens at import/commit.rs:377 and sync.rs:827.
   Scenario: someone edits in LightCraft with sidecar writing on (Exposure +1). Later they start a new library, or rebuild a lost one, from the same folder. Their settings come back from test.xmp's lc:settings with no History step. Then they import their old Lightroom catalogue without "update existing" (Exposure -0.5). This head gives the photo -0.5, reports preservedExistingEdits 0 and warns of nothing. Main kept +1 and reported 1.
   Proof: probe test probe_6885_person_settings_without_history, case "sidecar". It passes on the merge base and fails on this head ("exposure -0.5, preservedExistingEdits 0"). The import is still one undo step, but nothing in the report tells the person to undo.
   Fix at the cause: lc:settings exist only because LightCraft wrote them from a library photo, so they are a person's LightCraft settings. A read that applies a Full patch should make the record say so, so the one rule holds. One way: merge_into adds a History step (for example "Settings from sidecar", with the import start step under it) when a Full patch differs from the photo's import look. Do this at import, Local browse and Synchronize Folder. The other way: the catalogue import counts such a photo as edited. Add the probe as a test.
2. MEDIUM: Duplicate as a new file loses its edits at a later catalogue import. This is new in this pull request, not a follow-up.
   Where: cmd/convert.rs:1390 (q.history.clear()), read at lightroom_catalog.rs:1825.
   Scenario: someone duplicates an edited photo (test-copy.ARW, Exposure +1). A catalogue naming test-copy.ARW (Exposure -0.5) is then imported without "update existing". This head gives the copy -0.5 and reports nothing kept. Main kept +1 and reported 1.
   Proof: the probe's "duplicate" case passes on the merge base and fails on this head.
   Fix: Duplicate keeps the photo's History; it is the copy's own past, and a separate Vec in the record shares nothing. Or it gives the copy a step of its own, as cmd/organize.rs:134 does for a virtual copy.
3. MEDIUM (a History the person didn't make): a catalogue import's virtual copy takes its master's History, so the copy is counted as edited in LightCraft.
   Where: lightroom_catalog.rs:1836-1849 (p cloned from the stored or staged master, history and history_cursor included).
   Scenario: the master was edited in LightCraft (History: Import, Contrast). The first catalogue import adds its virtual copy (Exposure -0.5); the copy's History shows the master's two steps. The copy is edited again in the other app (Exposure -1.5) and the catalogue is reimported without "update existing". The copy stays at -0.5 and is reported as a preserved edit. That is #3434's symptom (the catalogue's newer edit lost and reported as kept), reached through a copy. The new doc text says an earlier catalogue import's settings are replaced.
   Proof: probe probe_6885_catalog_copy_of_an_edited_master_takes_a_reimport fails on this head and on the merge base. Main had the fault too, but this pull request makes History the only answer and says it settles virtual copies.
   Fix: a copy that the catalogue import makes starts with an empty History and no cursor (the master's steps describe the master). Then the rule gives the copy what its row gives it.
4. LOW: a lens choice made before this change has no step.
   Where: lightroom_catalog.rs:1825.
   Scenario: libraries written by main builds since 2026-11-13 (df23d4edb), in which a lens profile choice was the only edit. A catalogue import now replaces it. No released version is affected. Either a note in the whats-new entry, or count a photo with embedded_lens source Chosen as edited.

Root cause
- The cause of #3434 is that `edited` is set by a file read exactly as by a person's change (sidecar.rs:496), so the import couldn't tell them apart. Taking the answer from the record instead of guessing per path is the right level, and it removes the per-path flags of earlier rounds. The three maintainer notes are settled at their root for settings read from another app's XMP. The format marker is gone (journal.rs matches main). A packet with nothing usable is no edit, through one function, packet_edit. A retry no longer depends on how the log is grouped.
- But "History has a step" is a proxy, and the record does not keep it in step with what it stands for. Settings can be a person's and carry no step in this library: LightCraft's own lc:settings read back (finding 1), Duplicate (finding 2), an older lens choice (finding 4). And a record can carry steps that no person made on it (a catalogue copy, finding 3). I reached the same fault by three other paths with cheap probes, so as it stands this is a symptom-level fix for those paths. The fix belongs where the record is written: every path that brings a person's settings into a record must leave the step (Full-patch reads, Duplicate), and a path that copies another record's state must not copy its History (catalogue copies). Then the one rule is true and no special case is needed in the import.
- Interplay with #6980: not checked.

Thread replies (are they true at this head?)
- PRRT_kwDOU1ac_M7JQY--: true. There is no format change; journal.rs matches main.
- PRRT_kwDOU1ac_M7JQY_C: true. The nonnumeric Contrast case is tested and passes.
- PRRT_kwDOU1ac_M7JQY_F: true for settings from another app's XMP. A retry of a file step that restored lc:settings has finding 1's fault.

Nits
- docs/whats-new.md: "a photo you only imported ... takes the catalog's settings" should say that a reimport now replaces what an earlier catalogue import gave a photo you didn't edit in LightCraft, since that changes from main.
- model.rs:817 doc of edited_here lists Duplicate implicitly among the changes that keep History, which is not true (convert.rs:1390).

Out-of-scope follow-ups
- Read Metadata from File of another app's stale sidecar adds a History step (sidecar.rs:1977), so the photo then counts as edited and keeps the stale settings at a catalogue import. It is the person's own action, the same as on main; worth a sentence in the docs.

Checks run
- Built the engine lib tests at this head. RUST_TEST_THREADS=2, targeted filters on this head: lightroom_catalog:: 154 passed (plus my 2 probes failing), lightroom_job 19 passed, lens_choice 17 passed, history 63 passed (plus 1 probe failing).
- Three probe scenarios on this head and on the merge base 03aa29a7b, results as above. The probes are not pushed; their code is in this session only.
- cargo fmt --all --check: ok. No CRLF in the diff, no scratch files.
Not run: clippy, the catalog crate tests, the sidecar/presets/import/white balance engine filters, wasm, layers, parity, a revert of the author's tests (the author reports 8 failures without the fix), the #6980 meeting point.
