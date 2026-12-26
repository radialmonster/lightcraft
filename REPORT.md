Reviews of claude/7012-c1 (PR #7012, issue #2683) and claude/6852-r3 (issue #6852)

(a) claude/7012-c1 at b0f34eb9b (one commit on PR head eec6242d8)
Report read: claude/report-7012-c1; threads/7012.md.

Verdict (a): CLEAN

Both threads are settled at the root. Ownership is now decided by the identity of the refused file itself (crates/catalog/src/lock.rs:159-175, :248), not by folder equivalence or the note's token, so a copied note gives InUse(None). OpenedFolder::same_folder is untouched for folder recovery; the removed OpenedFolder::identified was added by the PR and has no other caller.

Critical section (lock.rs:240-251 acquire, :346-354 Drop):
- No deadlock: HELD is the only lock taken, never inside another and never recursively (refusal() now takes the result, :180). fstat, the note read, the backtrace, host_name and the note write/removal all run outside it. Poisoning is handled (:154).
- Under it: only try_lock / unlock and Vec push/find/retain, plus a log::warn and a handle close on a failed unlock.
- Drop: note removed before HELD is taken (a concurrent refusal still finds the listed entry, so InThisProcess), then unlock and retain in one step; nothing in it can panic.
- Failed unlock: the handle is closed under HELD and the entry removed. See nit 1.
- Windows identity, by reading: winapi_util::file::information (GetFileInformationByHandle) on the open lock handle, (volume serial, file index), index 0 treated as unknown; winapi-util is already a cfg(windows) dependency of the catalog (Cargo.toml:37) and safe_file.rs:1226 uses the same call. LockFileEx locks are per handle, so a second handle in the same process gets WouldBlock and is matched; the held handle keeps its MFT record (or FAT directory slot) allocated, so no other live file shares the id meanwhile. Not compiled or run on Windows here.

Findings: none.

Nits
1. lock.rs:347-354: when unlock fails the handle is closed and the HELD entry removed, but on Unix a child between fork and exec still holds the flock; a refusal in that window finds no entry and the note already removed, so it says "a program that can't be identified". Only on a failed LOCK_UN (practically never); acceptable.
2. lock.rs:168 and :248: where the file system gives no file index (Windows index 0, some shares) a genuine second open in this process now falls back to the note and gets InUse(None) ("can't be identified"), where the PR head matched the token. Main said "LightCraft (process N)". Matching the token only against held entries whose file is None would restore it there at the cost of the copied-note case on those file systems; either is defensible, the report could say which was chosen.
3. lock.rs:350: log::warn runs inside the critical section (only on a failed unlock).
4. The report's follow-up stands: on a hung network share try_lock/unlock now hold HELD while they wait, so another thread's open or release waits too (lock.rs:242, :348). Open() before try_lock usually hangs first, outside the mutex.

Out-of-scope follow-up
- Windows file identity from the 64-bit file index: on ReFS the id is 128-bit and the 64-bit index is not guaranteed unique (FILE_ID_INFO). Same on main in crates/catalog/src/safe_file.rs:1226 (windows_file_id). Scenario: two distinct files on one ReFS volume sharing a 64-bit index; here one held and the other refused would be called this process's. Use GetFileInformationByHandleEx(FileIdInfo) in both places.

Hygiene: no CRLF, no scratch files, no unrelated changes, no other vendor names in added prose; commit message and the report's PR body match the diff. Thread replies match what changed.

Checks (a), RUST_TEST_THREADS=2
Ran: cargo fmt --check -p lightcraft-catalog ok; cargo clippy -p lightcraft-catalog --all-targets -D warnings ok; cargo test -p lightcraft-catalog --lib tests_lock 18 passed, 1 ignored.
Revert: lock.rs and opened_folder.rs back to eec6242d8 with the new tests: a_copied_note_does_not_make_another_library_this_process_s and a_refusal_while_another_thread_takes_or_releases_the_lock_names_this_process both fail (tests_lock.rs:201, :234); restored after. Tests hold serial(), so no race at 2 threads.
Not run: Windows and macOS builds/tests, wasm check (catalog only, fixer ran it), engine and ui-egui suites, cargo xtask ci.

(b) claude/6852-r3 at fb5bac2af (one commit on upstream/main ed55d2f8d, process 38)
Read: claude/report-6852-r3 (PR text), claude/report-6852-r2-review, issue #6852.

Verdict (b): NOT CLEAN

The rule meets what it states: exact whole look wherever the whole-look render is <= 1, monotonic, slopes >= 0.5 of the slower render (proof in sdr_headroom.rs:30-33 checks out: with u = r/p, d/dA and d/dB of B + g*e^-u are >= 0 and sum to >= 1 - 1/SPREAD), hue between the renders, no shelf for brightening looks. Processes before 38 and SDR are unchanged by construction (headroom_plan returns None, sdr_headroom.rs:56; prepare_cpu's alpha cache is as before when rest is None, lib.rs:1145) and the tests confirm it. But it does not fix the issue's own scenario.

Findings
1. Major: an Exposure -1 SDR-only look still takes its stop (more) off every highlight up to the HDR peak; the PR, commit and docs say the headroom is the photo's.
   crates/pipeline/src/sdr_headroom.rs:37-40 (w = 0 while the whole-look render is <= 1).
   Scenario: the PR's own test ramp and settings (tinted ramp, hdr_on(3.0), look Exposure -1 at 100 %), scratch probe through render(), not committed. Photo's own render / V31 (whole look) / r3:
   1.03/0.467/0.467, 1.62/0.584/0.584, 2.18/0.706/0.706, 2.73/0.940/0.940, 3.01/1.099/1.138, 3.29/1.280/1.569, 3.56/1.479/2.126.
   Every pixel the photo puts between SDR white and the peak (3) renders exactly as V31, below SDR white. Exposure -0.5: identical to V31 up to photo 1.9, then 2.18->1.40 (V31 1.26), 3.01->2.62 (V31 1.97). Issue #6852's scenario ("Exposure -1, highlights above SDR white drop by a stop too") is unchanged in the displayed range; only values beyond the peak (photo 4: "stays near 4", docs) recover.
   Cause: with the whole-look render as the sole reference and the look exact up to its own SDR white, a look that darkens by k stops necessarily maps the photo's first k stops of headroom below SDR white. The two demands (look exact up to SDR white, review r2 finding 1; photo's headroom above, the issue) cannot both hold for a darkening look; r3 resolves it entirely in favour of the first without saying so. The brief's "if no rule meets them, say so with numbers" applies.
   Tests miss it: the headroom check looks only at the last pixel, 8x SDR white, far past the peak (tests_hdr.rs, "the brightest pixel"); nothing checks a darkening look between SDR white and the peak.
   Root-cause direction: a maintainer decision on which demand yields for darkening looks, then a test between SDR white and the peak. Options: (i) keep r3 and narrow the PR/docs/What's New to "brightening and contrast looks; a darkening look keeps its tones up to the peak at typical peaks", which hardly fixes #6852; (ii) let the photo's render set where the crossover ends (e.g. the result reaches the photo's level no later than where the photo's own render is a fixed number of stops above white, below the peak), accepting that a darkening look's top SDR tones are compressed into a narrower band than the look gives them; (iii) scale the look's tone gain toward 0 as the photo's render approaches SDR white, so the look acts fully only in midtones. Measure each against the r2 review's scenarios and this one.
2. Minor: docs overclaim (follows from 1). docs/whats-new.md (new entry): "The highlights above SDR white keep the brightness your own settings give them"; docs/process-versions.md V38 section and xmp-interop.md: "the headroom above SDR white is what the photo's own settings make of it"; the same sentence in the PR body and commit message. True for brightening and contrast looks, false under the peak for darkening looks.

Nits
- process-versions.md: "Under an Exposure -1 look a pixel the photo's own render puts at 4 stays near 4" picks a level above a peak-3 render's range; give the in-range numbers too.
- A brightening look keeps part of its lift above white (Exposure +1: photo 1.03 -> 1.99, 3.01 -> 3.56, V31 5.54). Stated in the report; fine, but the What's New line suggests the headroom is the photo's alone.

Out-of-scope follow-ups: none new (r2's: Effects in Look::without_tone, Rendered::from_deep cost, with_look clone).

Version numbers: process 38 with 32-37 reserved, as in r2; not checked against upstream's open PRs here (no access to that repository from this session).

Hygiene: no CRLF, no scratch files, no unrelated changes; added prose names no other vendor (the parity row's pre-existing text keeps earlier mentions).

Checks (b), RUST_TEST_THREADS=2
Ran: cargo fmt --all --check ok; cargo clippy -p lightcraft-develop -p lightcraft-pipeline -p lightcraft-gpu --all-targets -D warnings ok; lib tests: develop 103 ok, pipeline 641 ok (3 ignored); scratch probe above (removed after).
Not run: GPU equivalence tests (software or hardware), revert check of the new tests (the fixer reports they fail with r2's rule), engine and ui-egui suites, cargo xtask wasm and full ci, Windows and macOS.
