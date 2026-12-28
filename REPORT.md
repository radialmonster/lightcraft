Reviewed: 81dcfba11595060ebdf146031568b6c98305e85d
Verdict: CLEAN

Review of pull request #7030 at claude/7030-w1 (FINISH NOW scope). d12 head d6ee3ecd6 was judged CLEAN
(claude/report-7030-d12-review). New here: 81dcfba11 only. It answers thread PRRT_kwDOU1ac_M7Jf9Nd (12-28): check the
placed copy's own entry without following links, refuse an entry that isn't a regular file, keep hard links working,
and do the same for the backup.

Neighbour list (my own, made before reading the author's): every place that decides "a surviving copy exists"
before a source is unlinked: verify_copy (photo copy, import_move.rs:836), same_backup through backup_intact/
backup_compared (photo backup, :640, :630) and sidecar_backup_intact (sidecar backups, :635), finish_sidecars
(sidecar copy, :874), Compared::around/changed_since (the before/after stamps, :182, :202), and the callers
commit.rs:1879, :1942, :1949, :2027. grep shows no other remove-the-source path through same_bytes; rename/fs.rs:643
and import/watch.rs:140 use same_bytes but remove no source. Stamp is crate-private and not serialized, so the new
field changes no stored data. OnDisk::at(no-follow) on Windows opens with FILE_FLAG_OPEN_REPARSE_POINT, so a symlink
isn't is_file; cloud and dedup placeholder files aren't name surrogates in std, so they still count as regular. This
matches the author's list.

Regression pass (inputs whose result differs from d6ee3ecd6):
- A placed copy, sidecar copy, photo backup or sidecar backup whose own entry is a symlink (or any non-regular
  entry): the original or sidecar is now kept. The thread asks for this.
- A sidecar copy or sidecar backup whose entry changes while it is being compared: now kept (before, only the
  bytes mattered). This is safer, and a person gets the existing "kept" line.
- Regular files and hard links: unchanged. The test covers a real backup and a hard-linked copy.

Root cause
The "is there a surviving copy?" decision read the copy through its path (fs::metadata plus same_bytes, both
following links), while the identity stamps read the entry itself, so a link back to the original compared the
original with itself and passed. The commit decides it in one place, surviving_copy (import_move.rs:1072): it reads
the entry without following links, requires a regular file, and checks that the stamp is the same before and after
the byte comparison. All four places use it.
I found no other path that reaches the same fault: every source unlink goes through verify_copy+remove_source or
finish_sidecars, so this fixes the cause, not a symptom.

Findings: none.

Reply text checked against the code: true. The copy, sidecar copies and backup are judged by their own entry, read
without following links (Stamp::read -> OnDisk::at(path, false)). The entry must be regular and the same before and
after (surviving_copy), otherwise the original stays, and hard links still count. The test name is correct.
The new docs/whats-new.md sentence is also true. It is narrower than the code, which rejects any non-regular entry,
not only links.

Notes (do not block):
- verify_copy reports a symlinked copy as "is missing or changed: the original is kept"; finish_sidecars does the
  same for a sidecar. Both are accurate enough, but "is not a file of its own" would say why.
- The test covers Unix only (symlink creation); the Windows reparse-point form is covered only by reading the code.

New issues: none.

Checks run: cargo fmt -p lightcraft-engine --check (clean); cargo +stable clippy -p lightcraft-engine --all-targets
-D warnings, rustc 1.101.0 (no warnings or errors); cargo +stable test -p lightcraft-engine --lib
tests::import_move, RUST_TEST_THREADS=2 (77 passed, 1 ignored); new test with import_move.rs reverted to d6ee3ecd6
(fails at tests/import_move.rs:2850, as the author reported).
Not run: half-right variants (the author's are taken as stated), full engine suite, desktop app clippy (engine-only
change with no public signature change), wasm check, Windows/macOS builds, cargo xtask ci.
