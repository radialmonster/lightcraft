Report 7019-d9 (pull request #7019, issue #5771)

Branch: claude/7019-d9
Head: 6387204ec95e1beeb7fcd46c1418b82f758b178c
Base: claude/7019-d8 (9cf6de4af4905eafa8c693243f8038ec3213b3ea), then upstream main merged (c4392bc12, main at
189649f6b), then the fix.
Commits:
- c4392bc12 Merge upstream main into #5771 branch (main took catalog format 36 for deletion dates: the reference moves
  to format 37, its row, guard, test numbers, docs, and a v37 fixture written by write_this_formats_fixture; main's
  v36 fixture kept as main has it).
- e58a5c459 #5771: a read keeps the settings' reference to the file's profile; no Look editor (the change).
- 6387204ec #5771: test that an imported profile's reference is written at the photo's amount. A second commit, not
  folded into the first: e58a5c459 was already pushed and force-pushing is not allowed. The half-right pass found
  that no test covered main's rule for profiles the library has (see TESTS, V4).

ROOT CAUSE
Symptoms: the maintainer's PRRT_kwDOU1ac_M7JQZKU (a UUID added to a UUID-less reference is lost on read-back) and
review d8 finding 2 (still reachable through every form of Look the editor couldn't rewrite: an entity, two Looks,
text in the struct, a failed read-back). Review d8 finding 1 (`&AMP;`) has its own cause, below.
Why chain, finding 2 and the thread:
- The UUID is lost on read: after Read Metadata from File the settings' reference has no UUID. Probe from the d8
  review, now test a_reference_with_a_new_uuid_survives_a_save_and_a_read (fails on d8 code in the "an entity" and
  "two references" forms, and in every form once the editor is gone).
- Why: resolved_develop's NotImported arm (crates/engine/src/sidecar.rs:706 before the fix) replaced the settings'
  reference with reference_of(file Look) whenever the two were not equal.
- Why could they differ for the same profile? The file's Look is another app's text, or LightCraft's from an
  earlier save; the lc:settings beside it in the same packet are what LightCraft wrote last. Two copies of one fact,
  and the reader made the file's copy win even when both named the same profile.
- The one decision: the read takes the file's Look as the truth over the settings' own reference for the same
  profile. Stop: the next "why" is the other app's choice of what to write, outside this code.
Fix at that place (sidecar.rs:706): a file Look that names the profile the settings' reference names
(profile_refs::same_profile: by UUID when both have one, else name and group) never replaces it; only another
profile's Look does. The amount stays the settings', as main does for any profile this library doesn't have.
Other symptoms of the same cause, now gone with it:
- the uneditable forms (entity, two Looks, text in the struct, read-back mismatch) losing the UUID (d8 finding 2);
- d8 nit 4: a UUID only the file has moved the photo from lut:~<name> to lut:~<uuid> on read (id and preview key
  changed, nothing rendered changed); now the settings keep their id;
