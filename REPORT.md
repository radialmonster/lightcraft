Reviewed: 8d8cb6f308af5ebce51e8df47705c4297af059da
Verdict: NOT CLEAN

# Review of PR #6977 at claude/6977-d10 (base: merge base f5ebd81e2 with upstream main)

## Neighbour list (made before reading the author's report)
- Writers of copies: look_profiles::write_copy (profile.import, preset.import), .cube import, dcp import_files.
- Every save of prefs.json (about 46 callers: library.preferences, keywords, filters, export, slideshow, the persist
  retry incl. GPS ownership, the save before a library switch, the legacy-locations move, close when a save is pending):
  each one now runs the sweep.
- Library open: prefs.json read whole / missing / damaged and set aside / unreadable; the sweep at open.
- State of prefs.json that is not this session's: restored from an older backup, synced late or early (a library on a
  synced folder used from two computers), written by an older release, a library restored without it.
- Profiles folder shared by two libraries (a link), files put there by hand or by sync.
- Explicit deletes (deleteImported, deleteGroup, deleteCamera), presets' profile refs (profile_refs::refresh, now also
  at open), photos naming lut:/dcp: ids, sidecars.
- Runners of several commands (MCP command_batch, lightcraft-cli run, desktop toast) for the new notSaved result.
- Lock: held / opened unlocked; in-memory and web libraries (no Profiles folder).
Compared with the author's: the author lists "prefs.json missing (no sweep at open)" but not the first ordinary save
after such an open, and has no entry for restored/late-synced prefs, another computer, or a shared Profiles folder.
Each of those has a real scenario below.

## Findings

1. BLOCKING, data loss against main. A save or open deletes the only copy of an imported profile whenever the
   session's profile list doesn't name it, though nothing shows this library orphaned it.
   crates/engine/src/library.rs:2115 (sweep after every landed save), library.rs:1473 (sweep at an open that read
   prefs.json whole), crates/engine/src/cmd/lut_profiles.rs:1025 remove_unnamed_copies.
   "Provably ours" (content name + hash) proves the file can be made again from its source file, not that the source
   still exists; a person who imported a downloaded pack and then deleted the download has only the library copy. Main
   never removes a copy no one asked to delete; this PR does in each of these ordinary cases. All four were run as
   probe tests at this head (scratch only, not committed) and all four fail, i.e. the file is deleted:
   a. prefs.json missing at open (lost, synced late, library restored without it). Nothing goes at the open, but the
      first ordinary save does: probe opens such a library and runs library.preferences {cacheMb: 100}; the copy of
      the imported Look (whose source file was deleted) is gone. Any prefs save does the same (keyword, filter, export
      preset, the GPS-ownership save in persist). The author's test no_copy_goes_while_the_saved_preferences_are_unknown
      drops the session right after that open, so it never reaches this save.
   b. prefs.json put back from an older backup: the open reads it whole and deletes every copy imported after the
      backup. Photos and presets that name those profiles (lut: ids, profile.look refs) can no longer get them back
      by re-importing the library's own Profiles file, which main keeps.
   c. A library on a synced folder used from two computers (each holds its own lock): a copy written on computer A
      arrives in Profiles before A's prefs.json; any save on computer B deletes it, and the sync carries the deletion
      back to A. Probe: second session holding the lock, file copied into Profiles, library.preferences save: deleted.
   d. Two libraries sharing one Profiles folder through a link: library 1's first import save deletes library 2's
      copies. Probe on unix: deleted.
   The same mechanism covers a prefs.json last saved by an older release or another build that dropped entries it
   doesn't take (trusted() and friends): the next open of this release deletes their copies.
   Root-cause fix (smallest rule that keeps them): remove only copies this library orphaned itself, decided from its
   own saved history, not from "unnamed now". Keep the set of copy names the saved prefs named as last read whole or
   saved by this session (empty and "unknown" when prefs.json was missing, damaged or unreadable at open); after a save
   lands, the candidates are exactly the names in the previous saved set that the new one no longer names, plus copies
   this session wrote that no landed save ever named. A file never named by a prefs.json this session read or wrote
   is never removed. To keep the author's goal of no leaks after a crash, write the due removals into prefs.json in the
   same save (e.g. a retired-copies list) and act on that list at the next open, still under the hash and
   no-profile-names-it checks. Tests: the four probes above (missing prefs then a save; older backup; a file arriving
   from elsewhere; a shared Profiles folder), each must keep the file; and the existing orphan tests must still pass.

