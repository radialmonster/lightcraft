# Report: #5116 (counting photos on a worker copies the catalog on the UI thread)

Fix branch: claude/5116-fix
Head: 30d4219be (one commit)
Base: 47d9fef1b (upstream/main, "Merge pull request #6660")

## Measured first (synthetic library, release build, 4-core Linux container)

Ignored test `copy_cost` in crates/catalog/src/tests_scale.rs (one photo per id, one stack per 10 photos, keywords, a 20% album).

Before (main):
- 100k photos: copy 6-8 ms; first edit while the copy is held 0.02-0.05 ms.
- 1M photos: copy 56-73 ms, of which the photo map about 45 ms and the stack map about 9 ms; first edit while the copy is held 0.03-0.05 ms; the copy's drop (on the worker) 65-95 ms.

After:
- 100k photos: copy 0.8-0.9 ms (photo map 0.01 ms); first edit while held 0.07-0.16 ms.
- 1M photos: copy about 10 ms (photo map 0.07-0.1 ms, stack map 7-9 ms, the rest about 1.5 ms); first edit while held 0.08-0.1 ms; a second edit in another shard 0.06 ms; drop 10 ms; the count itself on the copy 60 ms (was 71-92 ms).

So the cost did not move to the next edit: the first edit after a copy pays one shard copy (1,024 Arc clones), about 0.05 ms.

## Root cause

`Catalog` held its photos as `BTreeMap<PhotoId, Arc<Photo>>`. `Catalog::clone` (crates/ui-egui/src/caches.rs:335 for the rules count, :1097 for the album recount) copies that map entry by entry on the UI thread: one tree node per handful of photos and one atomic increment per photo. A plain `Arc<BTreeMap>` with copy-on-write would only move the full copy to the first edit made while the worker holds the copy, which is the common case (a slider moves during a count).

## What changed

- New `crates/catalog/src/photo_map.rs`: `PhotoMap`, the photos in shards of 1,024 neighbouring ids, each shard an `Arc<BTreeMap>` shared by copies; `get_mut`, `insert`, `remove` copy only the shard they touch (`Arc::make_mut`), and empty shards are dropped. Same read API the catalog used (`get`, `iter`, `values`, `len`, `after`, `last_id`, `iter_mut`/`values_mut` for repair and load-time passes). It serializes and deserializes exactly as the old map (tested byte for byte), so the library format and version are unchanged; loading inserts directly without an intermediate map.
- `Catalog.photos` uses it (crates/catalog/src/lib.rs); `photos_after` and the repair id-counter check use its methods.
- Comments at caches.rs:333 and :1096 that described the old cost.
- No new dependency; no unsafe; no panic paths.

## Tests

- crates/catalog/tests/copy_heap.rs (own binary, dhat is global, as path_fold_heap.rs): heap blocks of a copy of a 20,000-photo catalog and of the first edit while the copy is held must both be far fewer than the photos. FAILS without the change (reverted lib.rs, ran it: "3333 heap blocks to copy a catalog of 20000 photos"); passes with it. The edit bound also rejects a whole-map copy-on-write.
- photo_map.rs unit tests: map reads and `after` agree with a plain BTreeMap across shard edges and gaps (incl. u64::MAX), serialized JSON is identical to the plain map's, and a change after a copy unshares exactly one shard while the copy keeps its values. (They do not compile without the new module.)
- crates/catalog/src/tests_scale.rs `copy_cost` (ignored, measurement only, like `scale_100k`).

## Checks run (RUST_TEST_THREADS=2)

- cargo fmt --all --check: ok.
- cargo clippy -p lightcraft-catalog --all-targets -D warnings: ok.
- cargo test -p lightcraft-catalog (lib 602 passed, 4 ignored; copy_heap and path_fold_heap pass): ok.
- cargo clippy -p lightcraft-ui-egui -D warnings (lib): ok. With --all-targets: only the 20 known drop_non_drop errors in ui-egui test files, none in changed code.
- cargo test -p lightcraft-ui-egui --lib caches:: : 23 passed.
- cargo xtask wasm: ok (after installing the wasm32 target here).

Not run: `cargo xtask ci --quick` / full ui-egui suite (out of memory here), lightcraft-engine and other dependents' test suites (they compile; ui-egui builds them), layers/assets/parity (no assets, manifests or tracker rows touched), the Windows leg.

## Follow-ups