- d8 follow-up 3 (file Look that can't be edited gives the settings the file's reference): fixed by the same line.
Earlier rounds: d5 look_kept, d6 hand scanner plus amount edit, d7 canonical rewrite with members in the settings, d8
quick-xml editor. They had one thing in common: each changed the WRITER so the file's Look would agree with the
settings, because the READER let the file's Look win. That made the writer chase every form another app can write.
With the reader fixed, the writer doesn't need to make the file agree, so the editor goes:
crates/engine/src/sidecar/look_edit.rs (415 lines with its tests), look_written, and quick-xml as a direct engine
dependency (Cargo.toml, crates/engine/Cargo.toml, Cargo.lock back to main's). The save follows main's rules again,
with one addition. A Look naming the same profile this library doesn't have stays as the file has it, with all its
members (look_reference_replaced, sidecar.rs:1488: fresh Look resolves NotImported and same_profile). A resolved
profile's Look is written as main writes it. A Look naming another profile is replaced when the settings carry a
reference. Fresh sidecars, exports, conversions, virtual copies, sync, paste, Auto Sync and presets keep writing the
four values.
What the other app then sees in a kept Look: the old amount, and no UUID if the file had none (as on main, where a
save kept such a Look too). Documented in docs/xmp-interop.md.
Simpler design check: this removes a mechanism and adds no state; the save condition is one line in the existing
rule and the read condition replaces an equality test.
Nothing the issue or a maintainer thread asks for is lost by dropping the editor. The issue asks for the packets
that had no Look (fresh sidecar, exports, conversions, virtual copies), which still write the four values. The
thread asks that the UUID survive a save and a read, which it now does in every form (test above).
Finding 1 (d8 review): `&AMP;` in the UUID. Why: Fields::of escaped each field, then upper-cased the UUID
(look_edit.rs:31). Why there: the escape was inside a shared text helper, and the upper-casing was added after it.
The decision was the order of the steps. Fix: one writer (with_look, sidecar.rs:1350) makes the text plain,
upper-cases the UUID, then escapes, with one helper (xml_text) applied last to name, group and UUID. Every writer
(fresh sidecar, export, conversion, virtual copy, sync, paste, Auto Sync, presets, a save over another profile's
reference) goes through with_look, so there is no other place with the same mistake. Main's with_look had the right
order, so this restores it.
Nit 4, decided once: same_profile matches by name and group when only one side has a UUID. On read the settings'
reference is kept (no id flip). On save the file's Look stays as it is. Stated in same_profile's doc and
xmp-interop.md, and tested ("a UUID added" in a_read_keeps_the_settings_reference_unless_the_file_names_another_profile).
Other d8 nits: the default-namespace test and the merge_xmp scanner idea went away with look_edit.rs.

NEIGHBOUR LIST
- resolved_develop NotImported (every reader: import, Read Metadata from File, Synchronize Folder, embedded XMP in
  DNG, all through merge_develop): changed.
- resolved_develop Imported/BuiltIn/OtherAppBuiltIn arms: not affected (untouched; main's rules).
- look_reference_replaced / sidecar_contents (save over: save_sidecar, auto save, metadata writes): changed, one
  condition. Differs from main only when the fresh packet has a NotImported Look, which main never wrote.
- with_look (fresh sidecar, export original/DNG and convert via export/prepare.rs, virtual copy, sync, paste, Auto
  Sync, presets via sidecar_packet_of): changed (order of escape). For a resolved profile only control characters in
  its name/group now come out as spaces, as in d8.
- profile_refs: sidecar_look (now builds from look_of), look_of (new, the inverse of reference_of), same_profile
  (doc only), resolve, reference_of: not affected.
- Settings, presets, Auto Sync delta, catalog (format 37): not touched by the fix commit; merge commit renumbers 36
  to 37.
- Undo/redo, library switch: no new state. Web: same engine code; wasm check below.
- Failure part way: no new failure path; the save is still atomic and a merge failure still keeps the file.
- Files written by earlier rounds (d8 child-element Looks): read like any Look; never shipped.
- CLI, control channel, MCP: develop.merge and saves go through the same functions.

TESTS (engine, crates/engine/src/tests/look_profiles.rs)
New or rewritten:
- a_reference_with_a_new_uuid_survives_a_save_and_a_read: the maintainer's case and the d8 probe 2 in six forms
  (as written, document type, entity, nested Look, typed amount, two Looks), amount 60, three save/read rounds:
  reference with UUID, id and amount kept, same hash64.
- a_read_keeps_the_settings_reference_unless_the_file_names_another_profile: both orders. LightCraft saved last: the
  same settings. The other app saved last: another amount -> settings unchanged (amount 60 as on main); a UUID
  added -> unchanged; another profile -> B.
- a_save_over_keeps_the_files_reference_to_the_same_profile (was a_save_over_keeps_every_member_of_the_files_look):
  six forms, Look text unchanged on save, read back the same settings and hash, three rounds; the other writers
  write the four values and no members.
- markup_characters_in_a_reference_are_written_as_text_by_every_writer: d8 probe 1 with & < > " in name, group and
  UUID. Save over another profile's Look, save over our own, fresh sidecar twice, export original, virtual copy,
  synced photo. Each: a strict escape check (only predefined or numeric entities, no < in a quoted value), the file
  holds crs:UUID="AA&amp;&lt;&gt;&quot;BB", reads back the same reference and id; the settings unchanged after
  each read.
- a_save_writes_no_character_xml_forbids (was a_save_over_writes_...): file member &#1; kept byte for byte; a JSON
  reference with control characters gives a fresh sidecar with none.
- a_save_writes_an_imported_profiles_reference_at_the_photos_amount: a resolved profile's Look is written as main
  writes it (amount follows).
- a_save_over_a_sidecar_replaces_another_unresolved_reference: the kept Look keeps its own amount now.
Removed: a_save_keeping_an_imported_profile_keeps_the_files_reference_whole (d6 rule, contrary to main's rule the
brief keeps), a_reference_that_cant_be_edited_stays_as_it_is (folded into the six forms), look_edit unit tests.
Revert and half-right runs (look_profiles + sidecar filters, 333 tests):
- V1, reader reverted to equal references (the d8 reader): fails a_reference_with_a_new_uuid...,
  a_read_keeps_the_settings_reference...
- V2, keep the settings' reference only when the file has no UUID they lack: fails a_read_keeps... ("a UUID added").
- V3, save replaces a same-profile Look (main's rule for a known profile, applied here too): fails 4 (keeps-the-files-
  reference, replaces-another, no-character-xml-forbids, read-keeps).
- V4, save keeps any same-profile Look, a resolved one too: passed everything at first. Added
  a_save_writes_an_imported_profiles_reference_at_the_photos_amount, which fails under V4 (amount 80 instead of 50).
- V5, escape then upper-case (d8 order): fails markup_characters...
- V6, escape without <: fails markup_characters...
- V7, escape without ": fails markup_characters...

CHECKS (RUST_TEST_THREADS=2, debug)
Run:
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib (at the merge commit): 627 passed (5 ignored), 108
  passed.
- cargo test -p lightcraft-engine --lib -- look_profiles profile_refs sidecar auto_sync preset export convert, at the
  head: 848 passed, 1 ignored.
- cargo fmt --check (engine, develop, catalog): clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: clean
  (engine again after the last commit: clean).
- cargo xtask wasm: builds (wasm32 target installed for it); warnings only in files this change doesn't touch.
- Variants V1 to V7 above.
Not run: full engine, ui-egui, mcp and cli suites; integration tests; cargo xtask ci --quick; xtask parity and
layers; the engine at the merge commit alone (only catalog and develop were built there); Windows and macOS.

LINE COUNT (non-test code: crates outside test files and fixtures, plus Cargo.toml)
- Before (d8 against its base 03aa29a7b): +778 -56 (look_edit.rs counted with its inline tests).
- After (d9 against upstream main 189649f6b): +360 -51.

REGRESSION PASS (whole diff against main; inputs whose result differs)
- Read of a sidecar with lc:settings naming an imported profile id this library lacks, beside a Look: main gave the
  placeholder id only; now the settings also keep name, group, UUID. Intended.
- Read where lc:settings already keep a reference: same profile in the file -> settings as they were (main never had
  such settings); another profile -> the file's. Intended.
- Fresh sidecar, export original/DNG, convert, virtual copy, sync, paste, Auto Sync, presets of such settings: a Look
  with the four values (main: none). Intended; & < > " now written correctly.
- Save of settings with a reference over a file naming the same profile this library lacks: the file's Look kept
  (the other app sees its old amount and fields), as main kept it. Over a file naming another profile: replaced
  whole (main kept it). Intended (earlier maintainer round).
- Save of a resolved imported profile: as main (replaced with the four fields). Only control characters in its
  name or group now come out as spaces (main wrote them raw, which strict readers refuse).
- Settings, presets, Auto Sync, catalog format 37: as in earlier rounds, unchanged by this round except the number.
- Ordinary cases near the new rule: a file Look differing only in case or spacing of name/group counts as the same
  profile (norm, as resolve does); a group present on one side only makes it another profile; a UUID on one side
  only does not.
Outside reader's pass: no UI-thread work added (one fewer parse per save than d8); no background job, wait, retry
or frame count; no success message after partial work (the kept Look is deliberate and documented); nothing saved
by one path and used unchecked by another: the settings' reference is the single owner of name, group, UUID and
amount for a profile this library lacks, and the file's Look is never written back into it while it names the same
profile.

THREADS
PRRT_kwDOU1ac_M7JQZKR: Main has since taken format 36 for deletion dates, so the profile reference now takes catalog format 37, with its own row, guards, fixture and docs; #6885 and #5582 take the next free numbers.
PRRT_kwDOU1ac_M7JQZKU: Fixed where the UUID was lost, in the read: a file's reference that names the same profile as the reference in the photo's own settings no longer replaces it, so a UUID the photo gained survives a save and a read whatever form the file's reference takes (test a_reference_with_a_new_uuid_survives_a_save_and_a_read); the file's reference itself is left as it was, as main does.
REVIEW: The in-place editor of the file's reference and its XML dependency are gone; a UUID with & < > or " is now upper-cased before it is escaped, so every file written reads back the same and strict readers accept it.

FOLLOW-UPS
1. A legacy placeholder id (no reference) saved over a sidecar naming another profile keeps that Look, and a read
   moves the photo (sidecar.rs profile_reference_known / look_reference_replaced; same on main).
2. A photo's or preset's kept reference is not resolved when the profile is imported later (profile_refs refresh
   and apply resolve only profile.look); reading the sidecar again does it.
3. A Look's Parameters can name tables kept as top-level crs:Table_<hash> properties; fresh packets don't carry
   them.
4. A kept Look shows another app the old amount and no newly gained UUID (documented). Updating its fields would
   need a struct-level edit in craft-metadata's merge, not a separate editor here.

PR BODY DRAFT
Title: Keep a profile this library doesn't have named in every file written

Fixes #5771

What changes
A photo whose sidecar holds LightCraft settings and names an imported profile this library doesn't have (its
crs:Look finds no profile here) now keeps that profile's name, group and UUID with its develop settings. Every file
written from the settings names the profile again at the photo's amount: a fresh sidecar, an exported original or
DNG, a converted copy, and the virtual copies, synced, auto-synced and pasted photos and presets the settings were
carried to, also over a sidecar naming another profile. Before, only a save over the first sidecar kept the
reference; every other file dropped it, and the photo rendered without a profile with nothing left to say which one
it was.

How
- Settings: Profile keeps an optional reference (name, group, UUID) beside the placeholder id it gives (lut:~ plus
  the UUID, else the name). It counts only beside that id: another profile chosen since leaves it standing for
  nothing, so it is not compared, hashed, saved or written. Control characters read from JSON become spaces, so a
  file written with it reads back the same.
- Reading a sidecar: when the photo's settings in it already keep a reference, a crs:Look that names the same profile
  (by UUID when both have one, else by name and group) leaves them as they are, whichever app saved last; only a
  crs:Look naming another profile replaces the reference. The amount is the settings', as before for such profiles.
- Saving over a sidecar whose crs:Look names that same profile keeps the file's crs:Look as it is, with what else it
  says of the profile (its parameters, its copyright). Another app then sees that reference at the amount it had, as
  before this change. A crs:Look naming another profile is replaced. A profile this library has is written as
  before.
- Writing: name, group and UUID are made plain, the UUID upper-cased, and then escaped, so markup characters in them
  stay text.
- Carrying: paste, sync, Auto Sync, develop.merge and presets take a reference whole with the profile it names,
  never a mix of two; Auto Sync sends an active photo's missing reference as null.
- Library: catalog format 37 keeps the reference (34 to 36 are taken on main). An older library holding one opens
  only once upgraded. Other open changes that need a catalog format take the next free number.
- Choosing another profile drops the reference. Importing the profile and reading the sidecar again puts the photo
  on it.

Not in this change
- A sidecar that names a profile but holds no LightCraft settings doesn't keep the reference yet.
- Fresh files (export, a new sidecar) name the profile without its other data; that data is in the original sidecar.
- A sidecar's own crs:Look for the same profile isn't brought up to date (amount, a newly known UUID); LightCraft
  reads those from its settings beside it.
- A photo's or preset's kept reference is not resolved when the profile is imported later; read the sidecar again.

Tests
Develop: references carried whole (paste, sync, presets at every amount), a stale reference never compared or
written. Catalog: format 37 guards, the v37 fixture, stated defaults. Engine: every writer names the reference, also
with & < > " in its fields (a strict reader accepts the file, and it reads back the same); a reference that gains a
UUID keeps it through saves and reads in six forms of the file's crs:Look; a read keeps the settings' reference
whichever app saved last unless the file names another profile; a save over keeps the file's crs:Look of the same
profile as it is; a profile this library has is written at the photo's amount; no character XML forbids is written;
Auto Sync carries and removes references whole.

Checks run: develop and catalog lib tests; engine lib tests for look profiles, sidecars, presets, Auto Sync, export
and convert; fmt; clippy -D warnings; the wasm check. Not run: the full engine, ui-egui, mcp and cli suites, Windows
and macOS.
