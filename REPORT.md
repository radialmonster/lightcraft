LaneA review of LightCraft #5521

I updated radialmonster/lightcraft scratch/issue-5521 from ac58241639f6c3c7caa954f5b181eae94b6f6cc2 to 61ff18ab12412c84afb1309ad6a7a783ce64abb6 on upstream main f888da8e13f2d09be1824198a5b5868cb3c1b1a2. The report is the only file on scratch/report-laneA.

Findings and fixes

The original diagnosis is correct. A blocking Unix open of a FIFO waits for a writer before any handle exists. The regular-file check added in #3728 cannot run during that wait. I compiled the two upstream read_regular functions separately. Both read an ordinary file correctly and both timed out on a writerless FIFO. The reviewed commit fixes those reads, including catalog, faces, LUT and mask-preset callers. It missed other routes to the same wait.

• crates/preview/src/disk.rs, open_entry and DiskCache::dims. Both current and legacy header reads timed out on the reviewed branch. Full and header reads now share the nonblocking open and still check the opened file. The size query retains its header-only read.
• DiskCache::get reopened an old hit for writing. A deterministic swap at the write gate proved it advanced an unrelated replacement’s timestamp. A FIFO there could wait for a reader. Unix now timestamps the original handle, keeping one descriptor through decode.
• crates/geocode/src/lib.rs and crates/engine/src/rename/fs.rs. A link to a FIFO stalled map data and sidecar packet reads. Both now open nonblocking before inspecting the handle.
• Lens profiles, SQLite imports and sidecar copies had pathname checks. I replaced a checked ordinary file with a FIFO and measured a blocking open timing out while O_NONBLOCK returned a handle identifying the FIFO. The readers retain their prechecks and check the actual opened file. Copy still verifies Unix device and inode and preserves the Windows reparse-point flag.
• crates/engine/src/import_move.rs and rename/fs.rs. Both comparison routines timed out comparing an empty file to a FIFO. A nonblocking FIFO can return immediate EOF, so treating that alone as proof of an empty copy would be unsafe. Copy, hash and comparison check for regular handles. Rename and import share the comparison, including lengths from those same handles. Failed copies remove the partial output.

Scope and risks

On Linux the flag stayed set. Full reads and seeks matched for 0, 1, 8191, 8192, 65537 and 8388608 bytes. Ordinary disk reads still wait for data as needed. Apple’s open(2) documents the flag, and the macOS engine path uses its Darwin value. Windows pipe clients use different semantics. An unavailable instance can return ERROR_PIPE_BUSY. No explicit WaitNamedPipe loop was added. Existing metadata checks remain, with no new Windows device filter. Windows still reopens for timestamp write access. I ran Linux only. I cannot certify every Windows device, network share or macOS filesystem. The existing engine helper uses zero on some less common Unix targets. This change does not prohibit symlinks to regular files, prevent all path replacements, or bound regular-file I/O latency.

Ordinary XMP sidecar, curve preset, display profile, media and watermark reads already use the engine’s guarded reader. Export publication uses temporary files. Unchecked whole-file or header reads such as keyword lists and embedded metadata in originals are a separate audit. This is not a claim that every arbitrary path is safe. I also reproduced a FIFO swap in catalog temporary-file verification. #3944, #3964 and #4743 already avoid that reopen, so I left it out. Until one lands that race remains.

Duplicates and overlap

I searched both upstream repositories, including closed work. #3728 and #3703 are earlier hardening. No open PR fixes both general readers. I used synthetic local inputs. No provenance-sensitive item was needed. I skipped the previously excluded LightCraft #2442, #2495, #2512, #2999, #3004 and #3021 and craft-libs #365, #458 and #472.

I screened 699 open LightCraft PRs by changed paths and refreshed the list before pushing. Seven heads changed and one PR was added. Those eight merged cleanly and touched no edited Rust files. Across 700 open PRs, I ran git merge-tree against upstream and this branch for 78 distinct PRs, including the refreshed heads. Twelve merged cleanly with this branch. Of 66 conflicts, 65 also conflicted with upstream. #2637 was the only newly conflicting PR. The classifications below refer to the reviewed behaviour, irrespective of unrelated conflicts.

Interacting
• #2637 adds no-follow and nonblocking library-store operations, including writes. Its general read_regular still calls File::open. Keep the nonblocking open before its capped reader.
• #1400 namespaces hit tracking. Preserve its key and the original handle for recency. #4919 changes read, get and dims for clearing, and its new reader must use the safe open.
• #3744 adds access checks. Apply them before opening both inputs in shared comparison and before packet and copy reads.
• #2211 and #3945 change copy and hash verification. #3944, #3964 and #4743 retain verified handles. #5300 changes hashes and cache-key migration. Preserve regular-file checks at the first open in each.
• #2886, #2887 and #2888 track progress during copy, hash and comparison. Progress callbacks cannot release an already blocked open.
• #5065 uses comparison for folder copies. #3748 extends nonblocking flag coverage in the engine. #3470 addresses profile and preset input separately.

Textual only
• #1002 changes cache folder handling. #2915 and #3119 widen comparison visibility. #2934, #2943 and #3143 collide in manifests. #3152 changes SQLite header diagnostics and overlaps in the manifest.

None for this defect
• #1551, #3429 and #4914 change cache setup, visibility or sweeping. #3502 and #3725 change header diagnostics or later page reads. #1775, #2751 and #5576 change adjacent move methods. #5536 changes memory handling. Other candidates touched different functions or related files only.

Checks on Linux, four build jobs

• Expected FAIL before fixes. Two upstream reader timeouts, two preview dimensions timeouts, one wrong timestamp, two auxiliary reader timeouts and three isolated move-reader timeouts. The two original branch FIFO tests passed. The extra temporary-file comparison timed out as noted above.
• PASS after fixes. Catalog 478, preview 41, geocode 18, lensdb 42, engine 2,530. Total 3,109 passed, 0 failed, 17 ignored. Engine previously passed 2,527 before adding the last three tests. Engine doc tests passed with 0 examples. No UI test suite ran.
• PASS regular-file comparison, six sizes with both flags. PASS pathname swap reproduction, one blocking timeout and one immediate nonregular handle. Direct platform documentation requests returned HTTP 403. I checked the published platform docs through GitHub instead.
• PASS cargo fmt --check and git diff --check. Clippy with --all-targets -D warnings initially FAILED on six unwrap/expect uses in a test helper. I changed it to propagate setup errors. PASS on all five crates, plus a focused rerun of the five rename tests.
• PASS cargo check for desktop, CLI, MCP, UI and web. PASS wasm32-unknown-unknown web check with 13 warnings in untouched files. PASS xtask layers (33 crates) and xtask roots (34 roots).
• PASS fresh upstream rebase and both fork pushes. No issue, PR or comment posted.

Draft PR title

Keep library and preview reads from hanging on Unix FIFOs

Draft PR body

Fixes #5521.

A library or cache entry could leave a reader waiting indefinitely for a FIFO writer. The check for a regular file ran only after open returned. Unix readers now open nonblocking and validate the handle before reading. Preview dimensions use the same opening policy as full reads. Updating an old thumbnail’s timestamp on Unix uses the file already read.

Related readers apply the same guard to profile and map data, catalog imports, sidecar operations and copy verification. Import and rename reject nonregular files before comparing bytes, so a FIFO cannot pass as an empty copy.

Tests cover direct FIFOs, symlinks, both preview names, a replacement during a cache hit, empty-file comparisons and failed copy cleanup. The five affected crates passed on Linux, along with Clippy and dependent builds. Windows and macOS were reviewed without native execution.
