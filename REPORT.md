Reviewed: bcf1d14fd3120d1fa35f7415ed6fa15d0ab2d45e
Verdict: CLEAN

PR #7012 (issue #2683) as a whole, merge base ed55d2f8, five commits, newest bcf1d14fd read with most care.

Neighbour list (made before reading the author's report)
- LockError producers/consumers: engine lock_in (library.rs:677) and check_library (library.rs:1020) format it into EngineError::LibraryInUse; CLI library_error (apps/lightcraft-cli/src/main.rs:152); MCP and the UI only show the string. No caller matches on a variant, so the new variant changes no control flow.
- check_library on the library already open in this session: skipped by the `current` test, so no new InThisProcess there in the ordinary case.
- Unlocked opens (no lock support, refused entry): no HELD entry, empty token, Drop skips them.
- Drop: note removal, unlock, HELD entry under one guard; failed unlock closes the handle; no LibraryLock is dropped while HELD is held (no re-entry deadlock).
- Two processes (ordinary case): InUse(Some(note)) unchanged; missing note now says "a program that can't be identified".
- Copied library folder, moved/renamed folder while held, note missing/unwritable, note naming this pid from another host, stale note after a crash with pid reuse.
- Unknown identity: non-unix/windows targets (web), Windows volumes without file IDs (zero IDs rejected in safe_file.rs:968 and wincolor), metadata failure on Unix.
- Threads: HELD is process-global; tests at RUST_TEST_THREADS=2; churn of take/release in two threads.
- Cost: HELD held across try_lock, note write/remove (slow shares) on the UI thread.
- UI tests that stand in for another program.
The author's lists (reports and threads) cover the same set; nothing with a real scenario is missing.

Earlier review points, checked at this head
- coderabbit PRRT_kwDOU1ac_M7JKlmx (note read/removal outside HELD): settled at the root. acquire writes the note under HELD right after the push (lock.rs:290-300), the refusal reads it under the same guard (lock.rs:303-307), Drop takes HELD before remove_own_note (lock.rs:391-401). The reply line, including that the write had the same gap, is true.
- coderabbit PRRT_kwDOU1ac_M7JKlm3 (copied-note expectation): the test now runs with identity known and forced unknown and expects the documented result in each; true as replied.
- AutoCraft (mrev) 1 docs: lock.rs:7, :123, :31 and acquire's doc are updated as suggested. 3 UI tests: launch_library.rs:160/243/892 and switch_library.rs:273/303/572 now use lock_as_another_process. 2, 4, 5 are documented trade-offs (module doc, HELD doc, author's hostile read).

Findings
None that make it NOT CLEAN.

Nits
1. crates/catalog/src/lock.rs:32 says "a held file keeps its number, so no other file has it meanwhile". That holds within one volume, but a Windows volume serial plus file ID is not unique across volumes: a sector clone of a library drive has the same serial and the same MFT numbers. Scenario: E:\Library open here, its clone F:\Library open in another LightCraft; opening F: here is refused (correct) but told as InThisProcess. Only the message is wrong. Fix if wanted: on a match by identity, also require the note at that folder to carry the held lock's token when a note is readable, or word the doc as "on that volume".
2. apps/lightcraft-cli/src/main.rs:152 appends the "one headless mcp --library connection per library / use --connect" advice to every LibraryInUse, now including InThisProcess, where no other client is involved. Harmless; could be skipped for that case once the engine keeps the kind.
3. Test gap: refusal's host condition (lock.rs:237, a note with this pid from another host must still name that host) has no test; a half-right fix that drops `n.host == host_name()` passes every test. One assertion in a_lock_of_unknown_identity_is_told_by_its_note_s_token with pid = this pid and host "elsewhere-host" would cover it.

Out-of-scope follow-ups
- On file systems where flock is emulated with per-process POSIX locks (some NFS mounts on Linux), a second acquire in the same process is not refused at all, and the first drop releases both. HELD could now detect it: an Ok try_lock whose file_id is already listed (lock.rs:290). Scenario: library on NFS, switch to the same library by another path; two catalogs write it. Pre-existing on main.

Checks run
- cargo fmt --all --check: ok.
- cargo test -p lightcraft-catalog --lib, RUST_TEST_THREADS=2: 605 passed, 0 failed, 3 ignored.
- Mutation: Drop with remove_own_note outside HELD (guard only around retain): the unknown-identity churn test failed 3 of 3 runs, the known-identity one passed (as expected, the list entry still outlives the unlock). So the newest commit's test fails on that half-right fix.
- cargo test -p lightcraft-engine --lib library, RUST_TEST_THREADS=2: 257 passed, 0 failed, 1 ignored.
- cargo test -p lightcraft-ui-egui --lib tests::launch_library tests::switch_library tests::library_problem, RUST_TEST_THREADS=2: 77 passed, 0 failed.
- cargo clippy -p lightcraft-catalog -p lightcraft-engine -p lightcraft-ui-egui --all-targets -D warnings: catalog and engine clean; ui-egui fails with 20 drop_non_drop/similar errors under rustc 1.98.1, all in test files this PR does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, date_picker, point_color_controls_tests.rs, history_sdk_action_tests.rs): pre-existing, not this PR's.
- Hygiene: no CRLF, no scratch files, no other vendors' names in the diff or commit messages.
Not run
- Full revert of the PR (the tests use the new variant and don't compile without it); the author's reverted runs were not repeated beyond the mutation above.
- wasm check (no wasm32 target installed here); catalog's new code is cfg-gated to None identity there by reading.
- Windows and macOS; network and FAT/exFAT volumes.
- Full ui-egui suite (memory).
