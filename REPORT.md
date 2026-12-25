# Follow-up sweep of review notes on 25 lightcraft PRs (author radialmonster)

Main checked: storytold/lightcraft main at 376b661762951def5a56f2d4f2ea14822c83e4d0 (all file:line below are on that sha unless a PR head is named).
Open PR heads checked: 5593 at 8cee03cb, 5582 at f05b451d, 5558 at 81667600, 5563 at 7435624f, 5439 at ab9a8f00, 1425 at 3b868871.
Input: followup-input.json (notes since 2026-12-13). Bot boilerplate (HTML comments, summaries, walkthroughs, rate-limit notices, items marked addressed) was stripped; every remaining note was read.

Checks: code was verified by reading main and the PR heads (grep and sed); nothing was built and no tests were run. Duplicate search used the public GitHub search API (it answered). GitHub REST for single issues was not reachable from this session, so issue states come from search results.

## Remaining items

### 1. Fresh sidecars, exports and conversions drop an unresolved imported-profile reference
- PRs 5621 and 5619, raised by coderabbitai.
- Problem: a photo whose profile reference could not be resolved gets a reserved `lut:~...` id. `sidecar_look` returns None for it, so a new sidecar, an Original/DNG export and a conversion packet write the settings with no `crs:Look`. The portable reference is lost.
- Where: crates/engine/src/profile_refs.rs:43-45; crates/engine/src/export/prepare.rs:365-368; crates/engine/src/cmd/convert.rs:339 -> crates/engine/src/sidecar.rs:1899.
- Scenario: read a sidecar that names a profile this library has not imported, then export Original to another folder. Import the matching profile on the other machine and read the exported XMP: the photo still has no profile.
- Proposal: keep the unresolved reference on the photo when it is read, and have `sidecar_look` emit it for `lut:~` ids.
- Search words: unresolved profile reference export sidecar crs:Look
- Existing issue: #5771 (open), "Fresh sidecars and exports drop an unresolved imported-profile reference". No new issue needed.

### 2. A foreign crs:Look survives the first save after a profile change on older photos
- PR 5619, raised by coderabbitai.
- Problem: with no recorded sidecar read (`sidecar_read_profile` None), `look_reference_replaced` returns false, so the other app's `crs:Look` is kept after a deliberate profile change.
- Where: crates/engine/src/sidecar.rs:1211.
- Scenario: a photo catalogued before the read was recorded; change its profile and save; the sidecar still names the old foreign profile.
- Proposal: record the read profile when another app's sidecar is first seen, and backfill older photos with their current profile.
- Search words: crs:Look first save profile change stale
- Existing issue: #6079 (open). No new issue needed.

### 3. Catalogue import: later row of an online original the import adds keeps the earlier row's state
- PR 6248, raised by coderabbitai (agreed out of scope by the author).
- Problem: `AddedRecords::staged` returns None once the file step has added the record, so an untouched later row layers on the earlier row instead of resetting.
- Where: crates/engine/src/lightroom_catalog.rs:2126.
- Scenario: two catalogue rows for one online original not yet in the library, the later one untouched: the record keeps the first row's edits.
- Proposal: record a start state for records the file step adds and let `staged` restore it for an untouched later row.
- Search words: catalogue import later row online original
- Existing issue: #6300 (open). No new issue needed.

### 4. Catalogue import: captions read a fractional image reference as a whole photo
- PR 6248, raised by wanikhawar (for collection membership; that part is fixed and now uses `image_of`).
- Problem: the caption rows still use `number(&r, "image")`, which truncates 2.5 to 2, so a damaged or odd catalogue row can put a caption on the wrong photo.
- Where: crates/engine/src/lightroom_catalog.rs:700 (`image_of` is at :78).
- Scenario: a caption row with image 2.5 in a catalogue that also has photo 2: photo 2 gets the caption.
- Proposal: use `image_of(&r)` in the caption filter and skip rows it rejects, as collection membership does.
- Search words: catalogue import caption image reference fractional
- Existing issue: none found.

