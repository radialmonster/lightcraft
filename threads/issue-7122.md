When you drag a Remove pin and undo with the keyboard while the button is still held, the rest of the drag can move a different spot.

**Why (read on main):** the drag remembers the spot by its position in the list, `Gesture::SpotMove { spot, source }` in `crates/ui-egui/src/panels/detail/retouch.rs`. Every frame it sends `spot.update` with that `index`. Nothing in `Session::undo_step` or in the drag handler ends the drag when the list changes.

**Scenario**
1. Add spots A, B and C. Delete A.
2. Drag C's pin (it is second in the list now) and keep the button held.
3. Press Ctrl+Z until the deletion of A is undone. The list is A, B, C again, and the second spot is B.
4. Keep moving the pointer: B moves, not C.

**Expected:** the drag ends, or goes on with the spot it started on.

**Suggested fix:** end the drag when an undo or redo runs, or when the spot at that index is no longer the one the drag last wrote. The same check would cover a spot list changed over the control channel during a drag. A test can start a drag, undo a deletion of an earlier spot, move the pointer and check that no other spot changed.

Found by reading the code; not reproduced in the app. I'm not claiming this, so it's open for anyone.