2. BLOCKING for CI: cargo clippy -p lightcraft-engine --all-targets -- -D warnings fails on a line the newest commit
   added: crates/engine/src/tests/look_profiles.rs:1226 `[name.clone()]` (clippy::cloned_ref_to_slice_refs). Use
   `std::slice::from_ref(&name)` or compare with `vec![name.clone()]`. The quality gate (cargo xtask ci) would fail.

## Root cause
The issue (#5769): a changed Look was written over the copy the saved prefs still name with the old settings, so a
failed save left old settings beside new bytes. Content names (copy_name, write_profile_copy) remove that cause: a
name can never hold other bytes, and a file under the name with other bytes is refused, never replaced. I tried other
paths to the same mix (dcp and cube writers, a concurrent writer between look and publish, a same-text re-import of a
legacy-named copy): all go through write_profile_copy or keep the file only on equal bytes. That part is at the root.
The new removal side is not: it treats "the session's current list after a landed save or a whole read" as proof of
what every saved state needs. The list can come from defaults, from an older prefs.json, from another computer or
from another library sharing the folder, so the rule deletes files it did not orphan (finding 1). The cause is
deriving deletion from the present list instead of from this library's own saved history; the gates added on top
(lock held, no prefs.json.corrupt-*, prefs read whole) are special cases that each close one form of it and leave
the others (missing prefs then a save; restored or late prefs; a shared or synced folder). Fix at that place as in
finding 1.

## Regression pass (inputs whose result differs from main)
- Copy names: <stem>.ext -> <stem>-<16 hex>.ext; a changed Look goes to a new file instead of over the old one.
  Intended (#5769).
- A file already under a copy's name with other bytes: main overwrote it, now the file's row fails with a hint.
  Intended.
- profile.import / preset.import with a failed prefs save: main returned an error (and preset.import stopped before
  its presets); now Ok with notSaved, the batch goes on; MCP/CLI result_failed and the desktop toast count it failed.
  Intended (earlier reviews).
- mask.importEffects: saves only when effects changed; same as main (main also returned early on dry/empty).
- Open: presets' profile refs re-resolved against the loaded list (new). With prefs missing, presets lose profile.id in
  memory but keep profile.look, so it comes back when the profile does. Intended, no loss.
- profile_refs::refresh filter on profile.look: same result as main (apply returns None without it).
- Explicit deletes: a copy another profile names (path, case, link) is kept and reported in failed. Intended.
- NEW: every landed prefs save and every whole-read open deletes unnamed content-named copies. Not intended in these
  cases: finding 1.
- A legacy-named Look copy (<stem>.xmp) stays forever after a changed re-import (not removed, not loss). Nit below.

## Nits
- look_profiles.rs write_copy: after a changed import of a Look with an earlier version's copy name, that file stays
  in Profiles for good; harmless but undocumented to the person (docs/xmp-interop.md could say so).
- The sweep runs on the saving thread (UI thread for UI commands) and reads a whole candidate (up to 1 GiB for a
  .cube) before deleting it; rare, but a large orphan stalls a frame. With finding 1's rule candidates are only this
  session's own, which also bounds this.

## Out-of-scope follow-ups
None that are not this PR's own code.

## Checks run
- cargo test -p lightcraft-engine --lib -- look_profiles dcp lut_profiles profile_refs (RUST_TEST_THREADS=2):
  167 passed of the PR's own; the 4 scratch probes failed as described (probes not committed).
- cargo fmt --all --check: clean. git diff --check and CRLF: clean.
- cargo clippy -p lightcraft-engine -p lightcraft-mcp -p lightcraft-catalog --all-targets -- -D warnings: FAILED
  (finding 2); it stopped at the engine lib-test target, so later targets of that run were not all checked.
## Checks not run
- The probes against main (by reading: main has no remove_unnamed_copies or sweep, so its copies stay).
- The tests reverted without the fix (no claim about the author's revert runs), mcp and ui-egui tests, the wasm
  check, Windows/macOS builds (cfg-gated uses read only: copy_name/write_profile_copy have no cfg-specific callers).
