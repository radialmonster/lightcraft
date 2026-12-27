Reviewed: e18e9c55c9851dd0d71cea163258bce2750a42cc
Verdict: NOT CLEAN

Review of pull request #7019 (issue #5771) at claude/7019-d7, whole diff against merge base 03aa29a7b (upstream main),
newest commits 4677841e9 and e18e9c55c read in detail.

NEIGHBOUR LIST (made before the author's report)
- Readers of a packet's crs:Look: parse_sidecar (import, Read Metadata from File, Synchronize Folder, embedded XMP),
  resolved_develop NotImported, look_written on save.
- Writers: with_look via save_sidecar (save over / fresh), sidecar_packet_of (fresh sidecar, virtual copy, sync,
  paste), export/prepare.rs:408 (original, DNG, convert).
- JSON inputs of a reference: develop.merge (MCP, CLI, control channel), preset files, catalog snapshot/log,
  copy/paste, Auto Sync delta, preset interpolation.
- Storage of settings: photo settings, every history step (up to 200), versions, every journal op, snapshot;
  in-memory clones; hash64 per frame and per grid key.
- Merge into the file: craft-metadata merge_xmp and its read-back check and limits (depth 64, ns decls 512).
- Other apps reading the written sidecar (strict XML 1.0 parsers).
- Web build (quick-xml as a direct engine dependency).
The author's list covers all of these except the strict-parser reader of the written member text and the
per-history-step storage cost (weighed in their report but not bounded on the JSON side).

FINDINGS

1. Medium. A member's text or attribute value is written with characters XML 1.0 forbids; the written sidecar is
   then refused whole by a conforming reader.
   crates/engine/src/sidecar/look_members.rs:301 (escape) and :353 (canonical_member); input at
   crates/develop/src/settings.rs:709 (members taken from JSON as is).
   escape() escapes & < > " and turns tab/LF/CR into references, but passes U+0001..U+0008, U+000B, U+000C,
   U+000E..U+001F, U+FFFE and U+FFFF through raw. canonical_member is the stated guard for members from JSON and does
   not refuse them; the reader resolves &#1; (quick-xml parse_number only refuses 0) and normalized_value does the
   same in attributes.
   Probe run (engine test, not committed): develop.merge with a reference whose member is
   "<crs:Copyright>a\u0001b</crs:Copyright>", then save_sidecar: the save succeeds, the file on disk holds a raw
   U+0001, and lightcraft_meta still parses it, so nothing notices. Python's expat refuses that file ("not
   well-formed (invalid token)"), so the other app the reference is kept for can no longer read the photo's sidecar
   at all (rating, keywords, develop settings, all of it). Same from a preset file, and from a sidecar whose Look has
   a&#1;b (read, kept in the settings, written raw to every fresh sidecar, export, virtual copy, synced photo).
   This is the same mistake an earlier round fixed for name, group and UUID (ProfileReference::plain, settings.rs
   :714, whose doc says "XML refuses the rest, and with them the whole file"); the new members path repeats it.
   Fix at the cause: the canonical form can only hold XML Chars, so write_node/escape returns NotRead for any char
   outside the XML 1.0 Char production (text and attribute values), which makes a file's Look with one Unreadable
   (file kept as it is on save) and a JSON member with one dropped by canonical_member. Test: a JSON member and a
   file member with U+0001 (raw and as &#1;) and U+FFFE: the saved sidecar has none and parses with a strict reader;
   it fails today.

2. Medium. The profile's members are stored per settings value, unbounded from JSON: library size and memory grow
   with photos x history steps x members.
   crates/develop/src/settings.rs:693 (members: Vec<String> inside every DevelopSettings), :709 (no bound on JSON
   input); bound applied only when writing (crates/engine/src/sidecar.rs:1117, look_members.rs MAX_MEMBERS_BYTES).
   Measured (debug build probe): default settings JSON 2,695 bytes; with a typical Look (Parameters with a 60-point
   curve, Copyright) 4,514 bytes (+68%); at the 16 KiB bound 19,087 bytes (7x). Every history step (HISTORY_LIMIT
   200, catalog/src/lib.rs:93), version and journal op holds its own copy, in memory and on disk. Scenario: a preset
   made from such a photo applied (or pasted) to 30,000 photos, ~10 steps each: about 0.5 GB more library text at a
   typical Look, about 5 GB at the bound, all of it loaded at open. A preset file or develop.merge can put a member of
   any size into the settings: the engine never writes it (past the bound) but the catalog stores, compares and
   hashes it in every copy (CLAUDE.md: cap allocations sized by input).
   Root cause: the PR's own doc says the members are "the profile's, never the photo's", yet they are kept in each
   photo's settings value. Fix: bound members where they enter the settings (From<ProfileReferenceJson>: same
   16 KiB total, else drop the members), and share them rather than copy them per step: at least an Arc'd member
   list in ProfileReference so history steps and pasted photos share one allocation; ideally a library-level table of
   unresolved references (keyed by the reference id) with the settings holding only name/group/UUID. Hash cost is
   not an issue (35 us per hash64 at the bound, debug).

NITS
- joined() prefers the settings' member where both name one (look_members.rs joined). LightCraft never authors
  members, so the file's own member is at least as new as the settings' copy; a save after another app updated the
  same profile's Parameters in the sidecar writes the older copy back. Taking the file's member where both exist
  would lose nothing the settings could add.
- A read that adds members (or a UUID through the join) changes the settings and the preview cache key though
  nothing rendered changes (members are part of hash64).

REGRESSION PASS (whole diff vs main; inputs whose result differs)
- Read of a sidecar naming a profile this library lacks: main set id lut:~... only; now also a reference (name,
  group, UUID, members). Intended (#5771).
- Save with an unresolved placeholder id and a reference: main kept the file's Look (known=false); now known=true
  and the fresh Look replaces another profile's Look, or is joined with the same profile's. Intended (R1 of the
  maintainer).
- Save with a legacy placeholder id and no reference: unchanged (file Look kept). Same-id clear: same (open
  CodeRabbit architecture note; main has no reference to clear, so not a regression).
- Save over a file whose Look names the photo's imported (resolved) profile: main replaced it with name/group/UUID/
  amount; now the file's other members are kept and the Look is rewritten canonically (comments in it and non
  x-default group alternatives dropped). Intended per the PR; nit-level.
- Same, file Look unreadable (entity, two Looks, over bound): main replaced it (new amount); now kept at the old
  amount. Our own reread takes the amount from lc:settings, so only the other app sees the old amount. Stated in the
  PR; acceptable.
- Fresh sidecars, exports, virtual copies, sync, paste, presets: now carry the reference with members (main: none).
  Intended; carries finding 1.
- develop.merge / paste / presets / Auto Sync: reference goes with id; same-id partial keeps it; another id drops it.
  Unchanged since reviewed rounds.
- Settings equality/hash: unchanged for settings without a reference; with one, members compared and hashed.
- Catalog: format 36 guards; libraries without a reference unchanged; stated defaults gain profile.reference null.
- Sidecars without a Look, other app's Look beside its own settings (look_reference_replaced): unchanged.

ROOT CAUSE
Newest commit 4677841e9 answers PRRT_kwDOU1ac_M7JQZKU (UUID lost on save over) and the d6 review's R1 (members lost
by every writer but one). My own cause before reading the author's: the settings' reference was a summary of the
file's Look (name, group, UUID), so every writer could only write that summary, and the save-over had to keep the
file's text to avoid losing members, which then had nowhere to put a new UUID. The commit removes that cause: the
reference now holds the Look's members and every writer writes them; the save-over joins instead of editing text.
I tried to reach the old faults by other paths: fresh sidecar, export, virtual copy, sync (all write members;
author's writer test), a UUID-less file (joined, test), a file Look over the bound (kept whole, test). Not reached.
But the new canonical writer introduces finding 1, which is the same class of fault an earlier round fixed at one
place (plain() for name/group/UUID) and not at the cause (the writer emitting characters XML cannot hold): a
symptom-level repetition that now reaches every member. And the cost of putting profile data into each settings
value (finding 2) is a consequence of where the cause was fixed; the fix should bound and share it.
Reply lines checked: PRRT_kwDOU1ac_M7JQZKR (format 36 row, guards, fixture) true. PRRT_kwDOU1ac_M7JQZKU true (test
a_save_over_a_reference_without_uuid_writes_the_new_uuid). REVIEW line true, except "each member is read again
first, so a reference ... can only ever add single elements" holds for structure but not for character validity
(finding 1).

TESTS
Author's tests are relational and target the reported forms. They would not catch finding 1 (no test of a member
with a forbidden character through a writer) or an unbounded JSON member. Revert runs of the author's tests were not
repeated here.

CHECKS RUN
- cargo test -p lightcraft-develop -p lightcraft-catalog --lib: 108 and 622 passed (RUST_TEST_THREADS=2).
- cargo test -p lightcraft-engine --lib -- look_profiles look_members profile_refs sidecar auto_sync presets: 414
  passed, 1 ignored.
- cargo fmt --check (engine, develop, catalog): clean.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings: clean.
- cargo check --target wasm32-unknown-unknown -p lightcraft-engine -p lightcraft-develop -p lightcraft-catalog
  -p lightcraft-web: builds; no warnings in files the PR touches (quick-xml builds for wasm).
- Probes (engine tests, removed afterwards): control-character member through develop.merge and save_sidecar;
  &#1; in a file's Look member; settings JSON size, hash64 and clone time with members.
CHECKS NOT RUN
- Full engine, ui-egui, mcp and cli suites; integration tests; cargo xtask ci; revert runs; Windows/macOS.
