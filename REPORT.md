Review of claude/5116-fix at 30d4219be (one commit on 47d9fef1b), for #5116

Verdict: CLEAN

No finding blocks the change. The shared, sharded photo map does what the commit says. Every reader of Catalog.photos gets the same ids in the same order. The saved file is the same JSON, so older versions read it unchanged. In libraries without big id gaps, reads are as fast as on main.

What I checked
- Every use of Catalog.photos (the field is private, so only crates/catalog): get x20, values x12, contains_key x3, len x3, after, last_id, iter, iter_mut, values_mut x2, get_mut, insert, remove. The public signatures (photo, photos, photos_after, len) did not change, so engine, ui-egui, mcp and the CLI are untouched.
- Order: iter, values and after walk the shards in key order, then each shard in id order, and these agree with one BTreeMap. after(Some(id)) starts at the shard of id and applies Excluded(id) in every shard, which is correct because later shards hold only higher ids. range with an Unbounded end cannot panic. u64::MAX is covered by a unit test.
- Index: the index keeps text by each photo's address (text_moved). Copying a shard clones the Arc<Photo> values, so the photos do not move and that text stays valid. Photo copy-on-write behaves as before.
- Saved file: collect_map with no length gives the same output in serde_json, and the unit test compares it byte for byte. JSON is the only format in the workspace that serializes Catalog (no bincode, postcard or CBOR), so the missing length hint cannot break anything. A duplicate key in a hand-edited file: the last entry wins, as before.
- Repair and load: values_mut and iter_mut now run make_mut on every shard. They run only on a freshly loaded catalog, so no shard is shared and nothing is copied. The repair code already made every photo unique. If last_id ever saw an empty shard it would return None, and the id counters can only go up (max), so that is safe.
- Undo, journal, sync, presets, copy/paste, the CLI, the control channel and MCP all go through ops or the public reads, so none of them changes. No new dependency, no unsafe, no new panic paths, no version numbers changed.

Measured at 100k photos, release build, 4 cores, best of N, main -> fix. Throwaway test file, not committed. Distinct file names; dense ids 1..=100000.
- photo() 1M random lookups: 134 -> 129-144 ms (no change)
- photo() over every id in order: 5.6 -> 5.4 ms
- photos() full pass: 0.54 -> 0.49 ms. photos().collect: 0.31 -> 0.48 ms (FlatMap has no exact size hint, so the Vec grows in steps)
- photos_after walk in steps of 500: 0.59 -> 0.73 ms
- query, default filter and sort: 16.7 -> 16.8 ms. count: 2.8 -> 2.6 ms
- Catalog clone (with drop): 4.9 -> 0.009 ms. Edit while a copy is held, clone included: 5.1 -> 0.04 ms
- Save to JSON: 774 -> 711 ms. Load from JSON: 1728 -> 1735 ms (both within noise)
- Memory with dhat, catalog plus one copy: 142 -> 138 MB

Ids with large gaps (ids i*2048: one photo per shard, the worst case)
- Lookups 138 -> 294 ms, full pass 0.59 -> 1.65 ms, count 2.7 -> 9.9 ms, query 17.1 -> 21.3 ms
- Clone 4.1 -> 4.1 ms (no gain, no loss)
- Memory +27 MB per 100k photos (about 250 bytes per photo)
- At 1% and 10% density (ids step 100 and step 10), clone time still drops a lot (dhat build, relative only: 117 -> 9.5 ms and 117 -> 0.8 ms), and count and full passes are no slower than main.
- Ids come only from next_photo, one after another; gaps come from removed photos. One photo per 1,024 ids needs more than 99.9% of the photos removed, so I rate this a nit.

Is it at the root?
Yes. The UI thread copied the photo map one photo at a time. Two simpler fixes would not work:
- A single Arc<BTreeMap> with copy-on-write moves the whole copy to the next edit, and the next edit comes while the worker still holds the copy.
- Sharing the session's catalog behind an Arc has the same problem.
A persistent-map crate would be a new dependency, and its licence would need checking. The new map is about 130 lines of non-test code plus tests, which is in proportion to the problem.
What remains: the stack map (7-9 ms per copy at 100k stacks, per the author's measurements). The author lists it openly as a follow-up.

Findings
None.

Nits
1. crates/catalog/tests/copy_heap.rs adds a second integration test binary. AGENTS.md rule 30 asks for one binary per crate (tests/it/main.rs). dhat's global allocator needs its own binary, and path_fold_heap.rs already does the same, so the PR text could say why.
2. crates/catalog/src/photo_map.rs:88 iter/values: FlatMap loses the exact size_hint, so photos().collect() is about 50% slower at 100k (0.3 -> 0.5 ms). Callers that collect all photos pay a few extra reallocations. An iterator that reports len would restore the hint; it is optional.
3. crates/catalog/src/photo_map.rs:21: shards are keyed by id >> 10. A library with almost every photo removed falls back to about main's copy cost, with up to 2-4x slower reads and about 250 B more per photo. Worth a line in the module doc, next to the author's own "sparse ids" follow-up.
4. crates/catalog/src/lib.rs:1728: the three past(...) calls were joined into one 160-column line. fmt accepts it (max_width is high), but it is unrelated to the fix.

Out-of-scope follow-ups
- Share the stack map the same way. crates/catalog/src/lib.rs:350 on main (stacks: BTreeMap<StackId, Stack>): at 1M photos with 100k stacks, a copy still costs 7-9 ms on the UI thread, above a frame's budget on slower machines.

Checks run, on the fix with RUST_TEST_THREADS=2
- cargo fmt --all --check: ok
- cargo clippy -p lightcraft-catalog --all-targets -D warnings: ok
- cargo test -p lightcraft-catalog: lib 602 passed and 4 ignored (ignored on main too); copy_heap and path_fold_heap pass
- copy_heap with lib.rs reverted to main: FAILS ("3333 heap blocks to copy a catalog of 20000 photos"). The test passes with the fix. It is the only test in its binary, so it cannot race.
- cargo check -p lightcraft-catalog --target wasm32-unknown-unknown: ok
- Benchmarks above, main against fix, with separate target dirs. A shared dir reused main's binary at first; I caught it and re-ran.
- CRLF and scratch files in the diff: none. No other vendor's product named in the new text or the commit message.

Checks not run
- clippy and tests for lightcraft-ui-egui: only comments changed there.
- lightcraft-engine and other dependents: they cannot touch the private field and the public signatures did not change.
- The full cargo xtask wasm, layers, assets and parity.
- Windows and macOS.
- Issue #5116 itself: GitHub access to storytold/lightcraft is not enabled for this session. The issue is judged from the commit and the PR text on claude/report-5116.
