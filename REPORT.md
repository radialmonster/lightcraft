Reviewed: eb0f392e228d26a46c85836c6039946265b9e128
Verdict: CLEAN

Pull request #7019 (issue #5771), FINISH NOW scope: commits since the last reviewed head 9cf6de4af (d8 review):
e58a5c459 (read keeps the settings' reference; no Look editor; escape order), 6387204ec (test), eb0f392e2 (read takes a
UUID only the file has; nits). The merge c4392bc12 of upstream main is not reviewed.

NEIGHBOUR LIST (direct callers of the changed lines)
- resolved_develop NotImported arm: import, Read Metadata from File, Synchronize Folder, embedded XMP (CLI, control,
  MCP through the same commands). Legacy placeholder without reference still takes the file's Look (unchanged).
- look_reference_replaced / sidecar_contents (save over): same not-here profile keeps the file's Look; another
  profile or a resolved profile replaced as main does.
- with_look: every writer (fresh sidecar, export original/DNG, convert, virtual copy, sync, paste, Auto Sync,
  presets, resolved imported profiles' own Look).
- sidecar_look / look_of / reference_of; ProfileReference::id (ID_PREFIX removed: no other use in the repo, any cfg).
- Catalog fixture constant (tests only).

FINDINGS
None blocking.
- d8 finding 1 (UUID escaped then upper-cased): fixed at its cause. with_look now makes each field plain, upper-cases
  the UUID, and escapes last with one helper (sidecar.rs:1357-1372, xml_text at 1389). All writers go through it (grep:
  with_look is the only crs:Look writer outside tests).
- d8 finding 2 / maintainer PRRT_kwDOU1ac_M7JQZKU: fixed in the reader (sidecar.rs:707-720). A same-profile file Look
  no longer replaces the settings' reference, whatever form the Look takes, so the uneditable-Look probe of the d8
  review has no path left; the look_edit editor (and the quick-xml dependency) is gone.
- eb0f392e2: a UUID only the file has is added to the settings' reference (id becomes lut:~<uuid>); rule is
  monotone, idempotent on repeated reads (the test reads twice more).

ROOT CAUSE
The maintainer's lost UUID came from resolved_develop letting a same-profile crs:Look with less information replace
the reference LightCraft wrote in lc:settings; the fix now decides at that read, with same_profile, and adds a
UUID only one side knows instead of dropping it. The escaping fault came from the order of transformations in the
one shared field writer; upper-casing before the single final escape removes it for every writer. Neither is a
symptom fix: no flag, special caller or retry was added, and the earlier writer-side editor was removed.

REGRESSION PASS (new commits vs d8 head and vs main)
- Read, settings ref same profile as file Look: d8 replaced on any difference; now kept, plus a file-only UUID.
  Intended (maintainer thread).
- Read, settings ref other profile / no ref (legacy placeholder): file's Look taken, as main. Unchanged.
- Save over Look of the same not-here profile: d8 edited in place; now kept as the file has it (old amount, no new
  UUID for the other app) — main kept such a Look too (placeholder case). Documented, follow-up 4 of the author.
- Save over Look of another profile, or resolved profile: replaced whole, as main.
- Writers: UUID with & < > " now well-formed and stable; ordinary UUIDs/names byte-identical to d8.

NEW ISSUES (non-blocking, not from this round): none new; the author's follow-ups 1-5 stand, none made worse than main by these commits.

NOTES
- A read that adds the file's UUID yields a Full develop patch until the next save writes it into lc:settings;
  the result is the same on each read (idempotent), so nothing accumulates.

CHECKS
Run (RUST_TEST_THREADS=2, debug, rustc 1.98.1 — `rustup update stable` did not move past it here; the author ran
clippy with 1.101.0):
- cargo fmt --check engine, develop, catalog: clean.
- cargo test -p lightcraft-engine --lib -- look_profiles profile_refs sidecar: 340 passed.
- Revert probe: eb0f392e2's sidecar.rs reverted to 6387204ec, the changed test
  a_read_keeps_the_settings_reference_unless_the_file_names_another_profile fails ("a UUID added": uuid None);
  restored, passes.
- cargo clippy -p lightcraft-develop -p lightcraft-catalog -p lightcraft-engine --lib --tests -- -D warnings (1.98.1): clean.
Not run: wasm check, desktop/ui-egui clippy (not touched), full engine/ui-egui/mcp/cli suites, Windows/macOS.
