Report 7019-d7 (pull request #7019, issue #5771)

Branch: claude/7019-d7
Head: e18e9c55c9851dd0d71cea163258bce2750a42cc
Commits on claude/7019-d6 (b2d74b1476e7190a31441104833a2f7a10979fa4):
- a6dbb9baf Merge main (03aa29a7b) into #7019; profile references take catalog format 36
- 4677841e9 #5771: a profile reference keeps every member of the file's Look
- e18e9c55c #5771: a test string literal without format! (clippy useless_format in a new unit test, found after the
  fix commit was pushed; a separate commit because the rules forbid a force-push. Squash it into 4677841e9 on merge.)
Base for the merge: upstream main 03aa29a7b.

MERGE (its own commit)
Main now has the FORMATS table, format 34 (stated develop defaults) and 35 (bokeh). The reference takes 36:
- crates/catalog/src/journal.rs: row 36 in FORMATS, PROFILE_REFERENCE_FORMAT_VERSION = 36, the open-time and
  needs_snapshot_for guards and the append error text, module docs.
- crates/catalog/src/stored.rs: profile.reference added to UNWRITTEN (main's stated-defaults rule requires every
  skip_serializing_if field to be stated); develop_defaults.json pins it as null.
- Fixture: fixtures/v36-catalog.{snap.json,log.jsonl}, written by tests_stored::write_this_formats_fixture; fixture_ops
  gains profile_reference_ops from 36 on; tests_format_version::fixture names it. Regenerated in the fix commit (the
  fixture's reference now carries a member).
- profile_references_wait_for_a_durable_upgrade now starts from format 35. engine/lib.rs (Auto Sync delta) kept both
  sides. Docs: catalog-persistence.md (both sides), whats-new.md (both), xmp-interop.md (36).
- The PR body must say that catalog format 36 is taken when this lands; #6885 and #5582 then take the next numbers.

ROOT CAUSE
Symptoms (R1 of claude/report-7019-d6-review, and thread PRRT_kwDOU1ac_M7JQZKU):
a) a save over another app's sidecar loses crs:Parameters and crs:Copyright from the user's file when the old
   in-place amount edit can't be applied (DOCTYPE, a second crs:Look, an odd Amount form);
b) every other writer (fresh sidecar, export original/DNG, converted copy, virtual copy, sync, paste, preset) writes a
   Look with fewer members than the photo's file had;
c) a sidecar naming the profile without UUID, saved over with a reference that has the UUID, keeps the old text, and
   the next read puts the photo back on the UUID-less reference.
Why chain:
- (a) and (c): sidecar_contents kept the file's text and edited its amount in place (look_kept /
  look_amount::with_look_amount, d6 sidecar.rs:1243 and sidecar/look_amount.rs:225), else replaced the file's Look
  with the reduced one. Why did it need the file's text? Because the fresh Look could only hold name, group, UUID,
  amount (profile_refs::sidecar_look, d6 profile_refs.rs:48). Why? Because the settings' reference only held those
  (ProfileReference, d6 settings.rs:675, filled by reference_of, d6 profile_refs.rs:72, from look_ref, which reads only
  four fields).
- (b): the same: every writer builds its Look from that reduced reference.
- (c): look_kept took "same profile" (by UUID, else name+group) to mean "the file's text is the truth", so a member the
  settings add (the UUID) had nowhere to go.
