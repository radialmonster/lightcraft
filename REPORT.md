# 6699: broken scratches lose their middle pieces to the parallel-family filter

Branch: claude/6699-fix
Head: 82faab2f3014fb558111b70dfeba8eb0e0f1dfd7
Base: 47d9fef1ba0863ad34ed246e7f08b36e9cc82767 (upstream/main)
Issue data: 6699 is not in issues.json; worked from the brief and the code.

## Recheck
No upstream/main commit changes drop_parallel_families (git log on crates/pipeline/src/film_dust.rs;
the last change to the file, fa80dc615, is elsewhere in it). Open PRs on storytold/lightcraft could
not be searched: this session's GitHub access covers only the fork. Check before opening.

## Root cause
drop_parallel_families (crates/pipeline/src/film_dust.rs, the `near` closure, old lines 1176-1185)
counted every stroke within reach (80 px times the radius) whose direction was within 15 degrees.
The other pieces of the same line pass both tests, so the middle pieces of a line broken into five or
more strokes, each with four collinear pieces in reach, were dropped as a "family".
Deeper look: those collinear pieces were also, by accident, what dropped the outer slats of a blind
whose inner slats the edge test had already refused. The filter only ever saw accepted findings, so
fixing the counting alone let those outer slats through (measured below). Both are fixed.

## What changed
- A neighbor is "beside" a stroke when its middle is more than two widths (4 x the larger radius) off
  the stroke's line and level with it (along-offset at most the two half-lengths).
- A stroke is in a family when it has four neighbors in all and at least two of them beside it. Pieces
  along the line still count toward the four, but never make a family alone, nor with one line
  beside (two broken scratches side by side stay; a third line makes a family).
- Strokes that analyze refuses for edge/busy-surround reasons now come back as
  Reject::Edge(Some(stroke)) and are passed to the filter as neighbors only (never dropped, never
  findings). Specks refused as edges carry None.
- docs/film-defects.md, step 3, describes the rule. No What's New line: the film defect command has none.

## How the limit was chosen (the detector's own tests, probes run in this session)
- Pieces of one dashed line (8 dashes, gaps 0.4 to 0.5 of the spacing, seeds 17-20, depth 0.5/0.7):
  middles within 0.9 px of each other's line at radius 1.0-1.14.
- Detected families: the railing test 18 px apart, text-like rows 13-15 px, the synthetic family test
  10 px, the refused-marks test 40 px, all at radius 1-1.5: at least 5 widths. Weaves 5-10 px apart are
  refused by the edge test before the family filter, so they never reach it.
- Two widths sits between the two with margin on both sides.
- Blinds (6 x 6 slat pieces, two seeds), pieces kept old -> new:
  16 px 0 -> 0, 22 px 5-6 -> 0, 26 px 0 -> 0, 30 px 0 -> 0 (all refused earlier), 40 px 0-1 -> 6-7.
  At 40 px the detector sees only the top two rows (the rest never become candidates or are refused):
  to the filter those are two broken lines side by side, the case kept on purpose. Without the
  refused-stroke neighbors, 22 px went to 9-14 kept, which is why that part is in.
- Dashed scratch, old -> new: 4 of 8 dashes found (4 dropped as parallel) -> 8 of 8, on every seed.

## Tests (RUST_TEST_THREADS=2)
New or extended in crates/pipeline/src/film_dust.rs:
- a_broken_scratch_keeps_its_middle_pieces (end to end, 8 dashes): FAILS on the old code (4 middle
  dashes dropped, skipped.parallel = 4).
- pieces_along_a_line_are_no_family (unit: one broken line, two side by side, three, strokes side by
  side): FAILS on the old code ("one broken line": 4 dropped).
- scene_structure_is_left_alone gains blinds 22 and 26 px apart and a staggered weave of short strokes;
  they pass on the new code. Blinds 22 px FAILS when the refused-stroke neighbors are taken out
  (9 pieces kept), and on the old code (5-6 kept).