- The stack map is now most of a copy: crates/catalog/src/lib.rs:350 `stacks: BTreeMap<StackId, Stack>` costs 7-9 ms per copy at 100k stacks (a burst-heavy library of 1M photos). The same sharded storage would fit; `retain` in repair (lib.rs about 1665) is the one call that needs a shard-aware form.
- Sparse photo ids (many removed photos) make shards smaller and copies proportionally less cheap; still never worse than the old per-photo copy in steps, but a compaction of ids is not done.
- Dropping the last copy of a shard after edits happens on the worker that held it, which is fine; the album and rules-count workers both move their copy in, so no drop lands on the UI thread.

## Draft PR

Title: Share the catalog's photos between copies, so counting on a worker doesn't stall the window

Body:

Fixes #5116

Counting a smart album's photos, and the sidebar's album recount, run on a worker thread with a copy of the catalog. That copy was made on the UI thread and copied the photo map entry by entry, about 45 ms of a 61 ms copy at a million photos on a 4-core machine.

The catalog now keeps its photos in shards of 1,024 neighbouring ids that copies share. A copy of the photos takes about 0.1 ms at a million photos, and an edit made while a worker still holds a copy copies only the shard it touches, about 0.05 ms, so the cost doesn't move to the next slider move. The library file is written and read exactly as before.

Measured with a synthetic library (`cargo test --release -p lightcraft-catalog --lib copy_cost -- --ignored --nocapture`):
- 1M photos: copy 56-73 ms before, about 10 ms after (the rest is the stack map, 100k stacks in this library); first edit while the copy is held 0.03-0.05 ms before, 0.08-0.1 ms after.
- 100k photos: copy 6-8 ms before, under 1 ms after.

Tests: `crates/catalog/tests/copy_heap.rs` counts heap blocks for a copy of 20,000 photos and the first edit after it; it fails on main (3,333 blocks for the copy). Unit tests check the new map reads and saves exactly like the old one and that an edit after a copy unshares one shard.

Checks run: fmt; clippy -D warnings for lightcraft-catalog (all targets) and lightcraft-ui-egui (lib; all targets shows only the existing drop_non_drop errors in test files); lightcraft-catalog tests; lightcraft-ui-egui `caches::` tests; the wasm check. Not run: the full lightcraft-ui-egui suite and other dependents' test suites.

Follow-up: the stack map costs 7-9 ms per copy at 100k stacks and could use the same storage.

## Exact diff