The one decision: the reference kept with the settings was a summary (name, group, UUID) of the Look, not the Look.
Every earlier round (d5 look_kept, d6 the text scanner fallback, the UUID thread) patched one writer around that.
Fix at the cause: the reference keeps the Look's other members, read whole from the file, and every writer writes them.
A save over a file naming the same profile joins the file's Look into the fresh one (members of both, the fresh
reference's identity and amount, the file's UUID/group where the fresh one has none), so no member is lost and a new
UUID is written. When the file's Look can't be read whole, it is kept as it is (main's behaviour): never fewer members.
Other symptoms of the same cause, now fixed too: the language-independent members (crs:Supports..., any foreign
namespace member) were lost the same way; a preset made from such a photo carried the reduced reference.
Simpler designs weighed: (1) keep the file's text and edit it (d5/d6): only one writer, and it fails open; (2) store
the parsed XmpValue: it drops Alt/Seq/Bag kinds and xml:lang, so it can't write the struct back as read. Kept: each
member as one canonical XML element string.

WHAT CHANGED (fix commit)
- develop settings.rs: ProfileReference.members: Vec<String> (serde default, skipped when empty; from JSON as is).
  Profile's Serialize and PartialEq destructure Profile exhaustively (item 2).
- engine sidecar/look_members.rs (new, replaces sidecar/look_amount.rs, 372 lines removed): reads the top-level
  crs:Look of a packet with quick-xml (namespace-resolved; attribute, description and parseType="Resource" struct forms),
  writes each member but Name/Group/UUID/Amount as one canonical element (crs:/rdf: prefixes, other namespaces declared
  on the member). Bounds: 16 KiB of members, depth 32, 2048 elements. Unreadable: an unknown entity inside the Look, two
  top-level Looks, text beside elements, an unbound prefix inside it, over a bound. canonical_member re-reads any member
  before it is written (a member from JSON can only ever be one element), joined() merges two member lists.
- engine sidecar.rs: parse_sidecar adds "members" to the look it reads; with_look writes them (re-read, de-duplicated,
  bounded); sidecar_contents takes the packet and the look separately and asks look_written: same profile and readable
  -> joined; same profile and unreadable (or joined over the bound) -> crs:Look left out of the owned set (file kept);
  otherwise the fresh look. look_kept and the text editing scanner are gone. look_reference_replaced stays: it is main's
  rule for another app's Look beside its own settings (at_read), which this change does not touch.
- engine profile_refs.rs: sidecar_look writes the members; reference_of reads them; joined() (look values).
- Cargo: quick-xml 0.41 (already in the tree through craft-metadata; MIT) as a direct engine dependency.
- Docs: xmp-interop.md (members kept and written, the join, the bound and what happens past it), whats-new.md.
Item 3 (a kept reference never resolved when the profile is imported later) does not fall out of item 1: left.

Weighed (item 1):
- Size: bounded at 16 KiB per reference; past it the reference keeps name, group and UUID only, and a save over a file
  naming that profile leaves the file's Look as it is (tested). A profile's tables are top-level crs:Table_ properties,
  not Look members, so the bound holds the struct only. Not shared between history steps (each changed step's settings
  hold their own copy).
- Hash and equality: members are part of the reference, so they are compared and hashed (render cache key changes only
  for settings with members). Stale references still are not.
- Undo: settings are cloned whole; nothing new.
- Web: the members are JSON strings in the settings; the web build compiles the same code (wasm check below).
- An older version: a format-35 build refuses a format-36 library. main reading lc:settings with a reference ignores
  the field (no deny_unknown_fields). A d6-era sidecar (no members in lc:settings) reads; if the file's Look has
  members, the first read adds them to the settings (one edited change).
- Private data: only children of the crs:Look struct are kept (the profile's parameters, copyright, flags); nothing of
  the photo's own description comes along. Members from JSON are re-read and re-written as one element each.

NEIGHBOUR LIST
- with_look callers: save_sidecar (changed: look passed separately), sidecar_packet_of (fresh sidecars, virtual copies,
  sync, paste targets; covered), export/prepare.rs:408 (export original/DNG, convert; covered by the writer test).
- parse_sidecar callers (import, Read Metadata from File, Synchronize Folder, embedded XMP): covered (look gains
  "members", resolve() ignores it).
- resolved_develop NotImported: covered (reference compares members).
- look_ref for presets (preset import): not affected (preset files are not read through parse_sidecar).
- merged / apply_partial / interpolate_object / Auto Sync delta: the reference goes whole already; members ride in it
  (develop test strengthened with members).
- Catalog rows, history, snapshots, log: format 36 guards; fixture holds a member.
- Imported (resolved) XMP profiles: a save over their file now joins (file members kept, amount updated); covered by
  a_save_keeping_an_imported_profile_keeps_the_files_reference_whole.
- Legacy placeholder without reference (known=false): unchanged, file Look kept.
- Failure part way: sidecar_contents still writes atomically; an unreadable Look only changes what is written.

TESTS (RUST_TEST_THREADS=2)
New engine tests (tests/look_profiles.rs):
- a_reference_keeps_every_member_of_the_files_look_in_every_writer: the review's probe (as written, a DOCTYPE, a nested
  crs:Look in Parameters, an Amount element with an rdf:datatype) read, amount 60, saved over: Parameters and Copyright
  kept, amount 60, read again at 60; then a fresh sidecar, an exported original, a virtual copy and a synced photo all
  carry the members.
- a_save_over_a_reference_without_uuid_writes_the_new_uuid: sidecar without UUID, a reference with one, save over:
  members kept, UUID written; read again: the UUID and its id.
- a_reference_past_the_members_bound_leaves_the_files_look_as_it_is.
- a_reference_with_a_tab_in_its_element_name_survives_a_round_trip (nit 1 of the d6 review: plain() in reference_of).
New unit tests (sidecar/look_members.rs): every struct form gives the same members and each reads back as itself;
what can't be read for sure is unreadable (entity, two Looks, text in the struct, over the bound) while a bare DOCTYPE
and a nested Look are read; foreign namespaces declared on the member, malformed JSON members refused; joined.
Changed: a_save_keeping_an_imported_profile_keeps_the_files_reference_whole no longer asserts the in-place Amount edit
of the parseType form (that mechanism is gone); it asserts the members, amount, name and UUID after the rewrite.
develop a_profile_reference_is_carried_whole now carries references with members. The look_amount.rs unit tests went
with that file (they tested only with_look_amount, which is removed).
Revert runs:
- look_written always writing the fresh Look + reference_of without plain(): the UUID test, the bound test, the tab
  test and the imported-profile test fail (4 of 103 look_profiles tests).
- No members read at parse: the every-writer test fails.
Half-right versions tried: the join without capture at read (writers test fails); capture without the join (UUID and
bound tests fail); plain() only on the JSON side (tab test fails).

CHECKS
Run:
- cargo test -p lightcraft-catalog --lib: 622 passed (incl. the v36 fixture, op_variants, every_setting_left_out).
- cargo test -p lightcraft-develop --lib: 108 passed.
- cargo test -p lightcraft-engine --lib -- look_profiles look_members profile_refs sidecar auto_sync presets paste sync
  export convert: 837 passed, 1 ignored.
- cargo fmt --check (develop, catalog, engine): clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: clean
  (after e18e9c55c; the first run found the useless format! fixed there).
- cargo xtask layers: OK, 35 crates, no layering violations.
- cargo xtask parity: OK.
- Revert runs listed under TESTS.
Not run: the wasm check (the wasm32 target is not installed here); the full engine, ui-egui, mcp and cli suites;
integration tests; cargo xtask ci --quick; Windows/macOS legs.
The merge commit alone was tested for the catalog crate (622 passed) but the engine was not built at that commit.

REGRESSION PASS (inputs whose result now differs)
From main: a save over a sidecar whose Look names the photo's imported (resolved) profile now keeps the file's other
members (main replaced them with name/group/UUID/amount); the file's Look is written in our canonical form (comments
inside it and crs:Group language alternatives other than x-default are not kept). A same-profile file Look that
can't be read whole is kept at its old amount (main replaced it for a resolved profile).
From d6: the file's Look is rewritten, not edited in place; a file Look with a UUID the settings lack keeps it, and
the next read gives the settings that UUID (its id changes from the name-based to the UUID-based placeholder). The
first read of a file whose Look has members adds them to the settings (one develop change).
Unchanged: legacy placeholder ids, another app's Look beside its own settings (look_reference_replaced), sidecars with
no Look, catalogs with no reference (stated defaults only gain profile.reference: null).

