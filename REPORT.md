# Review: claude/6931-c1 and claude/6934-r1

## (a) claude/6931-c1 at 42ef4e76b (one commit on PR #6931 head 1cefe84ba)
Verdict: CLEAN (no blocking finding; nits and one out-of-scope follow-up below).

All three threads are settled as asked. Names are only replaced by an explicit, current Reload: the superseded
branch (reload.rs:87, fill_missing_meta(.., false)) fills only, the recheck makes the original Member::Fills and the
copies Keeps (reload.rs:71-76), and promotion (import/commit.rs:693) uses Fills/Keeps, which is exactly main's
behaviour before the PR (main called reload_ops with metadata_target == id and the non-target branch took no names).
Every production caller of the changed helpers was checked: reload.rs (Reload and recheck), commit.rs (promotion),
missing.rs:345 (Relink, NameRule::File only for a different file, unchanged). No name is lost on any of these paths:
fill-only never clears a name, and Keeps never touches one. Nothing new beyond the threads.

Nits
1. crates/engine/src/tests/import.rs:6680: the doc comment says the copy "keeps its name in either completion order",
   but the test asserts "New Body" when the copy's own Reload completes first. Reword to what is asserted.
2. Same scenario, behaviour note (what the thread asked for, so not a finding): an explicit Reload of a copy that
   completes after a Reload of only the original leaves the copy's own name, while the same two Reloads in the other
   order give it the file's name. The older probe matched the current content hash, so its names are the file's
   current ones; if the maintainer wants order-independent results, a superseded read whose hash matches could keep
   NameRule::File for its own explicitly chosen targets. Worth one sentence in the thread reply.

Out-of-scope follow-up (pre-existing on main, not from this PR)
- Import promotion applies content facts from the probe read at preparation: crates/engine/src/import/commit.rs:693
  -> convert.rs:1169 (content_op of the older probe). Scenario (verified with a scratch print in the new promotion
  test, not committed): browsed DNG changes, import prepared, file changes again and is reloaded, import commits:
  content_hash goes back from the Reload's value (1337eae7...) to the prepared one (a55fd7a0...), so the record now
  has the newer names but the older hash and size. The deeper fix the thread also offered (revalidate the probe at
  commit, or skip promotion's read when a newer Reload ticket was applied) would cover names and content facts together.

## (b) claude/6934-r1 at d2430cbed (one commit on PR #6934 head 7de094187)
Verdict: CLEAN (nits only).

All three threads are settled: a root aside file needs a preview name (preview_stem) and the preview magic
(starts_as_preview) before it is renamed back, so notes.lcsp.aside and a foreign well-named file are never renamed or
deleted; Move checks the destination with symlink_metadata + open_regular (destination(), smart.rs ~898) and never
replaces what it cannot open (permission, FIFO, socket, folder, dangling link); every put-back uses restore()
(smart.rs:919) via safe_file::publish_new. Checked: Discard and Move to the same folder by another name, a symlink at
dst, a damaged readable preview at dst (still replaced, as before), Leave (recovery only), Windows (hard link on
NTFS; std opens share delete). No preview is lost on these paths.

Nits
1. crates/engine/src/smart.rs:856 + remove_if_second_copy: an aside file that can't go back because the name is
   taken stays aside forever, and from then on any Move/Discard of that preview with a present destination fails with
   "a preview set aside earlier is in the way". Same after a crash between hard_link and remove_file in restore()
   (both names are then one file). Not a loss, but a stuck error and an orphan. Fix direction: in recovery, when the
   name is taken by the same file (same metadata identity) or by a complete preview (is_valid), remove the aside.
2. FAT/exFAT and shares without hard links: publish_new falls back to placeholder + rename (catalog
   safe_file.rs:927-934). The preview builder publishes with write_atomic (rename over, cmd/previews.rs:1313), so a
   build landing between the placeholder and the rename is still replaced, and a failed rename removes whatever has
   the name (safe_file.rs:931). Narrow window, same content-named preview; mention it in the thread reply rather
   than claim "never" for every volume.
3. Move's main rename (smart.rs:886) after destination() == None can still replace a preview another session
   published in between. Same content name, so nothing is lost; noted for completeness.

Pre-existing follow-up already listed by the author (legacy root *.lcsp counted as a preview in scan) stands.

## How they merge
Disjoint files (6931: cmd/convert.rs, cmd/recheck.rs, cmd/reload.rs, import/commit.rs, tests; 6934: smart.rs,
smart/tests.rs). No shared state or API; no interaction expected.

## Checks
Ran (RUST_TEST_THREADS=2, shared target dir):
- cargo fmt --all --check on both branches: clean.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings on 6931-c1: clean. Not run separately on 6934-r1
  (only compiled its tests; no warnings shown with -q).
- 6931-c1: cargo test -p lightcraft-engine --lib filtered to tests::import, tests::recheck, cmd::convert, cmd::reload:
  319 passed. Revert check: non-test files reset to 1cefe84ba, the three new tests all FAIL; restored.
- 6934-r1: cargo test -p lightcraft-engine --lib filtered to smart: 123 passed. Revert check: smart.rs reset to
  7de094187 (all three fixes at once), the three new tests FAIL; restored.
Not run: full engine lib suite, other crates, wasm check (no wasm32 target installed here), cargo xtask ci,
macOS/Windows builds.
