Review of claude/6792-fix at 93528fe16 (one commit on upstream main 47d9fef1b), for #6792

Verdict: NOT CLEAN (two medium findings: work needed at once on return is thrown away and shows a flash or a softer picture)

Findings
1. Medium: Before/After goes blank after a quick Detail -> grid -> Detail.
   crates/ui-egui/src/render.rs:1322 (leave_detail forgets Slot::Before, texture included).
   app.ui.before_after is kept across view changes (only the menu toggles it, menus/run.rs:1334-1350). Scenario: edit
   a photo, Side by Side (or Split, Top/Bottom, Original / backslash) on, press G then E. On main the Before texture
   stayed and showed at once. Now the Before pane (or the whole loupe in Original mode) is empty with "Rendering..."
   until a full Before render finishes, because an edited photo has no stand-in for Before (detail.rs:383-390, #2248).
   That is the flash the issue must avoid, plus a whole extra pipeline render per return. The PR's test and
   measurements never turned Before/After on.
   Fix: keep the Before (and Hover) textures; free only their stage caches and queued/pending jobs, as is done for
   Main (stages.remove for each, drop_queued/orphan for the pending job). Test: Side by Side, settle, grid, Detail,
   one step: Before texture present and current.
2. Medium: at 1:1 the camera's full-size JPEG is dropped, so the return shows a magnified soft render.
   crates/ui-egui/src/render.rs:1322 (QuickFull forgotten); used by detail.rs:1297-1323 and draw_camera_full
   (detail.rs:1333). Scenario: a raw with a usable embedded JPEG at 100 %, G then E. On main the Region window was
   already re-rendered on return, but the QuickFull texture covered it sharp at once. Now QuickFull must be decoded
   again (a full-size JPEG) and until then the whole-frame Main is shown magnified. The measurements used PNG
   fixtures, which have no camera JPEG, so this path was not measured. Fix: keep the QuickFull texture (it is the
   picture, like Main); drop only its queued request. If its memory (up to 96 MB) must go, say so and measure on a raw.
3. Low: finished look-ahead stand-ins are thrown away on every leave.
   crates/ui-egui/src/panels/detail.rs:198 -> look_ahead::clear -> Renderer::look_ahead(Vec::new()) -> settle_ahead
   removes finished QuickAhead textures (render.rs:1595-1596). Scenario: Detail, G, E, then Right arrow at once: the
   neighbour's stand-in is rebuilt and the step shows the thumbnail meanwhile; on main it was ready. The author lists
   it as a follow-up, but it is exactly the quick back-and-forth case. Fix: on leave drop only queued/pending
   look-ahead work (prefetches, QuickAhead jobs, ahead thumbnails), keep finished stand-ins inside their budget.

What is fine
- Every way of leaving goes through compare::prepare (docking.rs:1809), which runs each frame outside full screen;
  the per-frame cost is a few map lookups plus retain_prefetches over a small map.
- Full screen preview and the slideshow do not call prepare (app/frame.rs:746-779), so they keep the loupe's state;
  leaving full screen to the grid then frees it. Slideshow uses Slot::Slide, export its own path.
- Second window (Slot::Second / SecondTile), Compare and Reference (Compare(i), CompareRegion) and Survey use none
  of the freed slots; no other code requests Slot::Main (only detail.rs request_main). The histogram reads only
  Main's texture, which stays.
- Late jobs: the Main cache is removed from the map, so a running job fills its own Arc; Before/Hover/QuickFull lose
  their request (forget), so late results are dropped. retain_ahead_thumbnails/drop_queued also clear `requests`,
  so the grid can ask for the same thumbnails again (no stuck empty cell).
- Version numbers: none touched.

Nits
- docs/gpu-pipeline.md and docs/whats-new.md list "grid, Compare, Survey, Map, People": Reference is missing.
- On the GPU, dropping a stage cache returns its buffers to the device pool, which only trim_when_idle shrinks
  (render.rs:3027, 3 s idle). On wasm that trim is compiled out, so "never freed on the web" is only fixed for CPU
  stages; worth one line in the PR text.
- After an edit made outside Detail (Sync, a preset or paste from the grid), the return now re-renders with no stage
  cache. Probably small, but the measurement covered only an edit after return, with PNGs, not raws.

Out-of-scope follow-ups
- trim_when_idle is cfg(not(wasm32)) (render.rs:2995 on main): a photo left open in Detail on the web keeps its
  stages forever. Already listed by the author.

Checks run
- cargo fmt --all --check: clean.
- cargo test -p lightcraft-ui-egui --lib --release -- leaving_: 15 passed, including both new tests.
- Probe for finding 1 (not pushed; in_the_loupe, Side by Side, exposure edit, settle, ui.set photoGrid, step,
  ui.set detail, step): fails on the branch with Before texture absent and a Before render pending
  ("before_tex=false before_pending=true"). The same probe was not run on main (no time for a second release build).
- Findings 2 and 3 are from reading the code, not run.
Not run here: clippy, the revert run of the two new tests, the wasm check, the app on any platform, GPU.