THREADS
PRRT_kwDOU1ac_M7JQZKR: The reference now takes catalog format 36 after main's 34 and 35: a row in FORMATS, its own guards, a v36 fixture and its place in the stated defaults; the number is taken when this lands, so #6885 and #5582 take the next ones.
PRRT_kwDOU1ac_M7JQZKU: Fixed at the cause: the settings' reference now keeps the whole Look, and a save over a file naming the same profile joins the two, so the new UUID is written beside every member the file had; a save-over-and-reread test covers the UUID-less file.
REVIEW: The kept reference now holds every member of the file's crs:Look (bounded at 16 KiB), so every writer (save over, fresh sidecar, export, conversion, virtual copy, sync, paste, preset) writes the same whole Look, and the in-place amount editing is gone; a Look that can't be read whole stays in the user's file as it is, never replaced by fewer members. Profile's Serialize and PartialEq now name every field, and plain() in reference_of has a test.

FOLLOW-UPS
1. A legacy placeholder id saved over a sidecar naming another profile keeps that Look, and a read moves the photo
   (sidecar.rs profile_reference_known / sidecar_contents; same on main).
2. Copy/paste and manual Sync of a source with a placeholder id and no reference leave a same-id target its own
   reference (develop presets.rs extract_groups).
3. A photo's or preset's kept reference is never resolved when the profile is imported later (profile_refs refresh and
   apply resolve only profile.look).
