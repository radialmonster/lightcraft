Reviewed: f4db4fc0afb699b9031768da63226f3eec9607f2
Verdict: CLEAN

review-6988-w5: one commit f4db4fc0a on 35dcce4b1 (PR #6988), against the 2026-12-29 maintainer thread PRRT_kwDOU1ac_M7J6VKH (files.rs:366: a live target moved to Recently Deleted during the editor lookup is still copied/opened).

Root cause
On resume, Edit In (still_there) and Open Original (originals) judged "gone" only by catalog.photo(id).is_none(), but a soft-deleted photo keeps its row (deleted: bool), and neither command recorded whether each target was already in Recently Deleted when asked for. The commit records (id, deleted_at_start) once in a shared PinnedPhotos::new and decides with one rule, PinnedPhotos::gone (absent now, or deleted now and not then), which both commands use; the duplicate Pinned struct is gone. That is the cause, not a caller-side special case: I tried the other routes (removed for good, trashed then restored, deleted at start then purged, named vs selection, duplicate ids) and each goes through the same rule.

Neighbour list (mine, before the author's)
- Edit In lookup path files.rs:306-326 (pin_targets -> still_there -> edit_in_with): changed.
- Open Original lookup path files.rs:610-622 (originals on resume): changed.
- Edit In / Open Original without a lookup (None / Found): originals() now calls gone() in the same frame as pinning -> always empty; same result as before.
- Engine photo.editExternal / CLI / MCP: no lookup, untouched.
- Library switch during lookup: look_up_then generation check, untouched.
- Undo of import / permanent delete meanwhile: absent -> gone, as before.
- cfg(windows/macos/wasm32): grep of PinnedPhotos, Pinned, still_there, pin_targets, originals finds only menus/files.rs; no gated callers.
Matches the author's list; nothing missing.

Regression pass (vs previous head 35dcce4b1; the lookup path isn't on main)
- Live photo trashed during the lookup: was copied/opened, now skipped (named: notMade / skipped "no such photo"; selection: left out silently; all gone: "no photo selected" or "nothing to open: no such photo"). Intended by the thread.
- Photo in Recently Deleted when asked for: goes ahead, as before. Intended.
- Deleted at start then restored meanwhile: goes ahead, as before.
- Absent at start (named bad id): not in `there`, so never "gone"; engine / None arm answers as before.
- Duplicate named ids: gone() dedups (replaces the old HashSet dedup in still_there); pin_originals still dedups.
- No-lookup paths: identical results.
No unintended difference found.

Findings
None.

Reply text check
The reply for PRRT_kwDOU1ac_M7J6VKH matches the code: live-then and trashed/removed-now is gone (no copy, not opened, refused with the existing message when none is left), and photos chosen from Recently Deleted still go ahead. The proposed PR-text sentence is accurate.

Notes
- Edge, not blocking: a photo that was in Recently Deleted when asked for, then restored and trashed again during the lookup, still goes ahead (was_deleted=true). Taken as "chosen there", which is defensible.
- The author's wording issue (notMade/skipped reasons "left the library" / "no such photo" for a photo still in Recently Deleted) is real but cosmetic; fine as a follow-up.

New issues
None beyond the author's wording item.

Checks run
- cargo +stable fmt -p lightcraft-ui-egui --check: clean.
- cargo +stable clippy -p lightcraft-ui-egui --all-targets -D warnings on rustc 1.101.0 (2026-12-22): clean.
- ui-egui lib tests filtered "an_editor_lookup open_original_takes edit_in": 11 passed.
- Reverted files.rs to 35dcce4b1: the new test fails ("Edit In named=true Live: refused, x is gone" got a copy of x).
- No CRLF in the diff; no scratch files; English only.
Not run: full ui-egui suite (OOM here), desktop app clippy (app not changed), wasm check (no shared code changed), cargo xtask ci.
