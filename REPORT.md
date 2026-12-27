Reviewed: 963e143585df2e6a6ab315141701ce86f8993379
Verdict: CLEAN

Scope: PR #6980 at claude/6980-d7, whole diff against merge base 47d9fef1 (12 commits), with the newest commit (963e14358: the staged record carries `rejected`, a composing row ORs it into kept, a row that sets the settings anew drops it; names_profile comment) read line by line.

Neighbour list (mine, made before reading the author's report)
- Staged offline record, rows in every order: untouched, edited with the packet profile rejected, edited and accepted, metadata only (composing), unreadable packet (edits_of_its_own false, so it composes), unreadable settings text (edited, resets).
- Edit forms: lc full settings packet, crs partial packet, settings text with and without a packet.
- Two or more composing rows after a rejected row; a rejected row as the first row (no look, no fit).
- Staged records that are not offline (repeated paths of online rows): the flag can be set, the fit does not run.
- Library photos (library_row_start, keep_develop, updateExisting), duplicates (start_from_file), virtual copies (copy_master_states): never staged in AddedRecords.
- Consumers of kept: kept_own_profile map (one entry per record, so no double count over rows), keptOwnProfile report; Reset (import_look), current settings, sidecar_read_profile, edit time; undo (one batch op); CLI, MCP, control channel, web worker (same apply_prepared).
The author's list covers all of these.

Regression pass (whole diff against main; inputs whose result differs)
1. Staged record, later row with an edit of its own: starts again from the start state (+ the import look when an earlier untouched row put it on). Main composed onto earlier rows. Intended by #6953.
2. Offline record whose packet names a camera: the look's profile is fitted to it, in Reset and in settings that still have the look's profile. Main did no fit. Intended.
3. Edited row after an untouched row whose packet profile is rejected: falls back to the fitted look, keptOwnProfile counted. Main fell back to the unfitted look. Intended.
4. Packet naming the unfitted look's own restricted profile while the camera is known: rejected. Intended (the camera rule library photos get).
5. Untouched X2, edited rejected S3, metadata S1 (the d6 review's finding): keptOwnProfile 1 again, as main. Settings and Reset on the look fitted to S1 (main: same profile).
6. Rejected row then untouched or edited row: flag dropped; the record's kept comes from the start state / the new row, as on main (main restored the start state's kept for those rows too).
7. Rejected row then composing rows: kept stays 1; main kept it through still_kept since a metadata packet never moves the profile. Same count.
8. Online staged record: kept_before_row already carries the rejection; the OR adds nothing. No difference.
9. Library photos, other merge_into readers (merge_metadata + merge_settings), merge_catalog_xmp's `before` for non-offline rows: no difference.
No unintended difference found.

Newest commit, checked
- lightroom_catalog.rs:2090 row_rejected = merged.kept_own_profile: the same value still_kept uses for this row's kept at :2084, so the flag and the count agree.
- :2101 kept |= staged_rejected runs after both fits and before settings text and keep_develop; a composing row has no settings text (edits_of_its_own is true for any text), and keep_develop is never true for a staged record (stored_edited is set only in the library branch).
- :2445 staged() drops the flag for untouched and edited rows, like `fitted`; :2213 the record stores staged || row, so two composing rows keep it.
- :2139 row_rejected |= fitted for settings text: always false today (at_text_defaults keeps the profile and the text maps none, so fit_profile returns early on own.id). Harmless, as the author says.
- Reply line: true. The REVIEW line and the PR body sentences match the code.

Tests
- a_rejected_profile_stays_counted_through_later_metadata_rows passes. I reverted three parts one at a time and it fails each time at tests.rs:5394 (keptOwnProfile): the OR at :2101 removed; staged() not dropping the flag for untouched/edited rows; the record storing only this row's flag. It asserts relations (fits, the last camera, contrast set iff edited, equal to Reset), uses its own Session per case and no shared ids: safe at RUST_TEST_THREADS=2.

Findings
None.

Nits
- tests.rs:5275 the new doc comment's first line runs past the line width the rest of the file keeps (fmt leaves comments alone).

Out-of-scope follow-ups
- Pre-existing, same on main: when a rejected row's profile would fit the camera a later metadata row names (asked S3 under X2, later row names S3), the asked profile is not recovered; main also leaves it out at the edited row. Rows of one file naming different cameras are unlikely in a real catalogue.

Outside reader's pass: no UI-thread work, no success message after partial work, no value saved by one path and used unchecked by another, no reply built from current state, no delayed cleanup, no background jobs, no fixed waits in tests.

Hygiene: no CRLF, no scratch files, no unrelated changes; new prose names no other product (only the XMP namespace URI in the fixture); commit message clean.

Checks run
- cargo fmt --check -p lightcraft-engine: ok.
- cargo clippy -p lightcraft-engine --lib --tests -- -D warnings: ok.
- RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- lightroom_catalog presets sidecar: 429 passed, 0 failed, 1 ignored.
- The three reverts above: each fails at tests.rs:5394 (code restored afterwards).
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine: ok (warnings only in files this PR does not touch).
Checks not run
- cargo xtask ci, other crates' tests, macOS/Windows.

Root cause
Done over the whole PR (12 commits), with each cause found from the code before reading the author's report or the earlier review. No code changed.
- bbd5c8202 (the issue). Cause: AddedRecords::staged put a later row back to the start state only when the row was untouched, while library_row_start also did it for a row with an edit of its own. Fix: one predicate, edits_of_its_own (lightroom_catalog.rs:2362), used by both paths. This removes the cause: the two paths can no longer drift apart.
- 5247b539, 4280429f, d8c2746 (keeping the look under an edited row, and the camera defaults with no preset). Cause: going back to the start state also removed the file import look an earlier untouched row put on, because the look existed only as a change to the photo. Fix: the look is picked once as the record is made (offline_start_look, :1139) and stored with it (Added.look), the way a library photo keeps its stored look. Cause removed. It is not picked again from metadata the rows compose.
- 43352591, c1756e6 (fit to the camera the packet names). Cause: the look is picked before any row gives the record a camera. Fix: fit the picked look, not the earlier fit, to the record's current camera (fit_offline_look, :1160), as a file import fits its default preset. Cause removed.
- 41a9ce4, 135ae54 (a row's own profile is not refitted). Cause: a metadata-only row builds on the earlier row's settings, so a refit has to know which profile came from the look. Fix: from_look, checked by profile equality (still_on, :1191). I checked every way a row can change the profile: a packet (cleared explicitly through took_profile, :2088), settings text (the crs mapping has no profile group and at_text_defaults keeps the profile), keep_develop (never set for a staged record) and profile_after_catalog_read (only sidecar_read_profile). Equality cannot give the wrong answer today. It is fragile, though: see the note below.
- acb6a127 (the maintainer's thread and the bot's architecture note). Cause: merge_into falls back to the profile the photo has when the camera rule leaves out the packet's profile, and the importer fitted that profile only after the packet was read. So the fallback was the unfitted preset profile, and from_look was cleared because the packet named a profile, even though it was rejected. Fix: split merge_into into merge_metadata and merge_settings (sidecar.rs:528/540) and run the fit between them (lightroom_catalog.rs:1773). The fallback is now the fitted profile, and took_profile = names_profile && !kept_own_profile (:1791). Cause removed at the place it starts. Other merge_into readers keep calling both halves in order, so they are unchanged.
- 963e14358. Cause: one `kept` bool carried two reasons with different lifetimes: what the look's fit kept, which a refit recomputes, and a row's rejected profile, which lasts until a row sets the settings anew. fit_offline_look overwrote both (:1180). Fix: keep the second reason separately (Added.rejected, ORed in at :2101, dropped by staged() for untouched and edited rows). This is the separation the maintainer asked for, not a patch. The flag represents the second reason; without it that reason exists nowhere.
Other paths and orders tried
- The maintainer's exact case (threads/6980.md, written on 26495095) as a scratch test: offline raw; one or two untouched rows with no camera; a global raw preset whose profile is restricted to camera A; an edited row whose packet names camera B and a profile restricted to camera C. Then the same rows plus a metadata-only row naming A. It asserts that the settings are neither A's nor C's and fit B, that Reset fits B, that the edit stays and that keptOwnProfile is reported. After the A row, the settings and Reset follow the look to A and the rejection is still reported.
  Results: at 963e14358, passes. At 26495095 (source swapped back, test kept), fails at the first assertion: "settings must not keep A's profile", keptOwnProfile 1. At acb6a127, the exact case passes and only the later-A-row count fails, which 963e14358 settles.
- Every order of untouched / rejected / accepted / metadata rows, with edits in a packet and in settings text: already covered by a_rejected_profile_stays_counted_through_later_metadata_rows. It passes, and the earlier review's reverts show it fails without each part.
- The same fault through a library photo instead of a staged record, by inspection only: an offline library photo whose stored settings hold a camera-restricted preset profile, given a catalogue row naming another camera and a rejected profile, keeps its stored profile. looked is false there, so fit_offline_look does nothing. This is main's deliberate rule (fit_profile, presets.rs:1030: an edit does not take a photo's stored profile away), and the PR does not change it for library photos. Follow-up only, see below.
Verdict on root cause: every fix removes its cause. The new state (look, picked, fitted, rejected) represents real distinctions that the composing-row rule (#6298, as on main) needs, and each item has the reason given above. Nothing here is a symptom fix, so the verdict stays CLEAN.
Note (not a finding): from_look is provenance by profile equality. It holds only because settings text maps no profile. If the crs mapping ever gains a profile group, a text row that chooses the look's own profile would be refitted by a later metadata row. That is the d5 mistake again, on the text path. A cleaner design would rebuild a metadata-only row from the start state, the picked look and the last row that set the settings, using the composed metadata. That would remove fitted, rejected and still_on. Not required now.
Follow-up: "A catalogue row naming another camera keeps an offline library photo's preset profile restricted to the old camera" (lightroom_catalog.rs merge_catalog_xmp, fit runs only for staged records; presets.rs:1030 rule). Same on main.
Thread reply
PRRT_kwDOU1ac_M7JQZDs: Fixed in acb6a127: the look is fitted to the camera the packet gives the record before its settings are read, so a rejected profile falls back to the fitted look, and a rejected request no longer counts as the row's choice. 963e14358 keeps the rejection counted through later metadata rows. A test of this exact case (no camera in the untouched row, preset for A, packet naming B and a profile for C) passes at 963e14358 and fails at 26495095.
Root-cause checks run: the scratch probe above at 963e14358 (pass), at 26495095 and at acb6a127 (fails as stated); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib -- lightroom_catalog presets sidecar with the probe added: 430 passed, 0 failed, 1 ignored. Not run: the library-photo path as a test (inspection only), fmt and clippy (no code changed by this pass), other crates, macOS/Windows.