4. A Look's Parameters can name tables kept as top-level crs:Table_<hash> properties; fresh packets (export, fresh
   sidecar) don't carry those tables. A save over keeps the file's own.
5. The XMP subtree reader (look_members.rs) is a reusable parser; it belongs in craft-metadata (a move of its own).

PR BODY DRAFT
Title: Keep a profile this library doesn't have named, whole, in every file written

Fixes #5771

What changes
A photo whose sidecar holds LightCraft settings and names an imported profile this library doesn't have (its crs:Look
finds no profile here) now keeps that profile's reference with its develop settings: the name, group and UUID, and
every other member of the file's crs:Look (the profile's parameters, its copyright, what it supports), up to 16 KB.
Every file written from the settings names the profile again, whole, at the photo's amount: a save over the sidecar, a
fresh sidecar, an exported original or DNG, a converted copy, and the virtual copies, synced, auto-synced and pasted
photos and presets the settings were carried to. Before, only a save over the first sidecar kept the reference; every
other file dropped it, and the photo rendered without a profile with nothing left to say which one it was.

How
- Settings: Profile keeps an optional reference beside the placeholder id it gives (lut:~ plus the UUID, else the
  name). It counts only beside that id: another profile chosen since leaves it standing for nothing, so it is not
  compared, hashed, saved or written. Profile's Serialize and PartialEq name every field.
- Reading: the sidecar's crs:Look is read whole (attribute, description and parseType="Resource" forms); each member
  but the name, group, UUID and amount is kept as one XML element. A Look that can't be read for sure (an entity a
  document type declares, a second Look, members over 16 KB) keeps the name, group and UUID only.
- Writing: every writer writes the reference with its members; each member is read again first, so a reference given
  through develop.merge or a preset can only ever add single elements.
- Saving over a sidecar whose Look names the same profile (by UUID, else name and group) joins the two: the file keeps
  every member it had, and takes the photo's amount and what the photo's reference adds (a UUID, a member). A Look in
  the file that can't be read whole stays as it is. A save never leaves the file with fewer members of the profile than
  it had. A Look naming another profile is replaced.
- Carrying: paste, sync, Auto Sync, develop.merge and presets take a reference whole with the profile it names, never
  a mix of two; Auto Sync sends an active photo's missing reference as null.
- Library: catalog format 36 keeps the reference (format 34 and 35 are main's). An older library holding such a
  reference opens only once upgraded; a library behind 36 takes no change carrying one until its snapshot is upgraded.
  Format 36 is taken by this change when it lands: other open changes that need a catalog format take the next one.
- Choosing another profile drops the reference: the photo no longer counts as edited for it and no file names it.
  Importing the profile and reading the sidecar again puts the photo on it.

Not in this change
- A sidecar that names a profile but holds no LightCraft settings doesn't keep the reference yet.
- A Look's parameters can name tables the other app keeps as separate properties beside it; fresh files don't carry
  those tables (a save over a sidecar keeps the file's own).
- A photo's or preset's kept reference is not resolved when the profile is imported later; read the sidecar again.

Tests
Develop: references carried whole (paste, sync, presets at every amount, with members), a stale reference never
compared or written. Catalog: format 36 guards, the v36 fixture, stated defaults. Engine: every writer names the
reference with its members; the save over a sidecar in its awkward forms (a document type, a nested Look, a typed
Amount) keeps every member at the new amount; a UUID-less file gains the UUID and keeps its members; a reference past
the bound leaves the file's Look whole; control characters and a tab in an element-form name read back as written;
Auto Sync carries and removes references whole.

Checks run: catalog and develop lib tests; engine lib tests for look profiles, sidecars, presets, paste, sync, Auto
Sync, export and convert; fmt; clippy -D warnings for the three crates; layers; parity. Not run: the wasm check (target not installed here). Not run: the full engine, ui-egui,
mcp and cli suites, Windows and macOS.
