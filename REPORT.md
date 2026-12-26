Independent review, two branches (brief section review-2683-6262). Each has its own verdict.

(a) claude/2683-r3b at 385e3e884, one commit on upstream/main 2c204b43b (still main's head), "Part of #2683".
Earlier review: claude/report-2683-r2-review. PR text: claude/report-2683-r3.

Verdict: CLEAN

Round-2 finding: settled. "Held by this process" is now decided from the folder the lock was taken in
(Held.folder, OpenedFolder::same_folder, lock.rs:151-156, 168-173), not from the note, so a missing, partial
or unwritable note no longer turns this process's own lock into "another program". The Drop comment
(lock.rs:327) now says what is true. Round-2 nits: whats-new now matches the shown text; InUse(None) no
longer claims another LightCraft (lock.rs:131-137); the fixture no longer leaves a note behind. The CLI nit
(apps/lightcraft-cli/src/main.rs:152) is carried as a follow-up, with a reason that holds.

No findings.

Nits
- The in-process check inherits same_folder's leniency for a volume mounted again (opened_folder.rs:15-18,
  FolderId::is: same inode and same known creation time count as one folder on another device). Scenario:
  a library on an ext4/APFS external drive is open in this process; the drive drops and comes back (on Linux
  at /media/u/DRIVE1 while the old mount is still busy); another LightCraft process opens it there; this
  process then opens it by the new path (not same_dir, so the engine takes a lock, library.rs:1011-1020).
  The refusal says "already open in this LightCraft, which tried to open it a second time"; on main it named
  the other process from its note. Rare, wording only, no data risk. Stricter fix: compare the locked file
  itself (the held File's dev+ino against catalog.lock at the path) instead of the folder, on Unix.
- Tiny windows: between try_lock and the HELD push (lock.rs:228-236), and between the unlock and the retain
  in Drop (lock.rs:323-328), a refusal in another thread can be told the wrong holder. Microseconds; fine.

Checked and fine
- Every LockError reader: only lock.rs and tests match variants; the engine stringifies it into
  EngineError::LibraryInUse (library.rs:677, :1020), so app, CLI, MCP and launch window get the new text.
  engine tests/library.rs:557 and cli.rs:1274 still match the new texts.
- check_library's "current" test is unchanged; reopening the current library keeps its lock as before.
- Windows: folders have no identity, so the token match of r2 applies (Held::locks falls back); no change
  in behaviour there beyond r2.
- Panics: none added; HELD is poison-tolerant; folder comparison runs outside the mutex.
- Tests: HELD is a process-wide list, but entries are matched by folder and token, so parallel tests on their
  own temp dirs can't see each other's locks. The ui-egui child helper filter (tests::fixtures::lock_holder_child)
  matches the module path (lib.rs:77); the guard kills and waits on drop, also on unwind.
- Hygiene: no CRLF, no scratch files, no other vendors' names, no version numbers touched; commit message and
  PR text match the diff; whats-new entry is under Unreleased.

Out-of-scope follow-ups (as the author lists): CLI advice appended to InThisProcess (main.rs:152);
host_name() empty on macOS GUI launches (lock.rs host_name); flock over NFS on Linux doesn't refuse a second
open in one process.

Checks run (RUST_TEST_THREADS=2)
- Revert: lock.rs put back to main (InThisProcess stubbed so tests compile): second_opener_is_refused_until_the_first_lets_go,
  a_note_with_this_process_id_that_it_did_not_write_names_no_one and a_lock_without_its_note_is_still_this_process_s
  fail; the other 13 lock tests pass.
- cargo fmt --all -- --check: ok
- cargo clippy -p lightcraft-catalog -p lightcraft-engine --all-targets -- -D warnings: ok
- cargo test -p lightcraft-catalog --lib: 601 passed
- cargo test -p lightcraft-engine --lib -- library opened_folder trash: 420 passed
- cargo clippy -p lightcraft-ui-egui --lib -- -D warnings: ok
- cargo test -p lightcraft-ui-egui --lib -- library_problem launch_library switch_library: 79 passed
Not run: cargo xtask ci, the full engine and ui-egui suites, CLI integration tests, the wasm check (lock.rs is
native only), Windows and macOS, the app.


(b) claude/6262-r2 at ed4cfa9d8, one commit on upstream/main fd02a656a, for #6262.
Earlier review: claude/report-6262-review. PR text: claude/report-6262-r2.

Verdict: NOT CLEAN (one low finding; the code is right and both round-1 findings are settled)

Round-1 findings
1. Settled. The fade no longer grows; a held window from the photo's last knot (held_join, proxy.rs:841; held_span :810)
   rises at just under the render's bound, and when its line meets the pooled curve near or past the pooled
   curve's last knot the extension goes on along the pooled shoulder (held_span). The review's D750 case
   reaches the pooled curve by +2 EV.
2. Settled. The docs, whats-new and PR text now state measured figures and their range.

What the brief asked to confirm, by an independent scratch sweep (not committed): old extend_tone (main) vs
new, each followed by the render's smoothed_tone. 1,480 cases: the bundled D750/D780/D90 pooled curves, the
tests' camera_curve ending at 0.9 and at 0.3; four photo shapes (scaled, gamma 1.2, gamma 0.8, tilted); ends
0.002-0.4; ratios 0.03-3 (actual photo/pooled ratios down to about 0.009).
- Photo knots untouched: worst change of the photo's own tones against the photo smoothed alone 0.19 codes;
  none over THIN_TOLERANCE. held_join never moves knot `end` or below (only monotone(), a no-op there).
- No reversal or shelf: the smoothed curve is monotone on a 1/16 EV grid 6 EV past the end in every case; no
  flat run of half an EV or more below 0.98; no new 0.999 top plateau against main.
- Old path byte-identical: every case whose main join already kept the photo's knots returns identical knots
  (0 of 1,095 differ); 385 change. No case falls back to the photo's curve on these bounded pooled curves.

Finding (low)
1. The What's New entry is filed under the released version. docs/whats-new.md:140-144 (branch) sits under
   "## 0.24.0 (2026-12-24)" (line 128), which was already on the base; "## Unreleased" is line 3. Scenario: a
   reader of 0.24.0's notes is told this fix shipped in 0.24.0. Fix: move the entry under "## Unreleased".

Nits
- Reach past the measured range: for photos more than about 60 times darker than the pooled curve, +2 EV
  tones end further from it than on main: 17 codes (D750, end 0.1, actual ratio 0.011), 9 (camera_curve,
  end 0.04, 0.010), 6.7 (D780, end 0.04, 0.017). Within the stated range (ratio >= 0.03) the worst is under
  1 code, as the PR says. Such JPEGs are near black and usually fit no look, so this only qualifies the
  stated range.
- Cost: extend_tone runs smoothed_tone up to 18 times on a changed photo (once per look fit); the author's
  19 us average / 93 us worst is negligible.

Checked and fine
- Versions: LOOK_VERSION 41->42 and RENDER_CACHE_VERSION 105->106; upstream main (2c204b43b) still has 41 and
  105. Not checked against other open PRs.
- No panics: indices are bounded by extra <= 16 (end = 31-extra >= 15, hi <= 31); logs use ELASTICITY_BLACK
  > 0 and strictly increasing x, so no NaN or division by zero; CameraTone::new accepts x past 1.
- CPU/GPU: both take the same CameraTone; nothing renderer-specific changed. Web: shared code, unchanged API.
- Hygiene: no CRLF, no scratch files, no other vendors' names; commit message and PR text match the diff.

Out-of-scope follow-ups (as the author lists): two-sided smoothing with no pairs (camera_preview/tone.rs
limit_elasticity via colour.rs smoothed_tone); with_dro_off_tone runs after the pooled join (look_fit.rs),
so extend_tone's check doesn't see the curve the render smooths; a pooled curve steeper than the fit's bound
from a hand-edited profile (camera_profiles.rs load).

Checks run (RUST_TEST_THREADS=2)
- Revert: proxy.rs put back to main: the new test fails (0.1 0.3 0.1: 0.1338 vs 0.1125, 0.030 encoded).
- cargo fmt --all -- --check: ok
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: ok
- cargo test -p lightcraft-engine --lib: 4163 passed, 0 failed, 12 ignored
- The scratch sweep above.
Not run: cargo xtask ci, the wasm check (the author ran it; the change adds no platform code), engine
integration tests, real raw files, version numbers against open PRs.

--------------------------------------------------------------------------
Addendum: a second independent run of this lane (same brief, started before this report was pushed).
It agrees: (a) CLEAN; in (b), old-path byte-identity (0 of 1,063 differ), photo knots (at most 0.17 codes), no
reversal, no new shelf. It found one more low finding in (b), so (b) stays NOT CLEAN with two low findings:

(b) Finding 2 (low): past the pooled curve's last knot, the extension bakes in the legacy shoulder, not the one
the render uses. proxy.rs extend_tone `faded` (pooled.apply(x)), used for knots out to held_span.
CameraTone::apply past its last knot is the exponential shoulder that closes on white within about a stop. Every
current process (V5 and later: pipeline finish.rs camera_rolloff_hdr) renders a camera curve past its last knot
with apply_rolloff (the stop-based shoulder, #1632). On main the join ended at the pooled curve's last knot, so the
render's rolloff carried on from there. Now, when held_span runs past that knot, knots up to 1 EV past the meeting
point follow the legacy shoulder.
Scenario, smoothed_tone of the result against pooled.apply_rolloff, 8-bit gamma codes, between the pooled curve's
last knot and the joined curve's last knot:
- Bundled NIKON D780 pooled curve (last knot 0.231), photo ending at 0.08 at 0.03x of it: 7.9 codes brighter than
  the pooled curve at x=0.45. Main: 0.0.
- D780 at 0.05x: 6.6. D90 (last knot 0.468), photo ending at 0.15 at 0.03x: 4.7. D750 ending at 0.08: 3.4.
- At least 11 such cases on the bundled curves are 3.4-7.9 codes brighter, where main was 0. These are near-white
  tones of pushed dark photos, so they clip sooner than the camera's curve would. The PR's reach figures were
  measured against pooled.apply, which hides this.
Root-cause fix: past the pooled curve's last knot, take the extension (in `faded` and in the `meets` search)
from pooled.apply_rolloff. Or stop the knots at the pooled curve's last knot once the line has met it, and let
the render's rolloff continue. Add a test case that compares 2 EV past the end against pooled.apply_rolloff. The
docs' and PR body's "follows the pooled curve's shoulder" should then name the shoulder.
(The large shortfalls right at the pooled curve's last knot for photos 20-33x darker are the disclosed
slope-bound shortfall, not part of this finding.)

Checks in this run (RUST_TEST_THREADS=2):
- (a) on 385e3e884: fmt ok; clippy catalog and engine --all-targets ok; catalog lib 601 passed; engine lib
  "library opened_folder" 262 passed; ui-egui lib "library_problem launch_library switch_library" 79 passed.
  Revert to r2's lock.rs: the two new lock tests fail, the other 14 pass.
- (b) on ed4cfa9d8: fmt ok; clippy engine --all-targets ok; engine lib 4163 passed, 12 ignored. Revert to
  main's proxy.rs: the new test fails (0.1338 vs 0.1125). Scratch probe of 1,350 cases (not committed).
- Not run: wasm check, cargo xtask ci, integration tests, Windows and macOS, real raw files, the app.
