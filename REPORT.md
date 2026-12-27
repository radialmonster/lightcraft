Report 7019-d8 (pull request #7019, issue #5771)

Branch: claude/7019-d8
Head: 9cf6de4af4905eafa8c693243f8038ec3213b3ea
Base: claude/7019-d7 (e18e9c55c9851dd0d71cea163258bce2750a42cc) plus one commit; merge base with upstream main
03aa29a7b (no merge of main, as the brief says).
Commit: 9cf6de4af #5771: the settings keep name, group and UUID only; a save edits the file's Look in place

ROOT CAUSE
Symptoms: d7 review finding 1 (a member holding a character XML forbids, &#1;, written raw into every packet, so a
strict reader refuses the whole sidecar) and finding 2 (members stored in every settings value: history steps,
journal ops, presets; unbounded from JSON); the maintainer's PRRT_kwDOU1ac_M7JQZKU (a save over a UUID-less Look of
the same profile kept the file's text, so the new UUID was lost on read-back).
Why chain:
- Finding 1: canonical_member/escape re-serialized each member from parsed text (d7 look_members.rs:301, :353), and
  the text reached it from JSON (d7 settings.rs:709). Why re-serialize? Because the members were moved out of the
  file into ProfileReference.members (d7 settings.rs:693) and every writer rebuilt them (d7 sidecar.rs with_look).
- Finding 2: the same field: members inside DevelopSettings are cloned into every history step and journal op.
- Why were they moved into the settings? d7 answered the d6 review's R1 ("members lost by every writer but one") by
  making every writer carry them. The issue does not ask for that: it names name, group, UUID and amount.
- PRRT_kwDOU1ac_M7JQZKU (as in d6): the save over a same-profile Look edited only the amount (d6 look_amount.rs
  with_look_amount), treating the file's text as the truth for the other three fields.
The one decision: where the profile's members live and who may write them. d7 put them in the settings and let our
writer rebuild them; d6 left them in the file but let the save state only one of the four fields.
Fix: the members live only in the file they came from and LightCraft never writes them. The settings hold name,
group, UUID (crates/develop/src/settings.rs, ProfileReference: no members). A save over a Look naming the same
profile edits the four fields the save states in place and copies nothing (crates/engine/src/sidecar/look_edit.rs
edited(); crates/engine/src/sidecar.rs look_written, sidecar_contents). Nothing of the file's members passes
through our serializer, so finding 1's class (we write a character the file did not have) can't arise; nothing of
them is in the settings, so finding 2 can't arise.
Other symptoms of the same cause, now gone too: d7's canonical rewrite dropped comments and non x-default group
alternatives inside the Look; a read that found members changed the settings and the preview cache key with nothing
rendered changed (d7 review nit 2); the 16 KiB bound and its "kept by name only" fallback; joined() preferring the
settings' older copy of a member over the file's (d7 review nit 1).
Rounds so far (d5 look_kept, d6 hand scanner + amount edit, d7 canonical rewrite + members in settings): each changed
how the file's Look is carried across a save, adding state or a mechanism. This round removes state (members) and
keeps one rule in one place: look_written decides, look_edit::edited does the one edit, and anything it can't do for
sure leaves the file's Look alone.
Simpler design weighed: (a) never touch a same-profile Look (main's rule for an unknown profile): fails the
maintainer's case (UUID never written). (b) Replace it whole with the four fields (main's rule for a known profile):
loses the members. (c) The merge (craft-metadata merge_xmp) works on top-level properties only, so it can't keep
members and change fields of one struct; a struct-level merge would be a craft-libs change. Hence the small editor.
Item 3, a Look that can't be edited for sure: d7's rule kept (the file's Look stays as it is, at its old amount).
It still makes sense: replacing it would lose members, and our own read takes the amount from lc:settings
(resolved_develop), so only the other app sees the old amount.
Item 4: the file's bytes are left alone: a member written &#1; stays &#1; (no raw U+0001 is ever written), and the
fields we write come through ProfileReference::plain (control characters become spaces) before escaping. A file that
already held &#1; was refused by a strict reader before the save too; the merge copies the rest of the file
unchanged in the same way.

NEIGHBOUR LIST
- ProfileReference (develop): JSON in/out, PartialEq, Serialize (exhaustive destructuring from d7 kept), hash64:
  changed (no members); presets.rs extract_groups, merged, interpolate: not affected (reference goes whole as before).
- Catalog format 36, FORMATS row, guards, stated defaults: unchanged from d7's merge commit; fixture
  v36-catalog.log.jsonl back to the reference without members (the bytes and crc of a6dbb9baf, regenerated then by
  write_this_formats_fixture); docs/catalog-persistence.md names no members, unchanged.
- parse_sidecar (import, Read Metadata from File, Synchronize Folder, embedded XMP): changed, look_ref only.
- resolved_develop NotImported / reference_of: changed (no members).
- sidecar_look -> with_look writers: fresh sidecar, export original/DNG and convert (export/prepare.rs), virtual copy,
  sync, paste, Auto Sync, presets: covered, four values, no members (tests).
- save_sidecar -> sidecar_contents: changed (look_written: same profile edited in place, else main's rules). Signature
  back to main's.
- look_reference_replaced / ProfileAtSave.known / profile_reference_known: unchanged from d6/d7.
- Imported (resolved) profiles saved over their own file: covered (a_save_keeping_an_imported_profile_...).
- Undo/redo, library switch: settings cloned whole, nothing new. Web: same code, wasm check run.
- Failure part way: the edit happens in memory before merge_xmp; the write stays atomic; a merge failure still refuses
  the save and keeps the file; the backup (unreadable file) copies the disk bytes, not the edited text.
- d7-era settings JSON with "members": ignored on read (no deny_unknown_fields); d7 never shipped.

WHAT CHANGED
- develop settings.rs: ProfileReference without members (back to d6); d7's exhaustive destructuring kept.
- catalog: tests and fixture back to the merge commit's (no members).
- engine sidecar/look_edit.rs (new): reads the packet with quick-xml (namespace-resolved, byte positions), finds the
  one top-level crs:Look, its struct (rdf:parseType="Resource" or its one rdf:Description), removes the stated fields
  (attributes or child elements), writes them as child elements with the prefixes in scope (declared when none),
  then reads the result back: the fields as stated and every other crs:Look/ property as the file had it, else None.
  Fields (shared with with_look): name/group/UUID through plain() and escaped.
- engine sidecar.rs: look_members.rs removed; parse_sidecar adds no members; with_look uses Fields; look_written +
  three lines in sidecar_contents. profile_refs.rs: no members, joined() removed.
- Cargo: quick-xml stays a direct engine dependency (already in the lock through craft-metadata; MIT): the editor
  needs a namespace-aware reader with positions; d6's hand scanner for the same job was 372 lines.
- Docs: xmp-interop.md (save over: edited in place; the sentence that the profile's other data is only in the sidecar
  it came from), whats-new.md.
Line count, non-test code (crates + Cargo.toml) against main 03aa29a7b: d7 +734 -55; d8 +581 -56 (look_edit.rs 299
lines of it, with docs). d6 was +566 -42.

TESTS (RUST_TEST_THREADS=2)
Engine tests/look_profiles.rs:
- a_save_over_a_reference_without_uuid_writes_the_new_uuid (the maintainer's case): members kept, UUID written, read
  back with the UUID and its id.
- a_save_over_keeps_every_member_of_the_files_look (renamed from d7's every-writer test): four forms (as written, a
  bare document type, a nested Look, a typed Amount) saved over at 60: members kept, no Look added; read back: the
  same settings and the same hash64 (preview key); fresh sidecar, exported original, virtual copy, synced photo carry
  the four values and no members.
- a_save_over_writes_no_character_xml_forbids: file member a&#1;b&#xFFFE;c and a JSON reference with control
  characters: no forbidden character in the saved file, the member's bytes as they were, fields as plain.
- a_reference_that_cant_be_edited_stays_as_it_is: an internal-subset entity in the Look, two Looks: the Look's text
  unchanged.
- an_unresolved_profile_reference_is_written_everywhere_and_found_when_imported (earlier round): fresh sidecar,
  export, virtual copy, sync and preset carry name, group, UUID, amount.
- a_save_keeping_an_imported_profile_... and a_save_over_a_sidecar_replaces_another_unresolved_reference adjusted only
  where they read the old attribute form.
Unit tests sidecar/look_edit.rs: every struct form (attributes, elements with typed Amount, parseType Resource,
another prefix) gives each field once and the members byte for byte; a field not stated stays the file's; no Look,
two, attribute form, an entity, text in the struct -> None.
Removed with d7's design: a_reference_past_the_members_bound_..., look_members.rs unit tests.
Revert and half-right runs:
- A, no edit (main's replace): 6 tests fail (cant-be-edited, keeping-imported, uuid, replaces-another, keeps-every-
  member, no-forbidden-character).
- B, UUID not brought up to date (amount-only, d6's rule): every_struct_form, uuid, no-forbidden-character fail.
- D, no entity check: what_cant_be_edited_for_sure_is_none and a_reference_that_cant_be_edited_stays_as_it_is fail.
- E, stated field elements left in (attributes only removed): passed everything at first; every_struct_form now
  counts each field once and fails on it.
- Not tried as a failing case: Fields::of without plain(); JSON input is already plain at From<ProfileReferenceJson>,
  so only a resolved profile's library name reaches it (with_look/main wrote that raw before).

CHECKS
Run:
- cargo test -p lightcraft-develop -p lightcraft-catalog --lib: 108 and 622 passed (5 ignored).
- cargo test -p lightcraft-engine --lib -- look_profiles look_edit profile_refs sidecar auto_sync presets export
  convert: 740 passed, 1 ignored.
- cargo fmt --check (engine, develop, catalog): clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo xtask wasm: builds (wasm32 target installed here this time); warnings only in files this change doesn't touch.
- cargo xtask layers: OK, 35 crates.
- Revert/half-right runs above.
Not run: full engine, ui-egui, mcp, cli suites; integration tests; cargo xtask ci --quick; cargo xtask parity;
Windows/macOS.

REGRESSION PASS (whole diff vs main; inputs whose result differs)
- Read of a sidecar naming a profile this library lacks: main gave id lut:~... only; now also a reference (name,
  group, UUID). Intended.
- Fresh sidecar, export, conversion, virtual copy, sync, paste, Auto Sync, preset of such settings: now a Look with the
  four values (main: none). Intended (item 2); no members.
- Save of settings with a reference over a file naming another profile: main kept the file's Look (known=false); now
  replaced whole. Intended.
- Save over a file whose Look names the photo's profile (resolved imported, or unresolved with a reference): main
  replaced it with the four fields (members lost); now edited in place, members byte for byte. Form change: the four
  fields are written as child elements; the struct's start tag is rebuilt (attribute order kept, spacing normalized,
  single quotes become double) when it held a stated field. Intended (item 3).
- Same, Look not editable for sure (entity, two Looks, attribute form, text in the struct, an empty Look without
  parseType): main replaced it; now kept at its old amount. Intended (d7's rule).
- with_look: a resolved profile's name/group with a control character is now written as a space (main wrote it raw,
  which made the file unreadable to a strict reader). Intended-adjacent; same rule as plain().
- Settings, catalog, presets: no members anywhere; settings without a reference unchanged; legacy placeholder ids
  unchanged (file Look kept).
Outside reader's pass: the save path does a few more in-memory parses (fresh, old, read-back), off the UI thread as
before; no folder probe, job, wait or frame count added. A save that keeps an uneditable Look reports success: the
file was saved, the Look deliberately left (documented). Nothing saved by one path is used unchecked by another
(members no longer exist outside the file).

THREADS
PRRT_kwDOU1ac_M7JQZKR: Unchanged from the last round: the reference takes catalog format 36 (row, guards, fixture, stated defaults); #6885 and #5582 take the next numbers.
PRRT_kwDOU1ac_M7JQZKU: Fixed at the cause: a save over a sidecar naming the same profile now edits the file's reference in place, bringing name, group, UUID and amount up to date and leaving every other member as it is; a UUID-less file gains the UUID and keeps it on read-back (test a_save_over_a_reference_without_uuid_writes_the_new_uuid).
REVIEW: The settings keep only name, group and UUID, as the issue asks; the profile's other members stay in the file they came from and LightCraft never rewrites them, so no forbidden character can be written (finding 1) and nothing grows with history or presets (finding 2); look_members.rs and its bounds are gone.

FOLLOW-UPS
1. A legacy placeholder id saved over a sidecar naming another profile keeps that Look, and a read moves the photo
   (sidecar.rs profile_reference_known / sidecar_contents; same on main).
2. A photo's or preset's kept reference is not resolved when the profile is imported later (profile_refs refresh and
   apply resolve only profile.look).
3. A file whose Look can't be edited and whose reference differs from the settings' (e.g. no UUID there) gives the
   settings the file's reference on the next read (resolved_develop NotImported); rare forms only.
4. A Look's Parameters can name tables kept as top-level crs:Table_<hash> properties; fresh packets don't carry them.

PR BODY DRAFT
Title: Keep a profile this library doesn't have named in every file written

Fixes #5771

What changes
A photo whose sidecar holds LightCraft settings and names an imported profile this library doesn't have (its
crs:Look finds no profile here) now keeps that profile's name, group and UUID with its develop settings. Every file
written from the settings names the profile again at the photo's amount: a save over the sidecar, a fresh sidecar, an
exported original or DNG, a converted copy, and the virtual copies, synced, auto-synced and pasted photos and presets
the settings were carried to. Before, only a save over the first sidecar kept the reference; every other file dropped
it, and the photo rendered without a profile with nothing left to say which one it was.

How
- Settings: Profile keeps an optional reference (name, group, UUID) beside the placeholder id it gives (lut:~ plus
  the UUID, else the name). It counts only beside that id: another profile chosen since leaves it standing for
  nothing, so it is not compared, hashed, saved or written. Control characters read from JSON become spaces, so a
  file written from it reads back the same.
- The profile's other data (its parameters, its copyright) stays only in the sidecar it came from; it is never
  copied into the settings, the library or presets.
- Saving over a sidecar whose crs:Look names the same profile (by UUID, else name and group) edits that Look in
  place: name, group, UUID and amount become the photo's (a file without the UUID gains it), and every other member
  stays byte for byte. A Look that can't be edited for certain (an entity a document type declares, a second Look,
  attribute form) is left as it is. A Look naming another profile is replaced.
- Carrying: paste, sync, Auto Sync, develop.merge and presets take a reference whole with the profile it names, never
  a mix of two; Auto Sync sends an active photo's missing reference as null.
- Library: catalog format 36 keeps the reference (34 and 35 are main's). An older library holding one opens only once
  upgraded. Format 36 is taken by this change when it lands: other open changes that need a catalog format take the
  next one.
- Choosing another profile drops the reference. Importing the profile and reading the sidecar again puts the photo
  on it.

Not in this change
- A sidecar that names a profile but holds no LightCraft settings doesn't keep the reference yet.
- Fresh files (export, a new sidecar) name the profile without its other data; that data is in the original sidecar.
- A photo's or preset's kept reference is not resolved when the profile is imported later; read the sidecar again.

Tests
Develop: references carried whole (paste, sync, presets at every amount), a stale reference never compared or
written. Catalog: format 36 guards, the v36 fixture, stated defaults. Engine: every writer names the reference; a
save over a sidecar in several forms keeps every member byte for byte at the new amount and reads back as the same
settings; a UUID-less file gains the UUID; a member written with a character XML forbids is left as it was and no such
character is written; a Look that can't be edited stays as it is; Auto Sync carries and removes references whole.

Checks run: develop and catalog lib tests; engine lib tests for look profiles, sidecars, presets, Auto Sync, export
and convert; fmt; clippy -D warnings; the wasm check; layers. Not run: the full engine, ui-egui, mcp and cli suites,
Windows and macOS.
