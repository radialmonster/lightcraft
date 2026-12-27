Reviewed: 68650eb5ac618f53eb1f3ff2ba8be1a327bc68e9
Verdict: CLEAN

Review of pull request #7030 at claude/7030-d11 (FINISH NOW scope). d10 (575bfcb79) was CLEAN. New here: 68650eb5a only, test-only (crates/engine/src/tests/import_move.rs, another_photo_given_the_copy_under_another_spelling_lets_the_original_go).

What changed: on Windows the other photo is relinked to base\OUT\a.png (a folder-letter-case spelling) instead of out\sub\..\a.png, because std::path::absolute in photo.relink (cmd/missing.rs:282) drops `..` there. The assert now checks the stored path equals the spelled path exactly (as_os_str), instead of "contains ..", so a spelling that gets normalized away fails the test instead of passing silently.

Both cases on Windows, read from the code:
- Fault::None, 2 move. absolute keeps the letter case, so the catalog stores ...\OUT\a.png; relink has no duplicate-path refusal for a non-family photo (at_destination is family-only). Reported::look opens it (NTFS is case-insensitive) and reads the copy's own (volume, file id). For original a: c.own = followed(out\a.png), same file id, so own(r) (commit.rs:2010) drops the report; nothing else matches; a goes. For original b: the report is "other", but its id differs from b's original (Some ids differ), key a.png != b.png, path not in c.names (card paths); b goes.
- Fault::NoFileIds, 0 move. FileId.file is None, so surely_same is never true: no report is own. The copy's FileId (None, size, mtime) equals both originals' (write_png gives one size and pinned time; the copy keeps the time), so c.original.contains(id) keeps both with "another photo in the library uses it now"; for a, same_name matches too. Letter case plays no part in either rule.

Root cause
The d10 Windows failure of this test was in the test itself: Windows' std::path::absolute removes `..`, so the relinked photo held the copy's plain path and the "another spelling" never reached the catalog. The commit picks a spelling Windows keeps (folder letter case) and makes the assert compare the stored path exactly, so the test can no longer pass on a normalized path. No production code changed; the engine behaviour d10 found sound is untouched.

Neighbour list: photo.relink (cmd/missing.rs:277), Reported::look and remove_compared own/others/same_name (import/commit.rs:1664, 1976-2020), FileId::surely_same (import_move.rs:133). No other caller changes.

Regression pass: none; test-only commit.

Findings
None.

Notes
- The Windows branch is only proven on Windows CI; Linux runs the `..` spelling.

Checks run: cargo fmt --all --check (clean); cargo clippy -p lightcraft-engine --all-targets -D warnings with rustc 1.98.1 (clean; rustup update stable ran, no newer toolchain); RUST_TEST_THREADS=2 cargo test -p lightcraft-engine --lib import_move: 76 passed, 1 ignored, the changed test passed.
Not run: Windows build/tests, macOS, wasm, ui-egui, revert run (test-only change).
