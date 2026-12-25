Report for claude/3434-r2 (Fixes #3434, Part of #3736)

Head: 9870cb92e9c5396ca78b265372ea32b8704510a1
Base: b5f0d8675 (claude/3434-catalog-settings), which sits on upstream main 7648a6761. claude/3434-r2 is a fast-forward of it: one commit, tests and docs only, no non-test code changed.

Upstream check: upstream/main is now 22af65b40 (55 commits past 7648a6761). None of them changed crates/engine/src/lightroom_catalog.rs, and the branch merges into current upstream/main with no conflict (git merge-tree). No rebase was needed, so none was done.

What changed
1. New test an_edited_browsed_photo_with_its_original_offline_keeps_its_edit (crates/engine/src/lightroom_catalog/tests.rs): a photo browsed in Local, edited after browsing (Exposure +0.5), whose original is removed before a catalog with Exposure -0.5 is imported. It asserts the photo maps to the same record, keeps a positive exposure (the edit, not the catalog's) and that preservedExistingEdits is 1. It passes on the branch. With the condition loosened to !id.local in place of !id.untouched_local() (crates/engine/src/lightroom_catalog.rs:1788) it fails at its exposure assertion, the only one of the 227 lightroom tests to fail; the change was then reverted.
2. Docs: the lines this branch added in docs/lightroom-catalog-import.md are rewrapped to the paragraph's 100-column width, and the whats-new entry in docs/whats-new.md to the file's width (about 116 columns). The prose is unchanged.
3. Spelling: the docs use "catalog", so the branch's test doc comment now says "catalog" too, as do the new commit and the PR text below. Not changed: the code comment the branch added in lightroom_catalog.rs (around line 1783) says "catalogue's"; it was left because this task forbids non-test code changes. The earlier two commit messages also say "catalogue" and were not rewritten (no force-push). Older test comments in the file that say "catalogue" predate this branch and were left alone.

Checks run
- cargo fmt --all --check: pass.
- cargo clippy -p lightcraft-engine --all-targets -- -D warnings: pass.
- cargo test -p lightcraft-engine --lib: 4049 passed, 0 failed, 12 ignored.
- Mutation !id.local: the new test fails, every other lightroom test passes.
Not run: cargo xtask ci (full or --quick), the wasm check (no shared non-test code changed), workspace-wide clippy and tests, ui-egui tests, Windows/macOS legs. RUST_TEST_THREADS=2 was not run separately; the new test uses its own per-process temp dir and no shared ids.

Open PR #6517 (b655227f1adccefa238a004ac52f4ffbd421c20d, "a later row whose packet ..." for #6298) changes the same function, apply_prepared, for a different case: two edited rows for one library photo, where a later edited row starts from the file step's value through a new library_row_start. It does not merge cleanly with this branch: git merge-tree reports a content conflict in crates/engine/src/lightroom_catalog.rs. The conflict is textual: #6517 rewrites the comment and the planned.get(..) line right after the "stored_edited = ..." line this branch replaces. The two changes are independent (this branch only decides stored_edited; #6517 only decides the row's starting state), so resolving means keeping both: this branch's made_by_import / stored_edited lines followed by #6517's comment and library_row_start call. Whichever lands second needs that resolution; the resolved merge was not built or tested here.

Follow-ups (from the review, unchanged)
- A browsed photo that was only rated or flagged counts as touched (crates/catalog/src/local.rs:108, fingerprint), so it keeps its sidecar settings over the catalog's and counts a preserved edit. Safe but incomplete.
- Local records with no browse baseline whose sidecar gave them settings fail looks_unedited (same place), with the same result.

Draft PR title
Catalog import gives a photo the catalog's develop settings over ones read from its own file

Draft PR body
Fixes #3434. Part of #3736.

Importing a catalog kept the develop settings a photo had read from its own file (a DNG's embedded settings, such as a merged HDR's, or an XMP sidecar) instead of the catalog's, because those settings counted as edits made in the library. A new library could lose every edit made in the catalog since the file was last saved.

Now settings a photo has only from its own file are not treated as library edits when the photo was added by this import, or was browsed in Local and not changed since (whether the import promotes it or finds its original offline). The catalog's settings replace them and preservedExistingEdits doesn't count them. A photo edited in LightCraft, including one browsed in Local and edited afterwards, still keeps its edits unless updateExisting is set.

Tests
- A photo added by the import takes the catalog's settings over its file's.
- A browsed, unchanged photo takes the catalog's settings, whether its original is present (promoted) or offline.
- A browsed photo edited afterwards keeps its edit and counts as one preserved edit, both when promoted and when its original is offline.
The first two fail without the change; the offline edited case fails if the untouched-Local condition is loosened to any Local record.

Docs: docs/lightroom-catalog-import.md and a What's New entry.

Checks: cargo fmt --check, cargo clippy -p lightcraft-engine --all-targets -D warnings and cargo test -p lightcraft-engine --lib (4049 passed) ran. cargo xtask wasm passed on the earlier revision; this revision changes only tests and docs. The full cargo xtask ci, the ui-egui tests and the Windows/macOS legs did not run here.

This touches apply_prepared, as does #6517 (a different case: two edited rows for one library photo). The two conflict on adjacent lines only; resolving keeps both.
