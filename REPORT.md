Reviewed: 6625e1e2746764a7852c704d18f7ad6c0e3a41d7
Verdict: NOT CLEAN

PR #7012 as a whole at claude/7012-d8, against merge base ed55d2f8d (upstream main). Newest commit 6625e1e27 (order key: identity, or the lock file's resolved path when identity is unknown) read with care.

Neighbour list (mine, made before reading the author's report)
- LibraryLock::acquire: OpenedFolder::at, open_or_create_regular, file_id, the new Order::of, Step::begin, the Ok / WouldBlock / Error arms, note write, note_left, vouch.
- LibraryLock::drop: Releasing step keyed by the stored Order, remove_own_note (folder.check first), unlock, failed unlock.
- Order key per identity kind: known (Unix dev+ino, Windows volume+file ID), shared (empty files on FAT/exFAT on macOS, sector clones), unknown (Windows volumes and shares with no file ID, failed fstat, other targets, wasm).
- Path forms of one folder: symlink, relative, "..", two share names, drive letter vs UNC, case on a case-insensitive share, canonicalize failing (fallback absolute / as given). And the other way: one path that names two folders at two times (folder renamed and another made at its name, a share remounted at the same mount point or drive letter, a server replaced under the same name).
- Callers on the window's thread: engine lock_in (library_open::run_pending), switch, close_library, check_library probe (settings/libraries.rs); Trash lease dropped on its worker; release_library_lock before exit; CLI --library and MCP (error text only).
- Test helpers: lock::listed now by Order; UI child-process fixture.
Compared with the author's list: it covers all of these except the last form (one path, two folders at two times). Finding 1 comes from that gap.

Findings

1. Low. A path key can name another library later, so an unrelated library can still wait on a stuck step of one of unknown identity.
crates/catalog/src/lock.rs:235-240 (Order::of keys an unknown identity by a path looked up again by name), stored at :277 and reused by Drop at :612-613; compared in Step::begin :270.
Scenario: Windows, library A on \\nas\photos\Lib, a share that gives no file ID. The user switches away while a Trash task keeps A's lease. The NAS stops answering and the office fails over to a replacement under the same name (or on Linux/macOS, with unknown identity, a dead mount is lazily unmounted and another share mounted at the same mount point). A's lease drops on its worker and its Releasing step hangs in the unlock on the dead session. The user then opens library B now at that same path (on the live replacement) on the window's thread: B's key equals A's stored key, so Step::begin waits until the dead share answers; the window freezes. On main nothing waits.
Probe (scratch test, not pushed; Unix, UNKNOWN_IDENTITY on both threads): A acquired at P, P renamed and a new folder made at P, A's drop held at TestStep::Unlock; B's acquire at P did not finish in 5 s ("B, another folder at A's old path, waited for A's release"); it finishes once A is let go.
This contradicts the author's root-cause claim ("two unrelated libraries can only share a key if they share an identity"), the module doc lock.rs:46-50 and HELD doc ("holds up no other library, whether its identity is known or not"), the Order doc, the thread reply ("wait only for steps on the same lock file") and the draft PR body sentence "whether the system gives file identities or not". It is the d7 finding (unrelated libraries share an order key) by another path, so it is a finding, not a follow-up.
Root-cause fix: the key must name the file the handle is on, not only a name resolved again. Where the file index is unknown, the volume serial usually still is (safe_file::windows_file_id reads it and open_file_id drops it only because the index is 0): key Order::Path by (volume, resolved path). Then two libraries share a key only when one path on one volume names both, and the wait is on that volume's disk. Say plainly in the docs and PR body what remains (no volume number at all: same resolved path at two times). Test: the probe with two volume numbers through a test hook must not wait; a key without the volume must fail it.

Root cause
My own reading before the author's: the d7 order key was Option<FileId>, and None == None put every unknown-identity library on one key. The d8 change removes that cause for the case the review gave (two libraries in different folders at the same time): I re-ran the slow-step test and the author's two mutations myself: a global key for unknown identity fails ("B's open and close didn't come"), and the unresolved path fails ("the second opener of A waiting for A's step didn't come"). So the test does fail on those half-right fixes.
But the fix replaces "unknown identity" with "a name looked up again", which is still not an identity of the file: it is stable in space (two folders at one time never share it) but not in time (one name can lead to two folders at two times). Reaching the same fault by another order (rename or remount between A's take and B's open) succeeds (finding 1). So for that form it treats the reported symptom, not the cause; the cause is fixed only when the key carries something the handle itself reports (the volume). The rest of the d7 root-cause analysis (memory-only mutex, condvar loop re-checked after each notify, no waits while listed, failure/panic removes the entry) still holds: d8 changes only the equality in the wait.

Brief questions
- Canonicalize on a share that doesn't answer, on the window's thread: the open already touches that disk there. acquire runs OpenedFolder::at(dir), open_or_create_regular and file_id on the same path and thread just before Order::of, and try_lock and the note write right after; canonicalize adds one more round trip to the same disk (Windows: an open with no data access plus GetFinalPathNameByHandle; Unix: lstat of the same components the open walked). It runs with no shared state held, and Drop never recomputes the key. No new kind of wait; fine.
- It cannot fail: canonicalize, else std::path::absolute, else the path as given. Fine (rust-version 1.95 has path::absolute; wasm check passes).
- A path that resolves differently at two times (canonicalize fails once and works later, a share remapped under another drive letter that resolves to another UNC name, two share names): not ordered against each other. I checked each arm: the grant is still only the OS try_lock Ok arm, as on main; WouldBlock always returns Err; the key only decides how long a step waits. Effect: a racing second opener gets "can't be identified" (note gone, or this pid without a held lock) or a stale note's owner, where main says "another LightCraft (process <own pid>)". Message only; the author's point 3 is true. The opposite form (one path, two folders) is finding 1.

Regression pass (whole diff vs main: inputs whose result differs)
- WouldBlock, this process holds a lock of the same known identity, note missing/unreadable/tokenless/ours/stale as recorded: InThisProcess (main: InUse naming this process as another LightCraft). Intended (#2683).
- WouldBlock, same known identity, note written after our lock (shared identity, another file): InUse(note), as main. Intended.
- WouldBlock, unknown identity, note token equals one of our unknown-identity locks: InThisProcess (main: InUse). Intended; a copied note in a copied folder is taken for ours (documented, message only).
- WouldBlock, note names this pid on this host, no lock of ours matches: InUse(None) "can't be identified" (main: names this process). Intended.
- WouldBlock, no note, no own lock: "a program that can't be identified" (main: "another LightCraft program"). Intended, in What's New.
- Acquire or drop while a step with the same known identity runs: waits, then refused or granted (main: answered at once). Intended; same file's disk.
- Acquire or drop of unknown identity while a step on the same resolved lock path runs: waits (main: no wait). Intended for the same folder; not intended when that path now names another folder (finding 1).
- Unknown identity, different resolved paths: no wait (d7: waited). Intended (d7 finding 1).
- Drop with a failed unlock: handle closed inside drop (main: right after by field drop). Same effect.
- Ok arm, vouch, note bytes, note_left, refused_entry, unlocked fallback, Error arm: same results as main.
- engine library.rs test now expects InThisProcess after close_library; UI tests hold the lock in a real child process; switch_library asserts the owner's name. Intended.
No path grants a lock main would refuse, and no note main would keep is removed.

Outside reader's pass: no folder probe newly on the window's thread (see above); no success message after partial work; the key is stored per entry and Drop reads it from memory; no reply built from a later state; no fixed wait in tests (soon() is a 60 s guard against a hang, never a timing assumption).

Nits
- Author's report, Root cause: "sector-copy cases, which are on one volume" is not so on Windows: a clone is a second volume with the same serial, so a stuck step on one holds up the other (known identity, from d7). Correct the sentence; the volume fix of finding 1 does not help there.
- d6-review nit 1 (zero-length lock file on FAT/exFAT taken as one identity) stays open, as the author says.
- d7-review nit 3 (same-library wait on the window's thread while a Trash worker releases it) stays, bounded by that library's disk.

Follow-ups (outside this pull request)
- NFS per-process flock lets a second open in one process succeed: lock.rs acquire Ok arm, same as main.

Checks run (RUST_TEST_THREADS=2)
- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -- -D warnings: clean.
- cargo test -p lightcraft-catalog --lib: 611 passed, 3 ignored. Lock filter: 30 passed, 1 ignored.
- cargo check -p lightcraft-catalog --target wasm32-unknown-unknown: ok.
- Mutations on lock.rs (each restored): a global key for unknown identity, and the path as given: the slow-step test fails for each.
- Probe for finding 1: fails as described; removed.
- cargo test -p lightcraft-engine --lib -- lock library: still running at first push; see the next commit.
Not run: clippy and tests of engine (beyond the filter above), CLI and ui-egui; the child-process UI fixture; cargo xtask ci; Windows, macOS and real SMB/NFS/FAT/exFAT volumes.
