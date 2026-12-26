Review of claude/1425-r1 at 954a7bb98 (one commit on PR #1425 head 3b868871d), against upstream main.

Verdict: NOT CLEAN

Findings, most severe first

1. A Move still removes the file of a library photo added through a link with another name. crates/engine/src/import/commit.rs:702-726 (sources_in_use) resolves only the records whose file name matches a source's name (or its resolved target's name). If the record is the link (lib/fav.png -> card/a.png), its name never matches, so it is never resolved.
   Scenario (Unix): add lib/fav.png, a link to src/a.png, in place. Change src/a.png. Move-import src/a.png. The report lists a.png as moved and src/a.png is deleted, so the photo's link dangles. A probe test (not pushed) failed this way on the branch: "moved":[{"from":".../a.png",...}]. It also fails on main, but the commit and the PR text say "a Move never removes a source that a library photo still uses", and the brief puts that guarantee above everything else.
   Root-cause fix: don't filter by file name. Compare each record by its resolved parent folder (memoized per distinct folder, see finding 2) plus its name, and resolve the records that are themselves links. Or narrow the claim and the docs to ".", ".." and linked folders, and file a follow-up for file links.

2. Cost on the UI thread, and stalls on network or offline shares. finish_moves runs inside commit_prepared, which the dialog calls on the UI thread for each batch (crates/ui-egui/src/dialogs/import/task.rs:466). For every record that shares a file name with a moved source, sources_in_use calls compare_key -> import_move::resolved (crates/engine/src/import_move.rs:187-209), which does one fs::canonicalize per path component. That always includes the records this same batch just created, because without a rename template the destination keeps the source's name. It also includes earlier photos with the same camera counter name (IMG_0001.JPG and so on repeat every 10,000 shots).
   Scenario: Move 1,000 card files into Originals on an SMB share. That is at least 1,000 destination paths times about 8 components, so about 8,000 canonicalize calls over the network on the UI thread, plus older same-name records. A record on an unplugged or unreachable share can block each call until the share times out. Main does none of this.
   Fix: skip the records whose path is a destination of this batch. Memoize compare_key per parent folder, since library files cluster in a few folders. Better still, compute the in-use set for the sources in prepare, on the worker thread: the library can't change between prepare and commit except for this batch's own records.

Nits
- crates/ui-egui/src/dialogs/import/body.rs:765. Without pointer_only, every cell becomes a Tab stop, including cells that can't be imported ("Unreadable", path duplicate "In library"). Space on those does nothing, and their node only reads as an untoggled button with no disabled state, so a keyboard user hits dead stops (AGENTS.md rule 21). Make the cell hover_only (or disabled in AccessKit) when !ok.
- Same cell: the accessible name is just the file name. The badge that tells a keyboard or screen-reader user why a cell is unticked ("Duplicate", "In library", "In Recently Deleted") is only painted. Add it to the name or description.

Verified OK
- No import that worked before is refused. The new path-duplicate result (job.rs:617-624) only applies to files listed in importAnyway, an option that main doesn't have. Ordinary imports go through the same code as before.
- ContentRanks is used the same way by the scan (scan.rs:67), preparation (job.rs:448), revalidate_add (job.rs:221) and the commit fallback (commit.rs:402-412). Exact path matches still come first.
- The MCP helper makes each importAnyway entry absolute the same way expand_paths does (tools.rs:947-950).
- Windows: compare_key lowercases the path and name_key lowercases the name. A short 8.3 name is covered because the resolved key's name is added too. This was not run on Windows.
- No change to the process, look, catalog or journal version numbers. No CRLF, no scratch files, no other vendors' names in new prose. The XMP namespace URIs in a test are protocol identifiers.

Out-of-scope follow-ups
- Path duplicates by exact string only: crates/engine/src/import/job.rs:471 (sort_by_library). Add a library file whose content changed under a second spelling and it gets a second record. The branch's report already notes this.
- Fresh never purges a trashed record by path in Copy or Move mode. commit.rs calls trash.match_photo(.., Some(&stored)), and stored is the destination there. A trashed record whose file changed is therefore left in place. After this branch, that record also makes the Move keep its source, which is safe but unexplained to the user.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --check: passed.
- clippy -D warnings --all-targets for lightcraft-engine and lightcraft-mcp: passed.
- clippy -D warnings for lightcraft-ui-egui --lib: passed.
- engine lib tests filtered to "import": 448 passed, 1 ignored.
- mcp lib tests: 88 passed.
- ui-egui lib tests filtered to dialogs::import: 41 passed.
- Revert checks: with crates/engine/src/import put back to 3b868871d, all three new engine tests fail. With pointer_only restored, sdk_import_a_duplicate_is_ticked_by_keyboard fails.
- Probe for finding 1: a linked-record Move test fails on the branch (not pushed).

Not run: the mcp test with its fix reverted, cargo xtask wasm/layers/parity/ci, the full engine and ui-egui suites, ui-egui clippy --all-targets, and anything on macOS or Windows. No network-share timing; finding 2 is a count of calls, not a measurement.