```diff
diff --git a/crates/catalog/src/lib.rs b/crates/catalog/src/lib.rs
index c11e3f175..f6b4b9691 100644
--- a/crates/catalog/src/lib.rs
+++ b/crates/catalog/src/lib.rs
@@ -28,6 +28,7 @@ pub mod lock;
 mod log_writer;
 pub mod model;
 pub mod opened_folder;
+mod photo_map;
 pub mod query;
 pub mod reads;
 pub mod rules;
@@ -338,7 +339,8 @@ pub enum Op {
 
 #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
 pub struct Catalog {
-    photos: BTreeMap<PhotoId, Arc<Photo>>,
+    /// Shared by copies of the catalog until either changes ([`photo_map`]).
+    photos: photo_map::PhotoMap,
     albums: BTreeMap<AlbumId, Album>,
     next_photo: u64,
     next_album: u64,
@@ -606,9 +608,7 @@ impl Catalog {
     /// The photos after `after` (all of them for `None`), in id order: what a walk over the library in steps
     /// picks up where it stopped, without a pass over the ones it has been through.
     pub fn photos_after(&self, after: Option<PhotoId>) -> impl Iterator<Item = &Arc<Photo>> {
-        use std::ops::Bound::{Excluded, Unbounded};
-        let start = after.map_or(Unbounded, Excluded);
-        self.photos.range((start, Unbounded)).map(|(_, p)| p)
+        self.photos.after(after)
     }
     pub fn len(&self) -> usize {
         self.photos.len()
@@ -1725,11 +1725,8 @@ impl Catalog {
             valid.extend(walked);
         }
         let past = |last: Option<u64>| last.map_or(1, |v| v.saturating_add(1));
-        let (photo, album, stack) = (
-            past(self.photos.keys().last().map(|k| k.0)),
-            past(self.albums.keys().last().map(|k| k.0)),
-            past(self.stacks.keys().last().map(|k| k.0)),
-        );
+        let (photo, album, stack) =
+            (past(self.photos.last_id().map(|k| k.0)), past(self.albums.keys().last().map(|k| k.0)), past(self.stacks.keys().last().map(|k| k.0)));
         if self.next_photo < photo || self.next_album < album || self.next_stack < stack {
             changed.push("id counters behind the ids in use: moved past them".into());
             self.next_photo = self.next_photo.max(photo);
diff --git a/crates/catalog/src/photo_map.rs b/crates/catalog/src/photo_map.rs
new file mode 100644
index 000000000..6a2101046
--- /dev/null
+++ b/crates/catalog/src/photo_map.rs
@@ -0,0 +1,228 @@
+//! The catalog's photos by id, in id order, held in shards of neighbouring ids that copies of the
+//! catalog share.
+//!
+//! A copy of the catalog (a count on a worker thread takes one) then costs one step per shard, not
+//! one per photo; and the first change after a copy, while the copy is still held, copies the one
+//! shard it touches, not the whole map. Read as a `BTreeMap<PhotoId, Arc<Photo>>` with the
+//! methods the catalog uses, and saved exactly as one.
+
+use std::collections::BTreeMap;
+use std::fmt;
+use std::marker::PhantomData;
+use std::sync::Arc;
+
+use serde::de::{MapAccess, Visitor};
+use serde::{Deserialize, Deserializer, Serialize, Serializer};
+
+use crate::{Photo, PhotoId};
+
+/// Ids per shard, as a power of two: a shard holds the ids that agree above this many low bits.
+/// About a thousand photos is a copy of a few microseconds when a change needs one, and a
+/// thousand shards for a million photos.
+const SHARD_BITS: u32 = 10;
+
+type Shard = BTreeMap<PhotoId, Arc<Photo>>;
+
+fn shard_of(id: PhotoId) -> u64 {
+    id.0 >> SHARD_BITS
+}
+
+#[derive(Clone, Default)]
+pub(crate) struct PhotoMap {
+    /// Shard number ([`shard_of`]) → its photos; never an empty shard.
+    shards: BTreeMap<u64, Arc<Shard>>,
+    len: usize,
+}
+
+impl PhotoMap {
+    pub(crate) fn len(&self) -> usize {
+        self.len
+    }
+
+    pub(crate) fn is_empty(&self) -> bool {
+        self.len == 0
+    }
+
+    pub(crate) fn get(&self, id: &PhotoId) -> Option<&Arc<Photo>> {
+        self.shards.get(&shard_of(*id))?.get(id)
+    }
+
+    pub(crate) fn contains_key(&self, id: &PhotoId) -> bool {
+        self.get(id).is_some()
+    }
+
+    /// The photo, to change: its shard is copied first if a copy of the catalog shares it.
+    pub(crate) fn get_mut(&mut self, id: &PhotoId) -> Option<&mut Arc<Photo>> {
+        let shard = self.shards.get_mut(&shard_of(*id))?;
+        if !shard.contains_key(id) {
+            return None;
+        }
+        Arc::make_mut(shard).get_mut(id)
+    }
+
+    pub(crate) fn insert(&mut self, id: PhotoId, photo: Arc<Photo>) -> Option<Arc<Photo>> {
+        let old = Arc::make_mut(self.shards.entry(shard_of(id)).or_default()).insert(id, photo);
+        if old.is_none() {
+            self.len = self.len.saturating_add(1);
+        }
+        old
+    }
+
+    pub(crate) fn remove(&mut self, id: &PhotoId) -> Option<Arc<Photo>> {
+        let key = shard_of(*id);
+        let shard = self.shards.get_mut(&key)?;
+        if !shard.contains_key(id) {
+            return None;
+        }
+        let shard = Arc::make_mut(shard);
+        let old = shard.remove(id);
+        if shard.is_empty() {
+            self.shards.remove(&key);
+        }
+        if old.is_some() {
+            self.len = self.len.saturating_sub(1);
+        }
+        old
+    }
+
+    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = (&PhotoId, &Arc<Photo>)> {
+        self.shards.values().flat_map(|s| s.iter())
+    }
+
+    pub(crate) fn values(&self) -> impl DoubleEndedIterator<Item = &Arc<Photo>> {
+        self.iter().map(|(_, p)| p)
+    }
+
+    /// The highest id held.
+    pub(crate) fn last_id(&self) -> Option<PhotoId> {
+        self.shards.values().next_back()?.keys().next_back().copied()
+    }
+
+    /// The photos after `after` (all of them for `None`), in id order.
+    pub(crate) fn after(&self, after: Option<PhotoId>) -> impl Iterator<Item = &Arc<Photo>> {
+        use std::ops::Bound::{Excluded, Unbounded};
+        let from = after.map_or(0, shard_of);
+        let start = after.map_or(Unbounded, Excluded);
+        self.shards.range(from..).flat_map(move |(_, s)| s.range((start, Unbounded)).map(|(_, p)| p))
+    }
+
+    /// Every photo, to change: each shard a copy of the catalog shares is copied first (a pass over
+    /// all the photos, which is what the caller makes anyway).
+    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (&PhotoId, &mut Arc<Photo>)> {
+        self.shards.values_mut().flat_map(|s| Arc::make_mut(s).iter_mut())
+    }
+
+    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut Arc<Photo>> {
+        self.iter_mut().map(|(_, p)| p)
+    }
+}
+
+impl FromIterator<(PhotoId, Arc<Photo>)> for PhotoMap {
+    fn from_iter<I: IntoIterator<Item = (PhotoId, Arc<Photo>)>>(iter: I) -> Self {
+        let mut m = PhotoMap::default();
+        for (id, p) in iter {
+            m.insert(id, p);
+        }
+        m
+    }
+}
+
+impl PartialEq for PhotoMap {
+    fn eq(&self, other: &Self) -> bool {
+        self.len == other.len && self.iter().eq(other.iter())
+    }
+}
+
+impl fmt::Debug for PhotoMap {
+    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
+        f.debug_map().entries(self.iter()).finish()
+    }
+}
+
+impl Serialize for PhotoMap {
+    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
+        s.collect_map(self.iter())
+    }
+}
+
+impl<'de> Deserialize<'de> for PhotoMap {
+    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
+        struct Photos(PhantomData<PhotoMap>);
+        impl<'de> Visitor<'de> for Photos {
+            type Value = PhotoMap;
+            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
+                f.write_str("a map of photos by id")
+            }
+            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<PhotoMap, A::Error> {
+                let mut m = PhotoMap::default();
+                while let Some((id, p)) = map.next_entry::<PhotoId, Arc<Photo>>()? {
+                    m.insert(id, p);
+                }
+                Ok(m)
+            }
+        }
+        d.deserialize_map(Photos(PhantomData))
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::Source;
+
+    fn photo(id: u64) -> Arc<Photo> {
+        Arc::new(Photo::new(PhotoId(id), Source::Demo { scene: 0 }, "a.jpg", "JPEG", 4, 3, "2026-01-01T00:00:00"))
+    }
+
+    /// Ids spread over several shards, with gaps, and their order.
+    fn ids() -> Vec<u64> {
+        vec![1, 2, 1023, 1024, 1025, 5000, 70_000, 70_001, u64::MAX - 1, u64::MAX]
+    }
+
+    #[test]
+    fn reads_as_a_map_in_id_order() {
+        let mut m: PhotoMap = ids().into_iter().rev().map(|i| (PhotoId(i), photo(i))).collect();
+        let plain: BTreeMap<PhotoId, Arc<Photo>> = ids().into_iter().map(|i| (PhotoId(i), photo(i))).collect();
+        assert_eq!(m.len(), plain.len());
+        assert!(m.iter().eq(plain.iter()));
+        assert_eq!(m.last_id(), plain.keys().next_back().copied());
+        for after in [None, Some(PhotoId(0)), Some(PhotoId(1024)), Some(PhotoId(1500)), Some(PhotoId(u64::MAX))] {
+            let want: Vec<_> = plain.iter().filter(|(k, _)| after.is_none_or(|a| **k > a)).map(|(_, p)| p).collect();
+            assert!(m.after(after).eq(want), "after {after:?}");
+        }
+        assert!(m.insert(PhotoId(1024), photo(1024)).is_some(), "an id held is replaced");
+        assert_eq!(m.len(), plain.len());
+        assert!(m.remove(&PhotoId(1024)).is_some());
+        assert!(m.remove(&PhotoId(1024)).is_none() && m.remove(&PhotoId(3)).is_none() && !m.contains_key(&PhotoId(1024)));
+        assert_eq!(m.len(), plain.len() - 1);
+        for i in [5000, 70_000, 70_001] {
+            m.remove(&PhotoId(i));
+        }
+        assert!(m.shards.values().all(|s| !s.is_empty()), "an emptied shard goes");
+    }
+
+    #[test]
+    fn saves_as_the_plain_map() {
+        let m: PhotoMap = ids().into_iter().map(|i| (PhotoId(i), photo(i))).collect();
+        let plain: BTreeMap<PhotoId, Arc<Photo>> = ids().into_iter().map(|i| (PhotoId(i), photo(i))).collect();
+        let json = serde_json::to_string(&m).unwrap();
+        assert_eq!(json, serde_json::to_string(&plain).unwrap());
+        assert_eq!(serde_json::from_str::<PhotoMap>(&json).unwrap(), m);
+    }
+
+    /// A copy shares the shards; a change after it copies only the shard it touches, and the copy keeps what it had.
+    #[test]
+    fn a_change_after_a_copy_copies_one_shard() {
+        let mut m: PhotoMap = (1..=4096u64).map(|i| (PhotoId(i), photo(i))).collect();
+        let copy = m.clone();
+        let shared = |m: &PhotoMap, c: &PhotoMap| m.shards.values().zip(c.shards.values()).filter(|(a, b)| Arc::ptr_eq(a, b)).count();
+        assert_eq!(shared(&m, &copy), m.shards.len(), "a copy shares every shard");
+        Arc::make_mut(m.get_mut(&PhotoId(2000)).unwrap()).rating = 5;
+        assert_eq!(shared(&m, &copy), m.shards.len() - 1, "one shard copied");
+        assert!(m.get(&PhotoId(2000)).unwrap().rating == 5 && copy.get(&PhotoId(2000)).unwrap().rating != 5);
+        m.remove(&PhotoId(3000));
+        m.insert(PhotoId(9000), photo(9000));
+        assert!(copy.contains_key(&PhotoId(3000)) && !copy.contains_key(&PhotoId(9000)) && copy.len() == 4096);
+        assert!(m.get_mut(&PhotoId(3000)).is_none() && m.get_mut(&PhotoId(5000)).is_none());
+    }
+}
diff --git a/crates/catalog/src/tests_scale.rs b/crates/catalog/src/tests_scale.rs
index 81ddccc41..a95011359 100644
--- a/crates/catalog/src/tests_scale.rs
+++ b/crates/catalog/src/tests_scale.rs
@@ -90,3 +90,45 @@ fn scale_100k() {
     time("arrange stacks", || c.arrange_stacks(&c.query(&all, &Sort::default())));
     time("stack_of × 1000", || (0..1000u64).filter(|i| c.stack_of(PhotoId(i * 97 + 1)).is_some()).count());
 }
+
+/// What a copy of the catalog costs (a count on a worker takes one), and what the first edits after it cost
+/// while the copy is still held (`cargo test --release -p lightcraft-catalog --lib copy_cost -- --ignored --nocapture`;
+/// `COPY_COST_N` sets the size, default 1,000,000).
+#[test]
+#[ignore]
+fn copy_cost() {
+    let n = std::env::var("COPY_COST_N").ok().and_then(|s| s.parse().ok()).unwrap_or(1_000_000u64);
+    let (mut c, _) = library(n);
+    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
+    let t = Instant::now();
+    let photos = c.photos.clone();
+    let photos_ms = ms(t);
+    let t = Instant::now();
+    let stacks = c.stacks.clone();
+    eprintln!("of a copy: the photos {photos_ms:.2} ms, the stacks {:.2} ms", ms(t));
+    drop((photos, stacks));
+    for round in 0..3 {
+        let t = Instant::now();
+        let copy = c.clone();
+        let copied = ms(t);
+        let id = PhotoId(1 + (round * 7919) % n);
+        let t = Instant::now();
+        c.apply(Op::SetDevelop { id, settings: Arc::new(DevelopSettings::default()), label: "Exposure".into(), edited: None }).unwrap();
+        let first = ms(t);
+        let t = Instant::now();
+        c.apply(Op::SetRating { id: PhotoId(1 + (round * 104_729 + 13) % n), rating: 3 }).unwrap();
+        let second = ms(t);
+        let t = Instant::now();
+        c.apply(Op::SetRating { id: PhotoId(1 + (round * 104_729 + 13) % n), rating: 4 }).unwrap();
+        let third = ms(t);
+        let t = Instant::now();
+        let counted = copy.count(&Filter::default());
+        let count = ms(t);
+        let t = Instant::now();
+        drop(copy);
+        let dropped = ms(t);
+        eprintln!(
+            "{n} photos: copy {copied:.2} ms; held copy: first edit {first:.3} ms, a second photo {second:.3} ms, again {third:.3} ms; count on the copy {count:.0} ms (= {counted}); drop {dropped:.1} ms"
+        );
+    }
+}
diff --git a/crates/catalog/tests/copy_heap.rs b/crates/catalog/tests/copy_heap.rs
new file mode 100644
index 000000000..549551b79
--- /dev/null
+++ b/crates/catalog/tests/copy_heap.rs
@@ -0,0 +1,38 @@
+//! Heap blocks a copy of the catalog allocates, and the first edit made while the copy is held, measured with
+//! dhat's testing mode. A count on a worker thread takes a copy on the UI thread; it used to copy the map of photos
+//! entry by entry (about a tenth of a second per million photos), so copies share the photos' storage, and an edit
+//! after a copy copies only a small part of it. One test per binary (dhat's profiler is global).
+
+use lightcraft_catalog::{Catalog, Op, Photo, PhotoId, Source};
+
+#[global_allocator]
+static ALLOC: dhat::Alloc = dhat::Alloc;
+
+#[test]
+fn a_copy_of_the_catalog_and_the_edit_after_it_cost_no_pass_over_the_photos() {
+    let n = 20_000u64;
+    let mut cat = Catalog::new();
+    let ops = (1..=n)
+        .map(|i| Op::AddPhoto {
+            photo: Box::new(Photo::new(PhotoId(i), Source::Demo { scene: 0 }, "IMG_0001.JPG", "JPEG", 6000, 4000, "2026-09-20T10:00:00")),
+        })
+        .collect();
+    cat.apply(Op::Batch { ops }).unwrap();
+    // warm what an edit builds lazily, so that the count is of the copy and what it shares
+    cat.apply(Op::SetRating { id: PhotoId(n / 3), rating: 1 }).unwrap();
+    let _profiler = dhat::Profiler::builder().testing().build();
+    let blocks = || dhat::HeapStats::get().total_blocks;
+    let before = blocks();
+    let copy = cat.clone();
+    let copied = blocks() - before;
+    let before = blocks();
+    cat.apply(Op::SetRating { id: PhotoId(n / 2), rating: 5 }).unwrap();
+    let edited = blocks() - before;
+    assert!(copy.photo(PhotoId(n / 2)).is_some_and(|p| p.rating != 5), "the copy keeps the photo as it was");
+    assert!(cat.photo(PhotoId(n / 2)).is_some_and(|p| p.rating == 5));
+    assert_eq!(copy.len(), cat.len());
+    // Copying the map entry by entry allocates a block per handful of photos (thousands here); the harness's own
+    // thread can allocate a few blocks meanwhile.
+    assert!(copied * 100 < n, "{copied} heap blocks to copy a catalog of {n} photos");
+    assert!(edited * 20 < n, "{edited} heap blocks for the first edit after a copy of {n} photos");
+}
diff --git a/crates/ui-egui/src/caches.rs b/crates/ui-egui/src/caches.rs
index f00934456..325d474a8 100644
--- a/crates/ui-egui/src/caches.rs
+++ b/crates/ui-egui/src/caches.rs
@@ -330,8 +330,8 @@ impl LiveCount {
         now: &str,
         ctx: &egui::Context,
     ) -> Option<usize> {
-        // (the copy shares the photos but still visits each one: about a tenth of a second per million photos, made
-        // once per count, and counts of a catalog that keeps changing rest between them)
+        // (cheap: the copy shares the photos a thousand at a time, and an edit while it is held copies the thousand it
+        // touches; counts of a catalog that keeps changing rest between them)
         let (copy, worker_ctx, worker_now) = (cat.clone(), ctx.clone(), now.to_string());
         #[cfg(test)]
         let (slow, fails, hold) = (self.slow, self.fails, self.hold.clone());
@@ -1093,7 +1093,7 @@ impl Caches {
         self.album_count_scans += 1;
         #[cfg(not(target_arch = "wasm32"))]
         {
-            // (cheap: the copy shares the photos)
+            // (cheap: the copy shares the photos a thousand at a time)
             let (copy, ctx, now) = (cat.clone(), ctx.clone(), relative.then(|| now.to_string()));
             let (tx, done) = std::sync::mpsc::channel();
             let spawned = std::thread::Builder::new().name("lc-album-counts".into()).spawn(move || {
```