Reverted runs: old film_dust.rs with the new tests -> 2 failed (above); new code with scene.extend
removed -> blinds 22 failed.

## Checks
Ran: cargo fmt; cargo clippy -p lightcraft-pipeline --all-targets -D warnings (clean);
cargo test -p lightcraft-pipeline --lib (639 passed, 3 ignored);
cargo test -p lightcraft-engine --lib film (37 passed).
cargo xtask layers (OK); cargo xtask wasm (OK, after adding the wasm32 target to this container).
cargo xtask ci --quick: fmt passed, then it stopped at clippy on the known drop_non_drop errors in
lightcraft-ui-egui test files (20 errors, all in ui-egui *_tests.rs / tests_*.rs, none in changed
code), so its test, assets and parity steps did not run.
Not run: the full workspace test suite, the ui-egui suite, the detector on real film scans (the six
frames the docs say the thresholds were fitted on are not available here).

## Follow-ups (not fixed here)
- crates/pipeline/src/film_dust.rs analyze, the stroke edge test (`e.flat < 0.85`): a scratch broken
  with gaps of about 10 px at 1 px half-width (gap 0.3 of the dash spacing in the probe) loses every
  dash: hysteresis joins the ridge into the gap, the path runs onto grain there, flat drops to
  0.67-0.71 and the dash is refused as an edge. Seen on 4 of 4 seeds.
- Same file, blinds 40 px apart on the test grain: rows below the second never became candidates
  (14 of 24 pieces analyzed). Not investigated.
- The filter's numbers (two widths, two beside of four) are fitted on synthetic scenes only; they
  should be checked on the real frames the other thresholds were fitted on.

## Comment for the issue (not posted)
not needed (fixed on the branch).

## Draft PR

Title: Keep the middle pieces of a broken scratch

Body:
Fixes #6699

The film defect detector drops a stroke when four strokes of nearly the same direction lie close by
(railings, text). It counted the other pieces of the same line as such neighbors, so a scratch or
hair broken into five or more strokes lost its middle pieces while its ends were healed.

A stroke now belongs to a family only when at least two of its four neighbors lie beside it: level
with it and more than two widths off its line. Pieces of one line lie within half a width of it in
the detector's tests; the families it detects (rails, slats, rows of marks) lie five widths apart or
more. Pieces along the line still count toward the four, so two broken scratches side by side are
kept and a third line makes a family.

Strokes refused as structure (busy surround, uneven flanks) now count as neighbors. Before, the outer
slats of a blind whose inner slats were refused were dropped only because their own pieces counted;
without this they would now be kept.

Tests: a dashed scratch of eight pieces is found whole (four middle pieces were dropped before); a
unit test for one, two and three broken lines and for strokes side by side; blinds at two spacings
and a staggered weave are still left alone. The first two fail on main; the 22 px blinds fail without
the refused-stroke neighbors.

Checks: fmt, clippy -D warnings (pipeline, all targets), pipeline lib tests, engine film tests,
layers, wasm check. Not run: ui-egui suite, real film scans.

