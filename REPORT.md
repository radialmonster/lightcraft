Reviewed: 9cf6de4af4905eafa8c693243f8038ec3213b3ea
Verdict: NOT CLEAN

Review of pull request #7019 (issue #5771) at claude/7019-d8, whole diff against merge base 03aa29a7b (upstream
main); newest commit 9cf6de4af (settings keep name/group/UUID only; a save edits the file's Look in place) read in
detail, look_edit.rs line by line.

NEIGHBOUR LIST (made before the author's report)
- Readers of crs:Look: parse_sidecar -> resolved_develop NotImported (import, Read Metadata from File, Synchronize
  Folder, embedded XMP), look_written on save, look_reference_replaced.
- Writers of the four fields: with_look (fresh sidecar, virtual copy, sync, paste, Auto Sync, presets through
  sidecar_packet_of; export original/DNG and convert through export/prepare.rs), look_edit::edited (save over).
- Sources of the field text: settings reference from JSON (develop.merge, MCP, CLI, presets, catalog), from a sidecar
  (reference_of), and a resolved imported profile's own name/group/UUID (LutProfile, from an imported profile file).
- craft-metadata merge_xmp taking the edited text as "old"; its BOM handling; backup on an unreadable file.
- Other apps / strict XML 1.0 readers of every written packet.
- Settings equality, hash, catalog format 36 guards, undo/history (no members now), web build (quick-xml 0.41, the
  version craft-metadata already pins: no second copy).
The author's list covers these; it does not name the resolved profile's own UUID as an input to the shared Fields
escape (finding 1), nor the reader as the place the maintainer's fault comes from (finding 2).

FINDINGS

1. Blocking. A UUID holding & < > or " is escaped first and upper-cased after: the written sidecar is no longer
   well-formed XML, and each save/read round changes the UUID further.
   crates/engine/src/sidecar/look_edit.rs:31 (Fields::of: text() escapes, then .map(|u| u.to_ascii_uppercase())
   turns &amp; into &AMP;). Fields is shared by with_look (crates/engine/src/sidecar.rs:1088), so every writer is hit.
   Main's with_look did esc(&u.to_ascii_uppercase()) (upper case first), so for a resolved imported profile this is a
   regression in code main has; for unresolved references it is new.
   Probe run (engine test, not committed): develop.merge with reference {name "Profile A", group "Pack A", uuid
   "aa&bb"}, sidecar removed, save_sidecar: Ok, file holds crs:UUID="AA&AMP;BB". Python's expat refuses the file
   ("undefined entity"), so another app loses the whole sidecar (rating, keywords, settings). Our own lenient reader
   takes it as "aa&amp;bb": after Read Metadata from File the settings' reference UUID is "aa&amp;bb" and the id
   lut:~aa&amp;bb (was lut:~aa&b); the next save writes AA&AMP;AMP;BB, and so on. Inputs: a sidecar whose crs:UUID is
   "a&amp;b" (reference_of keeps &), develop.merge/preset JSON, or an imported profile file with such a UUID (main
   wrote that one correctly). Over an existing sidecar the same-profile edit fails its read-back and keeps the old
   Look, but a fresh sidecar, export, conversion, virtual copy, sync and paste all write the broken text.
   Fix at the cause: Fields::of takes the plain text, upper-cases the UUID, then escapes (one escape helper applied
   last, to all three). Test: UUID with & < > " through with_look and through a save over: the file parses with a
   strict reader (quick-xml unescape refuses unknown entities) and reads back the same UUID and id; fails today.

2. Medium (root cause; symptom fix). The maintainer's PRRT_kwDOU1ac_M7JQZKU fault is still reachable: the reader,
   not the writer, is where the newer UUID is lost.
   crates/engine/src/sidecar.rs:528-536 (resolved_develop NotImported: any difference between reference_of(look) and
   the settings' reference replaces the settings' reference with the file's).
   Probe run (engine test, not committed): their sidecar with Look A (name, group, no UUID) whose Copyright member is
   written through a document-type entity (one of the forms look_edit refuses to edit, so the Look is kept as is);
   develop.merge a reference of the same profile with a UUID at amount 60; save_sidecar; Read Metadata from File: the
   settings' reference has uuid None again and the id is lut:~profile a. Same with any other form edited() returns
   None for (two Looks, text in the struct, a read-back mismatch, e.g. finding 1). The writer edit only stops the
   reported form; the cause is that the read prefers the file's Look over the reference LightCraft wrote in the same
   packet's lc:settings even when both name the same profile. Fix at that place: in the NotImported arm, when the
   settings carry a reference and same_profile(settings reference, file Look) holds, keep the settings' reference
   (Borrowed); only a Look naming another profile (another app changed it) replaces it. Then the "keep an uneditable
   Look" fallback costs nothing on our side, and edited() is only about what the other app sees. Test: the probe
   above, plus the existing maintainer case with the editor disabled; both fail today.
   Related, same place: for a resolved imported profile, an uneditable Look is now kept at the old name/amount,
   where main replaced it with the current fields (a save main did right for the other app's view). With the reader
   fixed, falling back to main's whole replacement for a resolved profile (members lost only in these odd forms) is
   no worse than main; say which is chosen.

NITS
- look_edit.rs:374: the default-namespace case in every_struct_form_keeps_its_members_byte_for_byte is wrapped in
  "if let Some(out)", so it passes whether or not the edit happens: it proves nothing; assert one way.
- same_profile (profile_refs.rs) matches by name and group when only the file has a UUID; the edit then keeps the
  file's UUID, and the next read moves the photo from lut:~<name> to lut:~<uuid> (settings and preview key change,
  nothing rendered changes).
- Smaller way: craft-metadata's merge_xmp already has a namespace-aware span scanner of descriptions and properties
  (xmp_merge.rs scan); "owned struct members" (e.g. crs:Look/crs:Name) there would replace most of look_edit.rs's
  299 lines and its own scope tracking, and put an XMP byte editor where the codecs live. A craft-libs change, so a
  follow-up, not a blocker.

ROOT CAUSE
- Finding 1 (d7 review finding 1's class, now on the fields): the cause is the order of transformations in the one
  shared Fields::of; fixing it there covers every writer. Not a symptom fix as long as escaping is the last step.
- PRRT_kwDOU1ac_M7JQZKU: the author's fix (edit the four fields in place) removes the reported form, but the fault
  comes from resolved_develop letting a same-profile Look with less information override the settings' own
  reference; reached again by another input (probe in finding 2). Symptom fix -> NOT CLEAN; fix at the reader.
- d7 review finding 2 (members in every settings value): removed at its cause (no members in settings, catalog,
  presets, history). Checked: ProfileReference has name/group/uuid only; v36 fixture has no members.
- d7 review finding 1 (raw U+0001 from members): removed at its cause for members (file bytes left alone; checked
  &#1; stays a reference in the saved file).

REGRESSION PASS (whole diff vs main; inputs whose result differs)
- Read of a sidecar with lc:settings naming a profile this library lacks: main gave lut:~... only; now also keeps
  name/group/UUID. Intended.
- Fresh sidecar, export original/DNG, convert, virtual copy, sync, paste, Auto Sync, preset of such settings: now a
  Look with the four values (main none). Intended; broken for a UUID with & < > " (finding 1).
- Resolved imported profile, any writer: main escaped the upper-cased UUID; now upper-cases the escaped one. Differs
  only for UUIDs holding & < > ": finding 1 (regression). Names/groups with control characters now written as
  spaces (main raw): intended.
- Save over a Look naming another profile with a kept reference: main kept the file's Look; now replaced whole.
  Intended (maintainer R1).
- Save over a Look naming the photo's own profile (resolved or unresolved): main replaced it with the four fields
  (members lost); now edited in place, members byte for byte, fields as child elements, start tag rebuilt. Intended.
- Same, Look not editable (entity, two Looks, text in struct, read-back mismatch): main replaced it (resolved
  profile) / kept it (placeholder); now kept at old fields. Resolved case is a change for the other app's view;
  unresolved case loses a new UUID on read (finding 2).
- Legacy placeholder id without reference: unchanged (Look kept). Same-id clear with null: unchanged vs main
  (CodeRabbit note; main had no reference to clear).
- merged/apply_partial/interpolate: a partial naming a profile (id or reference) now replaces or drops the
  reference whole; id-only partial with the same id keeps it; amount-only keeps it. Intended.
- Auto Sync delta: a changed reference nulls id/reference in the old JSON so both go whole; missing reference sent
  as null. Intended.
- Catalog: format 36 guards (snapshot and log), UNWRITTEN gains profile.reference, develop_defaults.json gains
  "reference": null. Intended.
Outside reader's pass: no UI-thread work added (the extra parses run in the save, where main parsed too); no success
message after partial work beyond the documented kept-Look case; a value saved by one path and used unchecked by
another: yes, the escaped-then-upper-cased UUID (finding 1) is read back by our own reader as different text; no
background jobs, delayed cleanup or fixed waits added.

CHECKS
Run (RUST_TEST_THREADS=2, debug):
- cargo test -p lightcraft-engine --lib, filters look_profiles (105 passed + my probe failing as described),
  look_edit (3), profile_refs (6), sidecar (235), auto_sync (39): all of the branch's own tests pass.
- Two probe tests (not committed): UUID "aa&bb" fresh save -> &AMP; in the file, expat refuses it; uneditable Look
  + UUID transition -> UUID lost on read.
- cargo fmt --check (engine, develop, catalog): clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo test -p lightcraft-develop -p lightcraft-catalog --lib: 108 and 622 passed (5 ignored).
Not run: wasm check (the author reports it built),
full engine/ui-egui/mcp/cli suites, xtask ci, Windows/macOS.