### 5. Kept-own-profile count lost when a nested edit commits and then fails
- PR 5621, raised by coderabbitai.
- Problem: in `run_command`, inner kept-profile photo ids are merged only when the inner result is Ok. A partly applied commit (`CatalogError::PartlyApplied`) or a commit followed by an error leaves edits in the catalogue but drops their kept-profile report.
- Where: crates/engine/src/lib.rs:1240-1244.
- Scenario: a command that carries a profile to a mixed-camera selection hits a journal write error after committing some photos; the outer command handles the error; the result omits `keptOwnProfile` for photos whose profile was in fact kept.
- Proposal: merge the inner ids when the journal sequence moved (or the error is PartlyApplied), not only on Ok.
- Search words: keptOwnProfile partly applied nested command
- Existing issue: none found.

### 6. Subject detection reuses an encoding made with the old profile after a profile reimport
- PR 5621, raised by coderabbitai (outside the diff).
- Problem: the segmentation cache key mixes the settings hash, photo id and content key, but not the imported profile's fingerprint. Reimporting a profile keeps its id, so the key does not change.
- Where: crates/engine/src/segment.rs:548-566.
- Scenario: run Find Subject, reimport the active profile with a different colour table, run it again: the old encoding is used.
- Proposal: mix `media.camera_profile_salt(p, &d.profile.id)` (the imported profile's fingerprint) into the key.
- Search words: subject detection cache key profile fingerprint reimport
- Existing issue: none found.

### 7. A reimported profile's copy is replaced before its settings are saved
- PRs 5619 and 5621, raised by coderabbitai.
- Problem: `write_copy` replaces the saved copy, and `save_prefs` runs afterwards. If the save fails, the profile reopens with old settings and the new table. (The other half of the note, a per-file save aborting the batch, is fixed.)
- Where: crates/engine/src/look_profiles.rs:668 and :718.
- Scenario: reimport a profile with a new table on a disk that refuses the preferences write, then quit.
- Proposal: write the new copy under a new name and delete the old one only after the save succeeds.
- Search words: profile import preferences save copy
- Existing issue: #5769 (open). No new issue needed.

### 8. One damaged entry makes a whole profile/preset ZIP fail
- PR 5619, raised by coderabbitai.
- Problem: `read_zip_spending` returns Err for a single bad entry (bad header, truncation, inflate error), so every readable member is lost. The failure is reported, but only as the whole archive.
- Where: crates/engine/src/preset_import.rs:80-116.
- Scenario: a pack of 40 profiles where one entry is truncated: nothing imports.
- Proposal: return per-entry errors beside the readable entries; fail the archive only for a bad central directory or the size budget.
- Search words: zip entry damaged import profiles presets
- Existing issue: none found.

### 9. Profile and preset import don't say a folder couldn't be fully read
- PR 5619, raised by coderabbitai.
- Problem: only `.files` of the folder walk is used; the truncated, unreadable and skipped flags are dropped.
- Where: crates/engine/src/look_profiles.rs:218; crates/engine/src/presets.rs:245-246 (flags in crates/engine/src/walk.rs:37-53).
- Search words: folder scan unreadable preset import
- Existing issue: #5763 (open). No new issue needed.

### 10. Import Presets loses its Look and preset rows when the mask-effect save fails
- PR 5619, raised by coderabbitai.
- Problem: `mef::add_found(...)?` can fail on its preferences save after the Looks and presets are already committed and saved; the `?` drops the whole result.
- Where: crates/engine/src/cmd/preset_files.rs:113 (save at crates/engine/src/cmd/mask_effect_files.rs:436).
- Scenario: import a folder with a profile and a local effect while the preferences file is read-only: the command reports an error, yet the profile was installed.
- Proposal: report the mask-effect failure as a failed row (or an error field) next to the committed rows.
- Search words: preset import mask effect save error rows
- Existing issue: none found.

### 11. Profile copies follow a Profiles folder that is a link (security-sensitive)
- PR 5619, raised by coderabbitai.
- Problem: `ready_profiles_dir` only runs `create_dir_all`; `write_atomic` guards the file name, not the parent, so a link or junction named Profiles is followed.
- Where: crates/engine/src/cmd/lut_profiles.rs:402-405 and :412-417.
- Proposal: refuse a Profiles directory that is a link or reparse point, or whose canonical path is outside the library.
- Search words: Profiles folder symlink junction library
- Existing issue: related closed #2122 (planted links in library files). Because this is a write-outside-the-library concern, report it through the repository's private security advisory, not a public issue; no public draft is given below.

### 12. A clippy lint is silenced in profile import
- PR 5621, raised by autocraft-bot.
- Where: crates/engine/src/look_profiles.rs:389 `#[allow(clippy::type_complexity)]` on `last_of_each`.
- Proposal: add type aliases for the two tuple types and drop the attribute.
- Search words: clippy allow type_complexity last_of_each
- Existing issue: none found.

### 13. Colour-table decoder belongs in craft-libs
- PR 5621, raised by autocraft-bot.
- Where: crates/pipeline/src/color_table/decode.rs:20 and :106.
- Existing issue: #6207 (open). No new issue needed.

### 14. HDR Clip colour tables see the colour after it is mapped into the output gamut
- PR 5621, raised by coderabbitai. The projected-bound clamp is fixed; the gamut map before the lookup remains.
- Where: crates/pipeline/src/finish.rs:1006 (map) before :1050 (`lut_hdr`); crates/gpu/src/wgsl/finish.wgsl:1380 before the table block near :1422.
- Existing issue: #6077 (open). No new issue needed.

### 15. HDR Extend colour tables add the excess in the output encoding
- PR 5621, raised by coderabbitai.
- Where: crates/pipeline/src/color_table.rs:368; crates/pipeline/src/finish.rs:1078-1093.
- Existing issue: #6078 (open). No new issue needed.

### 16. An SDR-only profile's tone settings still change HDR headroom
- PR 5619, raised by coderabbitai.
- Problem: every profile setting (exposure included) is added straight into the settings; only the vignette has SDR-only headroom handling.
- Where: crates/pipeline/src/profiles.rs:176-180; vignette-only handling at crates/pipeline/src/finish.rs:494-496.
- Scenario: an SDR-only profile with exposure -1 on an HDR render scales the whole scene, so highlights above SDR white drop by a stop.
- Proposal: in HDR, apply an SDR-only profile's tone deltas up to SDR white and carry the excess over unchanged, as the vignette's headroom split does.
- Search words: SDR-only profile HDR headroom exposure
- Existing issue: none found.

### 17. Auto Tone and Auto B&W measure without the imported profile
- PR 5619, raised by coderabbitai (outside the diff).
- Problem: `measure()` uses `s.effective()` (section switches only), not `profiles::effective(s, info)`, so the profile's tone and curves are not in what Auto measures.
- Where: crates/pipeline/src/auto.rs:63.
- Scenario: a profile that lifts exposure by one stop; Auto Tone sets the same values as without it, so the result is a stop too bright.
- Proposal: resolve with `profiles::effective(&s, info)` before measuring.
- Search words: Auto tone imported profile measure
- Existing issue: none found.

### 18. Shader-structure test fails on harmless re-indentation
- PR 6283, raised by wanikhawar (non-blocking).
- Where: crates/gpu/src/ctx.rs:1468-1479 (exact multi-line `contains`/`replace` on the real shader).
- Proposal: run the check on small WGSL fixtures (guarded, unguarded, HDR-only), or normalise whitespace before matching.
- Search words: shader test lut_hold indentation fixtures
- Existing issue: none found.

### 19. Banded GPU export leaves a staged upload behind when the second upload fails
- PR 5568, raised by coderabbitai.
- Where: crates/gpu/src/render.rs:1454-1455 (`write_band(... lin ...)?` then `write_band(... log_l ...)?`, both through `queue.write_buffer_with`).
- Scenario: the RGB band upload succeeds and the log-luminance one fails; the render falls back to the CPU but the first upload stays queued until a later submit.
- Proposal: stage each band in buffers owned by the band's command encoder so an early return drops them together.
- Search words: GPU band upload staging failure
- Existing issue: none found.

### 20. Red-eye detection can take near-black pixels with negative green and blue
- PR 2598, raised by wanikhawar (follow-up).
- Problem: signed raw shadows allow negative G and B; the redness ratio then gets a tiny denominator and scores near-black pixels as fully red.
- Where: crates/pipeline/src/redeye.rs:127-128 and :181.
- Scenario: R=0.002, G=-0.001, B=-0.0005 scores about 5 (gated only by R > 0.001).
- Proposal: clamp G and B at 0 for the test and gate on a luminance floor.
- Search words: red eye negative shadows near black
- Existing issue: none found.

### 21. Case-only rename on a case-insensitive Linux volume: the stranded temporary file is only named in an error string
- PR 5576, raised by coderabbitai.
- Where: crates/engine/src/rename/fs.rs:746-751.
- Scenario: both renames after the temporary step fail; the file sits under a temporary name the catalogue doesn't know, and undo or repair cannot find it.
- Proposal: return a typed error carrying the temporary path and record it as a correction or pending repair, as sidecars already are.
- Search words: case-only rename temporary name recovery
- Existing issue: none found.

### 22. Case-only rename refuses when the folder can't be listed (non-unix or hard-linked files)
- PR 5576, raised by autocraft-bot and coderabbitai. Fixed on unix for single-link files; still present elsewhere.
- Where: crates/engine/src/rename/fs.rs:679-697 (`both_listed` returns true, i.e. refuse, when listing fails); fs.rs:127.
- Scenario: on Windows, a folder the app can write but not list: every case-only rename fails.
- Proposal: compare file identity (volume serial + file index) instead of listing, and trust the rename when listing is impossible, as the unix path does.
- Search words: case-only rename folder cannot be listed Windows
- Existing issue: none found.

### Open PRs (still unaddressed at head; fix on the PR, not as issues)
- 5593 (wanikhawar, changes requested): `prove_match` takes the first duplicate as the copy without resolving `copy_of`, so a virtual copy of the edit TIFF can be restored or restacked. PR head 8cee03cb crates/engine/src/cmd/convert.rs:621-649. Needs the master resolved and a test.
- 5582 (wanikhawar, changes requested): on an inverted empty mask, `append_component` leaves `invert` set (guard `!self.components.is_empty()`), so Add and Intersect give 1-c. PR head f05b451d crates/develop/src/settings.rs:1549-1555. The brush-after-invert case raised by coderabbitai is addressed at head.
- 5558 (wanikhawar): head sets `RENDER_CACHE_VERSION = 101` (crates/engine/src/media/source.rs:23) but main is at 104 (main source.rs:26); it must become 105 on merge. Smaller residue: the container sniff for old smart previews is chosen by the recorded camera maker, so a CRW/ERF/MEF with another recorded maker is not checked (crates/engine/src/cmd/previews.rs, about 910-1080).
- 5563, 5439, 1425: nothing out of scope or unaddressed.

## Issue drafts (items with no existing issue)

### Draft A (item 4)
Title: Catalogue import: caption rows read a fractional image reference as a whole photo
Body: When a catalogue is imported, caption rows find their photo with a plain number read, so an image reference of 2.5 is taken as photo 2 and that photo gets the caption. Album membership already refuses such references through `image_of`; captions should use the same check and skip rows it rejects (crates/engine/src/lightroom_catalog.rs:700). Left over from the review of #6248.

### Draft B (item 5)
Title: Kept-own-profile count dropped when a nested edit commits and then fails
Body: `run_command` adds the inner command's kept-profile photos to the result only when the inner command returns Ok. If the inner command commits part of its edit and then fails (for example a partly applied journal write) and the outer command carries on, the edits stay but the result no longer says those photos kept their own profile. Merge the inner list whenever the journal moved (crates/engine/src/lib.rs:1240-1244). Left over from the review of #5621.

### Draft C (item 6)
Title: Subject detection reuses an old encoding after a profile is reimported
Body: The subject-detection cache key doesn't include the imported profile's fingerprint, and a reimport keeps the profile's id. After reimporting the active profile with a different colour table, Find Subject still works from the encoding made with the old table. Mix the profile fingerprint into the key (crates/engine/src/segment.rs:548-566). Left over from the review of #5621.

### Draft D (item 8)
Title: One damaged entry makes a whole profile or preset ZIP fail
Body: Reading a ZIP stops at the first entry it can't unpack, so a pack with one truncated or corrupt member imports nothing, and the error names only the archive. Keep the readable members, list each bad entry as its own failed row, and fail the whole archive only when its directory or size budget is bad (crates/engine/src/preset_import.rs:80-116). Left over from the review of #5619.

### Draft E (item 10)
Title: Import Presets reports an error and no rows when only the mask-effect save fails
Body: When a folder holds profiles or presets plus a local effect, the profiles and presets are installed and saved first. If saving the local effect's preferences then fails, the command returns only the error, so the user is not told what was installed. Return the committed rows with the effect failure as a failed row (crates/engine/src/cmd/preset_files.rs:113). Left over from the review of #5619.

### Draft F (item 12)
Title: Remove the clippy type_complexity allow in profile import
Body: `last_of_each` silences `clippy::type_complexity` with an allow attribute in non-test code, which the agent rules ask us not to do. Two type aliases for its tuple types remove the need (crates/engine/src/look_profiles.rs:389). Left over from the review of #5621.

### Draft G (item 16)
Title: An SDR-only profile's tone settings still reduce HDR headroom
Body: A profile marked SDR-only should leave highlights above SDR white alone in an HDR render, but only the vignette is handled that way. Its other settings, such as exposure, apply to the whole scene, so an SDR-only profile with exposure -1 darkens HDR highlights by a stop. Apply such deltas up to SDR white and carry the excess over unchanged (crates/pipeline/src/profiles.rs:176-180). Left over from the review of #5619.

### Draft H (item 17)
Title: Auto Tone and Auto B&W ignore the photo's imported profile
Body: Auto measures the photo with only the section switches applied, not the imported profile's tone and curves. With a profile that brightens the photo, Auto Tone picks the same values as without it and the result is too bright. Resolve the profile before measuring (crates/pipeline/src/auto.rs:63). Left over from the review of #5619.

### Draft I (item 18)
Title: Shader-structure test for the colour-table hold breaks on re-indentation
Body: The test that checks where the HDR clip hold runs matches and edits the real shader with exact multi-line strings, so re-indenting the shader fails it without any behaviour change. Run the check on small WGSL fixtures or normalise whitespace first (crates/gpu/src/ctx.rs:1468-1479). Left over from the review of #6283.

### Draft J (item 19)
Title: Banded GPU export leaves a queued upload behind when a band fails to stage
Body: Each band uploads its colour and log-luminance data with two separate queue writes. If the second fails, the function returns before submitting and the first upload stays queued until a later submit. Stage both in buffers owned by the band's encoder so a failure drops them together (crates/gpu/src/render.rs:1454-1455). Left over from the review of #5568.

### Draft K (item 20)
Title: Red-eye detection can pick near-black pixels in signed raw shadows
Body: With signed raw shadows, green and blue can be slightly negative. The redness ratio then divides by almost nothing and scores a near-black pixel as fully red, so a dark area can be taken as an eye. Clamp green and blue at zero for the test and require a minimum brightness (crates/pipeline/src/redeye.rs:127-128 and :181). Left over from the review of #2598.

### Draft L (item 21)
Title: A failed case-only rename can strand a file under a temporary name nobody tracks
Body: On a case-insensitive Linux volume, a case-only rename goes through a temporary name. If both later renames fail, the file stays under that temporary name and the only record of it is the error text, so undo and repair cannot find it. Return the temporary path as structured data and record it for repair (crates/engine/src/rename/fs.rs:746-751). Left over from the review of #5576.

### Draft M (item 22)
Title: Case-only rename fails in a folder that can't be listed (Windows, hard-linked files)
Body: Outside the unix single-link fast path, a case-only rename lists the folder to prove both spellings are one file, and refuses when the folder can't be listed. In a folder the app can write but not list, every case-only rename fails. Compare file identity instead, or trust the rename when listing is impossible (crates/engine/src/rename/fs.rs:679-697). Left over from the review of #5576.

## Dropped note groups
- 6283, 6259, 6258, 6256, 6250, 6249: approvals with no open point (6252's wording note is stylistic).
- 6257 unreadable count hidden behind browse warnings: fixed on main (task.rs:857-861, #6289).
- 6248 virtual copy takes the last master's state, reimport consistency, kept flag and edit timestamp on reset: fixed before merge; PR description notes are stylistic; collection `image_of`: fixed (line 1564).
- 5621/5619 linear-time grouping and bounded reasons: fixed (#6252); hover preview: fixed (#6258); browse kept-profile notice: fixed (#6257); no-op carry: fixed (#6256); thumbnail failure records: fixed (#6259); dominance check in the shader test: fixed (#6283).
- 5621/5619 sidecar `.cube` + foreign crs:Look regression, format 21 renumbering, creative-profile salt dropping the measurement memo, Paste/Sync measurement toast: fixed before merge (lib.rs:1485-1486, app.rs:499-502).
- 5619 unresolved ids reusing a free saved id: fixed (sidecar.rs:525 always uses `lut:~`); Sync comparison without Look resolution: fixed (sync.rs:827-828); repeated library rows cloning the catalogue photo: fixed (lightroom_catalog.rs:1779-1789).
- 5619 local-tone flag in Auto Sync: fixed (presets.rs:1081); preset interpolation profile: fixed (presets.rs:1005-1012); current profile write-back after a restriction change: wrong, by design (presets.rs:1041).
- 5619 Look with white balance or crop not reported: fixed (look_profiles.rs:77-82); replacement reported when the keeper failed: fixed (look_profiles.rs:704-712); mask-effect ZIP entry errors: fixed (preset_import.rs:691-699); Look type vs local fields: fixed (mask_effect_files.rs:143-147); dry-run table-only change: fixed; UI row merge: fixed (run.rs:3230-3260); camera suffix match: fixed (imported.rs:258-268); size check after lossy UTF-8: fixed; NUL.dcp Windows fixture: withdrawn by the reviewer.
- 5621 matching curves / zero-range table and keep-headroom: fixed (profiles.rs:126, imported.rs:176-192); HighlightPriority vignette style: fixed (profiles.rs:66-78); SDR-only test and Arc::ptr_eq: fixed (color_table_tests.rs:290, 341-353); stale grid thumbnails: fixed (render.rs:2169-2197); app toasts for metadata failures and Auto WB: fixed or wrong (separate toast slots).
- 5576 journal gap, move-back message, display name, temporary name length: fixed (plan.rs:321-366, fs.rs:728-731); default respell: wrong (no default exists).
- 5593 earlier copies lost on a later failure: fixed on main (convert.rs:584-605, #6116); description, toast-reason and warning-loss notes: fixed at head; stacked-copy fallback: wrong at head (stack is not accepted); copy-to-original link: tracked in #6138.
- 5582 brush after whole-mask invert and protocol doc wording: addressed at head.
- 5568 doc line and band pixel count: fixed before merge.
- 5557 process numbering and GPU re-run: done before merge.
- 5558 extension-based smart-preview version: addressed at head (container sniff).
- 2598 black_noise cache key and colour-range sample without noise reduction: fixed (pipeline lib.rs:617-618, 1278-1282).
- 5439 renumbering and all listed findings: fixed at head; 5563, 1425, 5565, 5569, 5553, 2527: no open point.