## Diff
```diff
diff --git a/crates/pipeline/src/film_dust.rs b/crates/pipeline/src/film_dust.rs
index 0874cb747..0f46657ea 100644
--- a/crates/pipeline/src/film_dust.rs
+++ b/crates/pipeline/src/film_dust.rs
@@ -439,7 +439,8 @@ impl Dsu {
 enum Reject {
     Weak,
     Shape,
-    Edge,
+    /// With the stroke, when it is one: scene structure a family of parallel strokes may count.
+    Edge(Option<Finding>),
     Colored,
     Glow,
     Soft,
@@ -842,13 +843,13 @@ fn analyze(scan: &Scan<'_>, comp: &[Cand], th: &Thresholds) -> Result<Finding, R
         let smooth = e.activity <= (0.4 * e.depth).max(8.0 * sf);
         // (a speck inside busy structure is a highlight or a detail of the scene)
         if e.activity > 1.0 * e.depth.max(8.0 * sf) {
-            return Err(Reject::Edge);
+            return Err(Reject::Edge(None));
         }
         if !smooth && rise > th.rise.max(0.8 * r0) {
             return Err(Reject::Soft);
         }
         if e.flat < 0.62 || e.asym > 0.4 * e.depth + 2.0 * sf {
-            return Err(Reject::Edge);
+            return Err(Reject::Edge(None));
         }
         if !channels_neutral(scan, &e) {
             return Err(Reject::Colored);
@@ -928,7 +929,8 @@ fn analyze(scan: &Scan<'_>, comp: &[Cand], th: &Thresholds) -> Result<Finding, R
     }
     // (a line in a busy scene is a wire, a frame or a fold; a hair lies on a calm surround)
     if e.activity > (0.7 * e.depth).max(8.0 * sf) || e.flat < 0.85 || e.asym > 0.25 * e.depth + 2.0 * sf {
-        return Err(Reject::Edge);
+        let kind = if scratch { Kind::Scratch } else { Kind::Fiber };
+        return Err(Reject::Edge(Some(Finding { kind, points: pts, radius: (w / 2.0).max(0.7), strength: 0.0 })));
     }
     if !channels_neutral(scan, &e) {
         return Err(Reject::Colored);
@@ -1046,13 +1048,16 @@ pub fn detect_where(
     }
     let refused = refused_marks(groups.iter().zip(&results).filter(|(_, r)| r.is_err()).flat_map(|(g, _)| g));
     let refused: Vec<(f32, f32, f32)> = refused.collect();
-    let mut findings = Vec::new();
+    let (mut findings, mut scene) = (Vec::new(), Vec::new());
     for r in results {
         match r {
             Ok(f) => findings.push(f),
             Err(Reject::Weak) => skipped.weak += 1,
             Err(Reject::Shape) => skipped.shape += 1,
-            Err(Reject::Edge) => skipped.edge += 1,
+            Err(Reject::Edge(stroke)) => {
+                skipped.edge += 1;
+                scene.extend(stroke);
+            }
             Err(Reject::Colored) => skipped.colored += 1,
             Err(Reject::Glow) => skipped.glow += 1,
             Err(Reject::Soft) => skipped.soft += 1,
@@ -1061,7 +1066,7 @@ pub fn detect_where(
     }
     findings.sort_by(|a, b| b.strength.total_cmp(&a.strength));
     drop_repeats(&mut findings);
-    let families = drop_parallel_families(&mut findings, &mut skipped, cancel);
+    let families = drop_parallel_families(&mut findings, &scene, &mut skipped, cancel);
     let families = families.iter().flat_map(|f| f.points.iter().map(|q| (q.0, q.1, f.radius)));
     let refused = Discs::new(refused.into_iter().chain(families));
     let (findings, avoid, capped) = select(findings, opts.max_findings, cancel, accept);
@@ -1142,47 +1147,74 @@ fn drop_repeats(findings: &mut Vec<Finding>) {
     findings.retain(|f| seen.insert((f.radius.to_bits(), f.points.iter().map(|p| (p.0.to_bits(), p.1.to_bits())).collect())));
 }
 
-/// Strokes with four or more neighbors of nearly the same direction close by (railings, lines of
-/// text, grids) belong to the scene. Returns those taken out of `findings`.
-fn drop_parallel_families(findings: &mut Vec<Finding>, skipped: &mut Skipped, cancel: &AtomicBool) -> Vec<Finding> {
+/// Strokes with four or more neighbors of nearly the same direction close by, two of them beside it
+/// (railings, lines of text, grids, blinds), belong to the scene. Neighbors are the other findings and
+/// the `scene` strokes refused as structure, such as the inner slats of a blind. Returns those taken
+/// out of `findings`.
+///
+/// A neighbor is beside a stroke when it lies level with it and more than two widths off its line:
+/// the pieces of one broken scratch or hair lie along it, within half a width of its line, while the
+/// members of a family the detector sees (rails, slats, rows of marks) lie five widths apart or more.
+/// Pieces along the line count toward the four, but they make no family alone, nor with one line
+/// beside them, such as a second scratch.
+fn drop_parallel_families(findings: &mut Vec<Finding>, scene: &[Finding], skipped: &mut Skipped, cancel: &AtomicBool) -> Vec<Finding> {
     // how close: 40 widths, and at least 80 pixels, the side of a bucket. A stroke reads the buckets in its own reach and
-    // stops at the fourth neighbor, so the work follows the area the strokes cover, not the square of their number
+    // stops once it has a family, so the work follows the area the strokes cover, not the square of their number
     const BUCKET: f32 = 80.0;
     let reach = |radius: f32| BUCKET * radius.max(1.0);
     let bucket = |m: (f32, f32)| ((m.0 / BUCKET) as i32, (m.1 / BUCKET) as i32);
-    // the middle and the direction of each stroke
-    let info: Vec<Option<((f32, f32), f32)>> = findings
+    // the middle, the direction and half the length of each stroke, the scene's after the findings
+    let strokes: Vec<&Finding> = findings.iter().chain(scene).collect();
+    let info: Vec<Option<((f32, f32), f32, f32)>> = strokes
         .iter()
         .map(|f| {
             if f.kind == Kind::Speck || f.points.len() < 2 {
                 return None;
             }
             let (a, b) = (f.points[0], f.points[f.points.len() - 1]);
-            Some(((0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1)), (b.1 - a.1).atan2(b.0 - a.0).rem_euclid(std::f32::consts::PI)))
+            let ang = (b.1 - a.1).atan2(b.0 - a.0).rem_euclid(std::f32::consts::PI);
+            Some(((0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1)), ang, 0.5 * (b.0 - a.0).hypot(b.1 - a.1)))
         })
         .collect();
     let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
     for (i, o) in info.iter().enumerate() {
-        if let Some((m, _)) = o {
+        if let Some((m, ..)) = o {
             grid.entry(bucket(*m)).or_default().push(i);
         }
     }
     let in_family = |i: usize| {
-        let Some((m, ang)) = info[i] else { return false };
+        let Some((m, ang, half)) = info[i] else { return false };
         if cancel.load(Ordering::Relaxed) {
             return false;
         }
-        let reach = reach(findings[i].radius);
-        let near = |j: &&usize| {
-            info[**j].is_some_and(|(m2, ang2)| {
-                let d = (ang - ang2).abs();
-                let d = d.min(std::f32::consts::PI - d);
-                **j != i && (m.0 - m2.0).hypot(m.1 - m2.1) <= reach && d < 15f32.to_radians()
-            })
+        let radius = findings[i].radius;
+        let reach = reach(radius);
+        // `Some(beside)` for a neighbor
+        let neighbor = |j: usize| {
+            let (m2, ang2, half2) = info[j]?;
+            let d = (ang - ang2).abs();
+            let d = d.min(std::f32::consts::PI - d);
+            let (dx, dy) = (m2.0 - m.0, m2.1 - m.1);
+            if j == i || dx.hypot(dy) > reach || d >= 15f32.to_radians() {
+                return None;
+            }
+            // off the stroke's line, and level with it rather than further along
+            let (across, along) = ((dy * ang.cos() - dx * ang.sin()).abs(), (dx * ang.cos() + dy * ang.sin()).abs());
+            Some(across > 4.0 * radius.max(strokes[j].radius) && along <= half + half2)
         };
         let (n, (cx, cy)) = ((reach / BUCKET).ceil() as i32, bucket(m));
         let cells = (-n..=n).flat_map(|dy| (-n..=n).map(move |dx| (cx + dx, cy + dy)));
-        cells.filter_map(|c| grid.get(&c)).flatten().filter(near).nth(3).is_some()
+        let (mut all, mut beside) = (0usize, 0usize);
+        for j in cells.filter_map(|c| grid.get(&c)).flatten() {
+            if let Some(b) = neighbor(*j) {
+                all += 1;
+                beside += usize::from(b);
+                if all >= 4 && beside >= 2 {
+                    return true;
+                }
+            }
+        }
+        false
     };
     let family: Vec<bool> = (0..findings.len()).into_par_iter().map(in_family).collect();
     let (dropped, kept): (Vec<_>, Vec<_>) = std::mem::take(findings).into_iter().zip(family).partition(|(_, family)| *family);
@@ -1629,6 +1661,52 @@ mod tests {
             paint(&mut img, line(vec![(x, 70.0), (x + 6.0, 220.0)], 1.0), 0.5, ALL);
         }
         assert_eq!(found_near(&img, &|f| f.points[0].1 > 60.0), 0, "a railing");
+        // blinds: slats, each cut into pieces along its length by the cords (at the closer spacing the inner slats are
+        // refused as structure, and the outer ones are left with them as neighbors)
+        for apart in [22.0f32, 26.0] {
+            let mut img = grain(15);
+            paint(&mut img, disc(speck.0, speck.1, 3.0), 0.6, ALL);
+            for k in 0..6 {
+                let y = 80.0 + apart * k as f32;
+                for c in 0..6 {
+                    let x = 70.0 + 38.0 * c as f32;
+                    paint(&mut img, line(vec![(x, y), (x + 28.0, y + 1.0)], 1.0), 0.5, ALL);
+                }
+            }
+            assert_eq!(found_near(&img, &|f| f.points[0].1 > 60.0), 0, "blinds {apart} apart");
+        }
+        // a weave: short strokes in rows, every other row shifted
+        let mut img = grain(16);
+        paint(&mut img, disc(speck.0, speck.1, 3.0), 0.6, ALL);
+        for row in 0..6 {
+            for c in 0..7 {
+                let (x, y) = (80.0 + 30.0 * c as f32 + 15.0 * (row % 2) as f32, 90.0 + 15.0 * row as f32);
+                paint(&mut img, line(vec![(x, y), (x + 18.0, y)], 1.0), 0.5, ALL);
+            }
+        }
+        assert_eq!(found_near(&img, &|f| f.points[0].1 > 60.0), 0, "a weave");
+    }
+
+    /// A scratch broken into many pieces is found along its whole length, the middle pieces too: the
+    /// pieces of one line are no family of parallel strokes.
+    #[test]
+    fn a_broken_scratch_keeps_its_middle_pieces() {
+        let mut img = grain(17);
+        let (a, b) = ((20.0f32, 110.0f32), (300.0f32, 135.0f32));
+        let at = |t: f32| (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
+        // eight dashes with gaps between them, each closer to the next than a family's reach
+        let n = 8;
+        let dashes: Vec<(f32, f32)> = (0..n).map(|k| ((k as f32 + 0.2) / n as f32, (k as f32 + 0.8) / n as f32)).collect();
+        for (t0, t1) in &dashes {
+            paint(&mut img, line(vec![at(*t0), at(*t1)], 1.0), 0.5, ALL);
+        }
+        let found = run(&img, 50.0);
+        assert_eq!(found.skipped.parallel, 0, "{found:?}");
+        for (k, (t0, t1)) in dashes.iter().enumerate() {
+            let q = at(0.5 * (t0 + t1));
+            let on = found.findings.iter().any(|f| f.kind != Kind::Speck && dist_to(&f.points, q.0, q.1) < 3.0);
+            assert!(on, "dash {k} at {q:?}: {found:?}");
+        }
     }
 
     /// A higher sensitivity finds everything a lower one does.
@@ -1818,11 +1896,37 @@ mod tests {
             let far = (0..others).map(|i| stroke(1_000.0 + 200.0 * (i % 200) as f32, 1_000.0 + 200.0 * (i / 200) as f32, 1.5));
             let mut all: Vec<Finding> = far.chain(near.iter().cloned()).collect();
             let mut skipped = Skipped::default();
-            drop_parallel_families(&mut all, &mut skipped, &AtomicBool::new(false));
+            drop_parallel_families(&mut all, &[], &mut skipped, &AtomicBool::new(false));
             assert_eq!((all.len(), skipped.parallel), (others + 1, 6), "{others} others");
         }
     }
 
+    /// The pieces of one line, a little off it, are no family, nor are those of two lines side by side; the same strokes
+    /// side by side are, and so are the pieces of the outer slat of a blind with two slats beside it.
+    #[test]
+    fn pieces_along_a_line_are_no_family() {
+        let stroke = |x: f32, y: f32| Finding { kind: Kind::Scratch, points: vec![(x, y), (x + 24.0, y + 2.0)], radius: 1.0, strength: 2.0 };
+        let wobble = [0.5f32, -0.5, 0.3, -0.4, 0.5, -0.2, 0.4, -0.5];
+        // `rows` lines, `apart` pixels apart, each cut into eight pieces
+        let broken = |rows: usize, apart: f32| -> Vec<Finding> {
+            (0..rows)
+                .flat_map(|r| {
+                    wobble.iter().enumerate().map(move |(k, d)| stroke(100.0 + 30.0 * k as f32, 100.0 + apart * r as f32 + 2.5 * k as f32 + d))
+                })
+                .collect()
+        };
+        let dropped = |strokes: Vec<Finding>| {
+            let (mut all, mut skipped) = (strokes, Skipped::default());
+            drop_parallel_families(&mut all, &[], &mut skipped, &AtomicBool::new(false));
+            skipped.parallel
+        };
+        assert_eq!(dropped(broken(1, 0.0)), 0, "one broken line");
+        assert_eq!(dropped(broken(2, 20.0)), 0, "two broken lines side by side");
+        assert_eq!(dropped(broken(3, 20.0)), 24, "three: the slats of a blind");
+        let side_by_side: Vec<Finding> = wobble.iter().enumerate().map(|(k, d)| stroke(100.0 + d, 100.0 + 10.0 * k as f32)).collect();
+        assert_eq!(dropped(side_by_side), wobble.len(), "strokes side by side");
+    }
+
     /// Two candidates that settle on one mark are one finding, the stronger; a mark beside it or of another size stays.
     #[test]
     fn a_mark_found_twice_is_one_finding() {
diff --git a/docs/film-defects.md b/docs/film-defects.md
index 5ba04b286..cf437ccee 100644
--- a/docs/film-defects.md
+++ b/docs/film-defects.md
@@ -23,7 +23,10 @@ while the image is dye density with its own color. Its edges are sharp and it si
    defect's (the 20 to 80 % rise of its cross profile; a speck on a smooth surround may have a soft
    edge), when the surround farther out is brighter (the halo of a star or a highlight), when it lies
    in busy structure (the spread of the surround, for a speck and for the sides of a stroke), or when four
-   or more strokes of nearly the same direction lie close by (railings, text). Strokes are at most
+   or more strokes of nearly the same direction lie close by, two of them beside it (railings, text, blinds).
+   Beside means level with the stroke and more than two widths off its line: the pieces of one broken
+   scratch lie along it and do not make a family, nor do two broken scratches side by side, while strokes
+   refused as structure (such as the inner slats of a blind) count as neighbors. Strokes are at most
    0.05 mm wide, need 1.5 times the depth of a speck and cleaner flanks, and a straight one longer than
    2 mm has to run along the strip (within 6 degrees of the scan's long side, the way film scratches
    run), because longer straight lines in other directions are wires, rails and edges.
```
