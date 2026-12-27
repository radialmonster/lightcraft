Report 7019-d10 (pull request #7019, issue #5771)

Branch: claude/7019-d10
Head: eb0f392e2 (one commit on claude/7019-d9 6387204ec95e1beeb7fcd46c1418b82f758b178c). No merge of main; catalog
format stays 37.

WHAT CHANGED, PER NIT
(a) Settings' reference without a UUID, file's Look of the same profile with one: the read now adds the file's UUID to
    the settings' reference (settings' name, group and amount stay; the id becomes the one the UUID gives,
    lut:~<uuid>). crates/engine/src/sidecar.rs resolved_develop, NotImported arm. Decided by the same-profile rule:
    same_profile says a UUID only one side has does not make two profiles, so that UUID is the one profile's UUID,
    and a fact about it either side knows is kept. d9 already kept a UUID only the settings have (the maintainer's
    thread); this is the mirror case, so the rule is now symmetric and monotone (a UUID, once known, is never lost
    by a read). It matters: resolve() finds a profile imported later under another name only by UUID, and exports,
    copies and fresh sidecars now carry it. Cost: the id moves from lut:~<name> to lut:~<uuid> on that read (one
    preview re-render; nothing rendered changes, the profile is missing either way). The d9 test case "a UUID added"
    asserted the opposite and is changed.
(b) Save over a file whose Look another app changed after our save to another profile, its own built-in included:
    the save replaces it with the settings' reference. Main's behaviour first: for a profile the library HAS, main
    does exactly this (read: the BuiltIn/OtherAppBuiltIn arm leaves our settings; save: fresh packet has a Look, so
    look_reference_replaced returns true). Main kept the file's Look only for a missing profile with no reference,
    because that Look was all that named it. With the reference in the settings that reason is gone, so the save
    follows main's known-profile rule. Judged right; docs/xmp-interop.md now says so.
(c) tests_stored.rs fixture_ops: `version >= 37` -> crate::journal::PROFILE_REFERENCE_FORMAT_VERSION (made
    pub(crate)), beside DELETION_DATE_FORMAT_VERSION.
(d) ProfileReference::ID_PREFIX (pub, one use) removed; the prefix is inlined in ProfileReference::id with its reason
    in the doc. Whole-repo text search: no other use (no cfg(windows/macos/wasm) code names it).
(e) Clearing a reference by hand comes back after a save and a read: documented, same as main; left.

