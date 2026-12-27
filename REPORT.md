# Report 5582-d7 (PR #5582)

Branch: claude/5582-d7
Head: 2807f7f3f7ec82591bfc183f284fda7b835be120
Base: 782e0095d8182c167b59a39680ff0c1fba61237f (claude/5582-d6); no merge of main (git merge-tree of upstream/main and
this head: no conflict).
One commit on top of d6.

## Threads
- PRRT_kwDOU1ac_M7JQY8X (wanikhawar 12-27, P3, Alt changed during a live brush drag): fixed in d6 (re-routing
  every preview); this commit keeps that and fixes the two ways the d6 fix itself went wrong (review findings 1 and 2
  below): the preview a continue takes back is now the gesture's own, by its number and its one mask. The Alt tests
  run both with the number the panel now sends and with a bare `continue: true`. Reply: "Fixed in 2807f7f3f: each live
  preview is taken back and the stroke routed afresh, so Alt mid-drag decides the whole stroke; the preview is known
  by the stroke number the first send returns, so other senders' strokes are never taken back."
- Review d6 finding 1 (another sender's stroke taken back): true; fixed at the cause (below). Test:
  a_live_stroke_keeps_a_stroke_another_sender_put_on_another_mask (the review's probe 1, numbered and bare true).
- Review d6 finding 2 (an unrelated mask change doubles the preview): true; fixed at the cause. Test:
  a_live_stroke_after_a_change_to_another_mask_leaves_no_preview (the review's probe 2, numbered and bare true).
- Review d6 nit (three clones of every mask per send): gone with the cause; one mask is cloned twice per send.

REVIEW: d6 review findings 1 and 2 fixed with tests that fail without the fix; the line rule of d6 untouched.

## Root cause
Symptoms: (1) the user's next live preview takes back an agent's stroke on another mask and leaves the user's own
preview as an extra stroke; (2) after an AI result lands on another mask, the next preview adds the stroke again and
the earlier preview stays (an erase taken twice).
- Why (1): `continue` took back "the last brushStroke anybody sent" (crates/engine/src/cmd/masks.rs at d6:502,
  `s.live_stroke` one slot, overwritten by every send at :570, also the agent's).
- Why (2): the record was recognised by equality of the photo's whole mask list (:502 `l.after == current`), so any
  change to any mask made it unrecognisable.
- The one decision under both: the record of a preview had no identity. It was not tied to who made it (the
  gesture) nor to what it touched (one mask), so "my previous preview" was derived from session state that every
  sender and every background result writes. Stop: below this is the plain placement of a stroke, which is right.
- Other symptoms of the same cause (found by reading, now tested): two agents painting live at once take back each
  other's previews; a continue restored every mask of the photo (a stroke on mask B undone by A's continue even
  when nobody had changed A); the cost nit (whole lists cloned and compared per send).
- Earlier rounds: d5/d6 each derived "which stroke is mine" from current state (d5: the brush's last stroke, d6: the
  last record + whole list). What they had in common: no identity for a gesture. The fix gives it one owner: the
  number the first send returns, held by the client, naming one record of one mask.
- Fix: every mask.brushStroke returns `stroke: n` and keeps a record {n, photo, the mask before, whether the stroke
  made it, the mask after} (at most 8 kept). `continue: n` takes back record n only: that one mask is restored (or
  removed again when the preview made it, and made again in the same place with the same id when the stroke still
  goes there), only when it still equals the record's `after`; no other mask is written. The stroke is then routed
  by the ordinary code. A plain stroke from another sender gets its own record and leaves others alone. The panel
  keeps the number in its gesture (Gesture::Brush live) and sends it back.
- Simpler designs weighed: (a) the interaction serial as the identity: the session has one interaction, a second
  begin ends the first, and commands without the serial (an agent's plain stroke) can't be told from the gesture's
  first send, so two agents and an agent beside the user fail; the returned number has none of that. (b) Taking the
  preview's strokes out of the mask surgically when someone else also changed that mask: needs to undo
  append_component's inversion-boundary move exactly; not done (see below what happens instead).
- Size: about 77 added / 26 removed code lines (comments not counted) in engine and panel; above 60 because of the
  bare `true` path kept for released clients (5 lines), remaking a made mask in place with its id (8 lines), the
  bounded record list and the number check.

## Cases the brief asks about
- Another sender on the same mask between two previews: nothing of theirs goes. The mask no longer equals the
  preview's `after`, so the preview can't be taken back without taking theirs: it stays as placed, and the stroke is
  placed as new (its later previews take back only that one). For an erase the overlap of the old preview and the
  new stroke is taken twice; the alternative (surgical removal) is (b) above. Test:
  a_live_stroke_keeps_a_stroke_another_sender_put_on_its_mask.
- Another sender on another mask: untouched; the preview is taken back as usual (probe 1 test).
- An AI result landing on another mask: as above (probe 2 test). On this mask: as "another sender on the same mask"
  (same equality check; not a separate test).
- mask.select between sends: the preview leaves the old mask, which is restored exactly; the stroke goes to the newly
  selected one; a mask the preview made is removed. Tests: a_live_stroke_moves_when_another_mask_is_selected,
  a_live_stroke_that_made_its_mask_makes_it_once.
- An undo between sends: the mask no longer equals `after` (or is gone); placed as new, nothing doubled since undo
  removed the preview. Test: a_live_stroke_after_another_change_is_added_as_new.
- A photo switch between sends: the first photo is not touched (its preview stays); the stroke is placed on the
  photo now active as new. Test: a_live_stroke_after_a_photo_switch_is_placed_anew.
- Two agents both sending continue: each with its number takes back only its own. With bare `true` on two masks also
  right (keyed by target mask); on the same mask bare `true` can't tell them apart (as main). Test:
  two_live_strokes_at_once_each_take_back_their_own.
- A client sending continue without having begun: bare `true` with no stroke sent to that mask in this session adds
  the stroke as new. Main replaced the last stroke of the mask's brush; not kept, because that stroke is someone's
  committed stroke, the very fault of finding 1. A released client that does send a first stroke then `true` gets
  what main gave it (the stroke sent last to that mask is replaced), plus the d6 re-routing. A number never given
  (0, past the last, a string) is refused and nothing changes. Test: a_continue_with_no_preview_never_takes_another_stroke.
- A gesture that ends without a release: its record stays until 8 newer strokes push it out; a later continue with
  its number takes it back only if its mask is still as left, else places as new (same test, eviction part).

## Neighbour list
- mask.brushStroke continue senders: the masks panel live_stroke and release (changed: send the number), control
  channel and MCP (same command, covered; the result gains `stroke`), lensBlur.brushStroke (own command, not
  affected), spots/healing (no continue, not affected).
- Session record: Session.live_strokes / live_stroke_serial (changed); per session, so per library window; a library
  switch makes a new session (not affected).
- Undo/redo and interactions: the panel's interaction folds all previews into one step (covered, Alt tests undo).
- Lens Blur focus_mask: masks_edit keeps the focus when the mask still exists after the closure; a made mask removed
  and remade in one closure keeps its id (covered).
- Mask limit / appliedMasks: computed after the edit as before (not affected).
- Catalog format, XMP, presets, copy/paste/sync, web wire: the record is session memory only, nothing saved (not
  affected). GPU/CPU renderers: not affected (only routing of strokes).
- Failure part way: a refused edit leaves the record list unchanged (the record is replaced only after success).

## Regression pass (what this commit changes vs d6, and vs main)
- `continue: n` (number): new. Before: a number was read as not-continue (bool_or) and the stroke added as new.
- `continue: true`: d6 took the session's last record if the whole list matched; now the last record on the mask the
  stroke goes to, if that mask matches. Differs: another mask's stroke between sends (kept now, intended); another
  mask changed (taken back now, intended); mask.select between bare-true sends: d6 moved the stroke, now the old
  preview stays and the stroke is added to the new mask (main replaced that mask's last stroke; the panel sends
  numbers, so only bare-true clients see this).
- `continue` given a string or 0: now an error (was: a new stroke).
- Result: adds `stroke`.
- A made mask remade keeps its id and place even when another mask was added meanwhile (d6 then did not restore).
- Outside reader's pass: no UI-thread wait; the UI test drives frames, no sleeps. Records are bounded (8). No panic
  paths (get/position, saturating serial).

## Tests (fail without the fix)
New engine tests (crates/engine/src/tests/mask_geometry.rs): the seven named above plus the Alt test
a_live_stroke_goes_where_its_mode_now_sends_it now run numbered and bare. New ui-egui test
an_agents_stroke_during_a_live_stroke_stays (a real drag, an agent's stroke on another mask mid-drag, release).
- Reverted (d6 engine with the new tests): 9 of 10 engine tests fail (most because d6 gives no `stroke`; the bare-true
  probes failed at d6 in the review); a_live_stroke_after_another_change_is_added_as_new passes on both, as before.
- Half-right versions tried, each fails a test: no "still as left" check (restores by id only): the same-mask test
  fails (their stroke lost); a number looked up as "the latest record" instead of its own: three tests fail
  (another mask, same mask, two agents); a made mask not removed: the made-mask test fails.
- Not run reverted: the ui-egui test (a build of that crate takes about 25 minutes here).

## Checks
Run (RUST_TEST_THREADS=2, at the head):
- cargo fmt --all -- --check: pass.
- cargo clippy -p lightcraft-engine -p lightcraft-mcp --all-targets -- -D warnings: pass. cargo clippy -p
  lightcraft-ui-egui (lib) -- -D warnings: pass. With --all-targets ui-egui fails only in test files this change does
  not touch (std::mem::drop on non-Drop values, one cognitive complexity; same as the d6 report); none in masking.rs
  or the panel files.
- cargo test -p lightcraft-engine --lib -- mask brush stroke undo: 324 passed.
- cargo test -p lightcraft-ui-egui --lib -- tests::masking brush: 212 passed, 1 ignored.
- cargo test -p lightcraft-mcp: 114 + 8 passed, 1 ignored.
- cargo xtask wasm: pass (after adding the wasm32 target; warnings only, none in changed lines).
- Mutation and revert runs as listed under Tests.
Not run: cargo xtask ci / ci --quick, layers, parity, assets, the full engine and ui-egui suites, GPU equivalence
(no change to renderers), benchmarks, Windows/macOS, the ui-egui test reverted.

## Follow-ups
- XMP sidecars read by an older build compound erase lines and drop accumulate (from the d6 review; out of scope).
- An agent's mask.add or a stroke with an unknown id changes the session's selected mask, so a user's live stroke
  then routes there (session-wide active_mask; main has it too). crates/engine/src/cmd/masks.rs masks_edit `*active`.

## Draft PR body
Fixes #2677

## What was wrong
A mask's Invert was applied once, after every component. So a shape added after Invert combined with the selection
before the inversion: Add, Subtract and Intersect acted on what you no longer saw, and brush strokes after Invert
went into a brush that the inversion then reversed.

## What this changes
- Invert between components. A mask stores where Invert sits between its components (`Mask.inverted_prefixes`),
  and the CPU and GPU renderers complement the coverage built so far at those points. Shapes added after Invert
  combine with the visible selection. Duplicating or removing a component keeps the boundaries in step; imported
  values are cut back to valid positions.
- Brush strokes go into the visible selection. Paint grows what you see and erase takes from it, whatever
  inversions lie under the brush. A stroke that would land in a brush under an inversion starts a new brush past
  it (Add for paint, Subtract for erase). A brush the user made keeps working as before.
- Soft erases add up. An erase on a shape mask is stored as paint in a Subtract brush, marked so that its coverage
  adds up (`BrushStroke.accumulate`), so separate soft erases over one spot keep taking from it.
- A Shift-click line counts once. A tapered Shift-click line is cut into overlapping pieces. Every piece after the
  first is marked (`BrushStroke.joins_previous`), and the renderers take the line's pieces by their maximum and
  combine the line with its brush once, by its rule. This holds for every brush.
- Live strokes follow Alt. While a stroke is painted live, every preview takes the previous one back and places
  the stroke where it now belongs. Pressing or releasing Alt mid-stroke changes the whole stroke between paint and
  erase, and no brush or mask from an earlier preview is left behind. The gesture stays one undo step.
- A live stroke takes back only its own preview. The preview is known by a number the first send returns and by the
  one mask it went into. Strokes that another sender (an agent on the control channel or MCP) places meanwhile, and
  AI results that land on other masks, stay as they are.
- An inverted mask with no shapes selects the whole photo, and renders that way. Masks saved by earlier versions
  with Invert and no shapes still render as before.
- A failed Find Subject request removes only a mask made for it.
- A radial added with Invert through `mask.addComponent` is inverted once, not twice.
- Preset masks that differ only in whether a stroke started a brush count as the same mask.

## Compatibility
- Libraries this build saves use catalog format 36, which earlier builds refuse to open. Edits that carry an Invert
  between a mask's components, an erase whose coverage adds up, or a Shift-click erase line wait until that upgrade
  is written. Plain strokes, including Shift-click paint lines, save as before.
- Saved strokes render exactly as before. Only new erase lines and new edits that use the features above render
  differently.
- No render cache or look version changes.

## Automation
- `mask.brushStroke` answers with a `stroke` number. Sending the growing stroke again with `continue` set to that
  number takes back that stroke's last version: only from the mask it went into, and only while that mask is as it
  left it (a mask it made is removed again). The stroke then goes where erase and the selected mask now send it. If
  something else changed that mask in between, the earlier version stays and the stroke is placed as a new one.
- `continue: true` still works and takes back the last stroke sent to the mask the stroke goes to. With nothing sent
  to that mask, the stroke is added as new and no earlier stroke is replaced. A number that was never given is
  refused.
- `docs/control-protocol.md` describes the inversion boundaries, stroke routing, lines and live strokes.

## Tests
- Develop, pipeline, engine and catalog tests for boundaries, routing, accumulating erases, the line rule (a
  shape mask and a user's brush, CPU), unmarked strokes rendering bit for bit as before, the format 36 guard and
  fixture, and live strokes with Alt changed once, twice and three times, then undo.
- Engine tests for live strokes beside other senders: a stroke on another mask or on the same mask, a change to
  another mask, another mask selected, a photo switch, two senders at once, a continue with nothing to continue.
- UI tests drag a live stroke on a shape mask and change Alt mid-drag, and send an agent's stroke mid-drag.
- GPU equivalence cases for inverted masks, accumulating erases and erase lines in a user's brush. They skip here
  without a GPU.

## Checks
fmt, clippy -D warnings (engine, mcp, ui-egui library), the engine mask, brush, stroke and undo tests, the ui-egui masking and brush tests, the mcp tests and the wasm check ran and pass. GPU equivalence tests skip without a GPU here; cargo xtask ci was not run.
