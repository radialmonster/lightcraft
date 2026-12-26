# 6866: undo after a failed Subject search (stopped: needs a maintainer decision)

Base: storytold/lightcraft main c652b3c1184ce43b6fe732079e085d4a545ceb46. No fix branch was pushed: no code change was made.

## Reproduced
A scratch engine test (sam feature, background mode; not committed) added a waiting Subject mask as a step, changed its exposure as a second step, sent a failed Subject result through segment_poll, then undid once. After the undo the mask was back with its waiting component and the request map was empty: `masks=1 subjects=0`. The test failed on main as the issue describes.

## Root cause
The "waiting for Find Subject" state exists only in memory, in `Segmenter::subjects`, keyed by (photo, mask id, component index). Undo history, the catalog and virtual copies store only the develop settings. In those settings a waiting Subject or Background component is an Object with no clicks and no selection:
- crates/engine/src/cmd/masks.rs:127-131 makes the waiting component (never inverted while it waits).
- A plain Object mask waiting for its first click is stored the same way (crates/engine/src/cmd/masks.rs:705). The test an_undone_subject_request_never_fills_a_later_object_mask (segment.rs:1414) guards against mixing the two up.
- Background's inversion is kept only in the in-memory record (SubjectFill.invert, segment.rs:109-120).
- History steps hold full settings snapshots (Op::SetDevelop, crates/catalog/src/lib.rs:130).

So anything that brings back a snapshot or a copy of the settings can bring back a waiting component with no request:
- After a failure, drop_waiting (segment.rs:864-912) removes the component from the current settings only. Earlier steps still hold it. This is #6866.
- forget_stale_subject_requests (segment.rs:839-855, called after undo and redo at lib.rs:2210 and lib.rs:2352, and after commands at lib.rs:1367 and masks.rs:270) drops the record when undo takes the component away. Redo then brings the component back with no record. The fill step also removes the record (segment.rs:1124) before it commits, so undoing the fill brings back a waiting component that nothing fills. Both are #6276, which has the same cause.
- Restart and virtual copy: the component is saved or copied as an empty Object, and no request exists for it. It shows as an Object mask waiting for a click.
- Paste: pasting settings with a waiting component is refused with "Object mask … needs an include point" (segment/paste.rs:261). Nothing is left orphaned, but the message names the wrong kind of mask.
- Cancelled search: there is no way to cancel a Subject search. It has no cancellable activity, and the worker never supersedes Subject jobs (segment/worker.rs:400-406). Undoing Add Mask while it searches acts as the cancel, and it works. Redoing that step afterwards is the #6276 redo case.

## Why this needs a decision
The engine cannot tell from the settings alone which empty Object was waiting for a search, or whether it was a Background. A fix must either save that state in the settings or tie the request to history. Both change behaviour that maintainers set on purpose, and #6276 itself says "Fixing this needs a choice". Other background work never puts a waiting state into history: a Describe selection adds its mask when the result arrives; Object clicks land with their selection as one step; an AI-mask paste commits nothing until it finishes. A Subject search is the only kind that records a waiting component as a step of its own.

Options:
A. Save the waiting state with the mask: a waiting shape, or a field that also keeps Background's inversion. The engine asks again whenever a waiting component without a request shows up on the active photo. This covers undo, redo, restart, virtual copy and paste. It changes the format of saved edits, so it needs a schema or process decision.
B. Tie requests to history, engine only. Each undo entry records the waiting Subject requests of the state it restores. A result or a failure then rewrites the entries that hold that request: it fills or removes the component in each, as drop_waiting already does for the current settings without adding a step. Undo and redo reconnect requests still running. This keeps today's interface and file format. It rewrites past steps, and restart and virtual copy keep the empty Object.
C. Handle Subject the way Describe works: nothing goes into the settings until the subject is found, then the mask is added in one step. This is the simplest history model. But the mask can no longer be adjusted while it waits, which undoes part of the design from #4531 and #5582.

Recommendation: B. It matches the rule drop_waiting already follows ("the failed tile leaves nothing to undo or redo") and needs no format change. A can come later for restart and virtual copy.

## #6951
#6951 is in the same place: drop_waiting removes a component with `components.remove(comp)` (segment.rs:875) without running a command, so the armed eyedropper index is never moved. I did not take it on. Option B rewrites the component list in more places, so the stable component identity proposed in #6951 would help with it.

## Checks
Ran: the scratch reproduction above (cargo test -p lightcraft-engine --features sam --lib, RUST_TEST_THREADS=2). It failed on main as expected and was then removed.
Not run: fmt, clippy, the full test suite and the wasm check. No code changed.

## Follow-ups
- segment/paste.rs:261: pasting a photo whose Subject is still waiting reports "Object mask … needs an include point". The message should say the subject is still being found.
- Lens Blur's Find Subject (cmd/develop.rs:855, fill.invert None) keeps its waiting mask on failure. Undo and redo can orphan it the same way.

## Comment for #6866 (at most 120 words)
Reproduced on main c652b3c: after a failed search, undo brings back the waiting mask and no request exists for it. Same cause as #6276. The waiting state lives only in memory (Segmenter::subjects). Settings, history snapshots, the catalog and virtual copies store an empty Object, the same as a plain Object mask waiting for a click (cmd/masks.rs:127, :705), and Background's inversion is not stored. A fix needs a choice: save the waiting state with the mask (a format change, which also covers restart and virtual copy), or record requests in undo entries and let the result or failure rewrite those entries, as drop_waiting already does for the current settings. Recommending the second option. Not claiming.