ROOT CAUSE
Symptom (a): a UUID the other app knows for the profile is dropped from the photo's settings on read, so exports and
copies lack it. Why: resolved_develop kept the settings whenever same_profile matched (sidecar.rs, d9). Why: d9 chose
"settings win" for the whole reference to stop the file's copy overwriting the settings' (the maintainer's thread),
and treated the reference as one value rather than as facts about one profile. The decision: on a same-profile match
one side's reference wins whole. Fix there: the settings' reference wins, and gains the UUID only the file has. Other
symptoms of that cause: none left; with both UUIDs present same_profile compares them, so there is no other field
one side can know and the other not that identifies the profile (name and group already match by rule).
(b) is not a bug (main's rule, see above). (c), (d) are tidiness. This is the round after a series that each changed
the writer; d9 moved the rule to the reader, and this round keeps it there (one place, the read) rather than adding a
writer step.
Half-right versions: V1 (d9 rule, keep whenever same profile): the new assertion fails ("a UUID added": uuid None).
V2 (take the UUID but keep the old id): not writable: the reference field is private and set only by set_unresolved,
which sets the id with it; Profile::unresolved hides a reference whose id differs, so the test's unresolved() check
would see None. Taking the file's whole reference instead of adding the UUID gives the same result here (same_profile
means name and group match up to case and spacing); the settings' text is kept by choice.

NEIGHBOUR LIST
- resolved_develop NotImported arm (import, Read Metadata from File, Synchronize Folder, embedded XMP; CLI, control,
  MCP via the same commands): changed.
- Imported/BuiltIn/OtherAppBuiltIn arms, settings without a reference (legacy placeholder): not affected (the new
  branch needs unresolved() Some).
- look_reference_replaced (save over): not changed; after the read both sides have the UUID, same_profile by UUID,
  the file's Look stays.
- sidecar_look / with_look (fresh sidecar, export, convert, virtual copy, sync, paste, Auto Sync, presets): not
  changed; they now write the gained UUID.
- Catalog: the new id and reference are ordinary format-37 settings; nothing new stored.
- Undo/redo: the read is one history step as before. Web: same engine code; wasm check run.

REGRESSION PASS (inputs whose result differs from d9)
- Read: settings reference without UUID + file Look same name/group with UUID -> settings gain the UUID and id
  lut:~<uuid>. Only this input differs. Same name differing in case/spacing: same, settings' text kept. Other group:
  another profile, replaced as before. Settings with a UUID: unchanged. No reference: unchanged.
- Save, write paths, catalog: no change in behaviour.
Outside reader's pass: no UI-thread work, wait or new state added.

TESTS
- a_read_keeps_the_settings_reference_unless_the_file_names_another_profile (look_profiles.rs): "a UUID added" now
  expects name, group and the file's UUID, then two save+read rounds with the same settings; "another profile" now
  checks name, group and UUID. Fails without the fix (V1): left Some(("Profile A", Some("Pack A"), None)).

CHECKS (rustc/cargo 1.101.0 stable, RUST_TEST_THREADS=2, debug)
Run:
- cargo test -p lightcraft-engine --lib -- look_profiles sidecar preset profile_refs auto_sync: 533 passed, 1 ignored.
- cargo test -p lightcraft-catalog -p lightcraft-develop --lib: 627 passed (5 ignored), 108 passed.
- cargo fmt --check for the three crates: clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings with
  stable 1.101.0: clean.
- cargo xtask wasm: builds (warnings only in ui-egui files this change doesn't touch).
Not run: clippy on the desktop app and ui-egui (not touched), full engine/ui-egui/mcp/cli suites, integration
tests, cargo xtask ci --quick, Windows and macOS.

THREADS
PRRT_kwDOU1ac_M7JQZKR: Main has since taken format 36 for deletion dates, so the profile reference takes catalog format 37, with its own row, guards, fixture and docs; other open changes that need a format take the next free number.
PRRT_kwDOU1ac_M7JQZKU: Fixed in the read: a file's reference to the same profile no longer replaces the photo's own, so a UUID the photo gained survives a save and a read whatever form the file's reference takes; a UUID only the file has is now added to the photo's reference too.
threads/7019-maintainer.md (review at b2d74b147): Both points are settled: format 37 with table, guards and fixture, and a newly known UUID kept through save and read in either direction (tests a_reference_with_a_new_uuid_survives_a_save_and_a_read and a_read_keeps_the_settings_reference_unless_the_file_names_another_profile).
REVIEW: The file's reference is never rewritten in place; the read keeps the settings' reference for the same profile and adds a UUID only the file has, and markup characters in name, group and UUID are written as text by every writer.

WHAT'S NEW (docs/whats-new.md, unchanged this round; still true)
### A profile this library doesn't have stays named in every file written
(as on d9: settings keep name, group and UUID; every file written names it; a save over the same profile's sidecar
leaves the file's reference; reading back keeps the photo's own reference and amount.)

FOLLOW-UPS
1. A legacy placeholder id (no reference) saved over a sidecar naming another profile keeps that Look, and a read
   moves the photo (sidecar.rs profile_reference_known / look_reference_replaced; same on main).
2. A kept reference is not resolved when the profile is imported later (profile_refs refresh/apply resolve only
   profile.look); reading the sidecar again does it.
3. A Look's Parameters can name tables kept as top-level crs:Table_<hash> properties; fresh packets don't carry them.
4. A kept Look shows another app the old amount and no newly gained UUID (documented).
5. Beside LightCraft's settings, a read never takes another app's later choice of one of its own built-in profiles
   (resolved_develop BuiltIn/OtherAppBuiltIn arm, main's rule), so the next save replaces it.

PR TITLE
Keep a profile this library doesn't have named in every file written

PR BODY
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
  (by UUID when both have one, else by name and group) leaves them as they are, whichever app saved last, except
  that a UUID only the crs:Look has is added to the settings' reference. Only a crs:Look naming another profile
  replaces the reference. The amount is the settings', as before for such profiles.
- Saving over a sidecar whose crs:Look names that same profile keeps the file's crs:Look as it is, with what else it
  says of the profile (its parameters, its copyright). Another app then sees that reference at the amount it had, as
  before this change. A crs:Look naming another profile is replaced, as for a profile this library has, also one
  another app chose after LightCraft's last save. A profile this library has is written as before.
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
whichever app saved last unless the file names another profile, and takes a UUID only the file has; a save over
keeps the file's crs:Look of the same profile as it is; a profile this library has is written at the photo's
amount; no character XML forbids is written; Auto Sync carries and removes references whole.

Checks run: develop and catalog lib tests; engine lib tests for look profiles, sidecars, presets, profile references
and Auto Sync; fmt; clippy -D warnings on the newest stable; the wasm check. Not run: the full engine, ui-egui, mcp
and cli suites, Windows and macOS.
