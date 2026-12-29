# bot-6997: the nine automatic review comments, judged on main 1e0230298

Read only. Judged on upstream main 1e0230298a46018e398925d763f10c7d7a4fe440 (claude/main-1229). No code was committed.
Scratch tests for 3 and 6 were run on that main (engine lib tests, RUST_TEST_THREADS=2, rustc 1.98.1) and then thrown away.
Not run: clippy, fmt, any other suite. Nothing was needed for 1, 2, 4, 5, 7, 8 and 9 beyond reading the code.

## Root cause
Two real ones. Claim 3: the background folder read builds each photo's ops when it reads the photo, but commits them only
when the job ends. At the end it checks only the photo it read, while the ops also write that photo's virtual copies.
Claim 6: the catalog does not record the file orientation that a photo's geometry was set against. So when a reload
brings in a file with a new EXIF orientation, nothing turns the develop geometry, which is stored in the shown frame.

## Verdicts
1. NOT REAL as harm, TOO SMALL (only a test). crates/engine/src/availability.rs:589 `released.lock().unwrap().recv()` has
   no time limit. A regression that probes on the calling thread would hang
   background_answers_from_the_cache_without_blocking (the test only drops `release` after the calls) instead of making
   it fail. CI's job timeout still catches it. Test-only; no user is affected.
2. NOT REAL. crates/engine/src/cmd/folder_metadata.rs:400-406: `self.probing.take()`, then on `Disconnected` it returns
   `Poll::Ready(Err(..))`. advance (:372-389) puts that photo under `failed` and moves `self.next` on. The worker is not
   started again for that photo.
3. REAL. Proved (scratch test below). See the issue text.
4. NOT REAL. crates/engine/src/cmd/xmp.rs:131: `Ok(_) if lookup != lookup_now` refuses the read. SidecarLookup
   (sidecar.rs:109-115) holds naming, owns_stem and region_frame, and lookups_in works them out from the current
   preferences and catalog, so a change of naming or owns_stem is noticed.
5. TOO SMALL. crates/engine/src/files/frame.rs:35 `vec![0u8; len]` allocates infallibly. It is capped at 512 MiB
   (MAX_FRAME_BYTES) and sits behind the memory work gate. The other path (read_open, read_file.rs:91) uses
   try_reserve_exact. A failed zeroed allocation of at most 512 MiB on a 64-bit system is very unlikely. If it did fail, the app
   would abort instead of showing an error, which breaks the never-crash rule. The fix is one line: try_reserve_exact,
   then resize, returning "file too large". It could go with any change to that file.
6. REAL. Proved (scratch test below). See the issue text.
7. TOO SMALL. crates/engine/src/sync.rs:1050: `probe?(path).ok()` takes a failed full probe as "unchanged". The sidecar has
   already been framed by the light probe of the file as it is now (read_sidecar -> framed, :1272). Harm needs two things
   at once: the file's content really changed, and its full read failed while the header read succeeded, for example a
   network share that drops mid-read. Then a crop or saved Upright is placed in the new frame while the catalog keeps the
   old size and hash. If the full read fails but nothing changed, the two frames are the same and nothing is wrong.
8. TOO SMALL. crates/engine/src/sync.rs:1392-1420 (apply_sidecars) never compares the file's stamp again before it commits
   the reload and the sidecar. Folder read (folder_metadata.rs:410-413) and Read Metadata from File (xmp.rs:137) both do.
   Harm needs the file to change a second time between the worker's probe and the commit. Held crops are already
   acknowledged only for the earlier stamp (sync.rs:95-110). Not tried. 7 and 8 have one cause: the sync sidecar path
   doesn't tie its probe to the file version it commits. A follow-up could reuse the folder read's stale check.
9. NOT REAL on main. ui-egui/src/app.rs:642 run_command calls check_interaction before run_ui_command, which is where
   metadata_read::command runs (menus/run.rs:654). `"interaction": 0` therefore gets "unknown interaction 0" and nothing
   starts (9c3d334e2, #7190). The only other caller of run_ui_command (lightroom_import.rs:572) does not reach this command.

## Proofs (scratch tests, not committed)
3: tests/folder_metadata.rs, a folder of a.jpg and b.jpg (each with a crop sidecar) plus a virtual copy of b.jpg. Camera
   "Acme One". b.jpg is replaced on disk by a 52x24 file with model "Two". `folder.readMetadata` runs with background: true
   and is pumped until b.jpg (read first) is done. Then `photo.setMeta {ids:[copy], title:"Mine"}` runs, and the pumps go
   on to the end. Result: the read reports no failure, the copy's camera is "Acme Two", and its title is "" again
   (assertion `title == "Mine"` failed). When the edit came before b.jpg was read, the title stayed "Mine".
6: tests_upright.rs, a 40x24 JPEG with EXIF orientation 1 and a sidecar with saved Upright (mode Auto, slot 1) is imported.
   The transform is the matrix placed in the Normal frame. The file is then rewritten with the same pixels and orientation
   6 (shown 24x40):
   - sidecar still only the crs fields, Read Metadata from File: placed in the new frame (correct);
   - our own sidecar saved first (Save Metadata to File), then Read Metadata from File: the transform is still the
     old-frame matrix, size 24x40;
   - photo.reload without a sidecar read: the same, the old-frame matrix with the new 24x40 content.
   The renderer applies a saved transform as it is (no new solve), so the keystone correction acts on the wrong axes.

## Issue text: 3
Title: A background folder read can undo edits made meanwhile to a virtual copy

What happens: Library > Read Metadata from Files for a folder (folder.readMetadata with background: true, pumped by
folder.metadataPump). One photo in the folder has a virtual copy, and its file was changed on disk (for example by another app
that rewrote it with another size and a corrected camera model). Read Metadata from File reloads changed content first,
and that reload also brings the copy's file-derived names up to date. After the job has read this photo, but before it ends
(other photos of the folder are still being read), edit the virtual copy: give it a title, keywords, a caption. When the job
ends, the copy's edit is gone. The job reports no failure, and the change is part of the single "Read Metadata from Files"
undo step.

Cause: crates/engine/src/cmd/folder_metadata.rs. advance (:372-388) calls read_sidecar -> Session::sidecar_packet_op
when a photo is read. When the content changed, that builds reload ops for the photo's whole same-file family
(sidecar.rs:2316-2320 -> convert.rs:1242-1261), including a full `SetMeta` for each virtual copy, copied from the copy as it
was then. The ops are kept in `self.reads` and committed only in finish (:476-488). finish checks only the photo that was
read (`unchanged_for_read(now, &r.photo)`), not the other photos its ops write. A develop edit to the copy can be lost the same
way through the lens ops (convert.rs:1077-1080).

Proposal: build the op when the job commits, as the single-photo read does (xmp.rs read_apply calls sidecar_packet_op at
apply time). Keep the packet and probe that the worker fetched in `Read`, and call sidecar_packet_op in finish on the
catalog as it is then. The ops then never carry a stale copy of any photo, and the existing check for the read photo stays as
it is.

## Issue text: 6
Title: After a file's EXIF orientation changes, a saved Upright correction is applied in the old frame

What happens: Import a photo whose sidecar holds a saved Upright correction (or set Upright and save metadata to file).
Another app then turns the file by changing its EXIF orientation, for example from 1 to 6. Run Photo > Reload from Disk, or
Read Metadata from File when the sidecar holds our own settings. The photo now shows in portrait, but its Upright
correction is the matrix for the landscape frame. The perspective correction is applied along the wrong axes, so the
photo is distorted instead of straightened. Only a sidecar with the other app's fields alone puts the correction in the new frame.

Cause: the catalog doesn't record which file orientation a photo's develop geometry was made against
(Session::known_frame, lib.rs:3505, knows it only from this session's probes). A reload (convert.rs content_op /
reload_ops_held, :721 and :1208) replaces the size and hash. Our own sidecar's settings are a full set
(sidecar.rs merge_develop, :651) that keeps `geometry.upright_transform` as written. Nothing turns geometry when the
file's orientation changes. Turning only happens for the photo's own Rotate or Flip (lib.rs:3582,
upright_transfer.rs:100-103). The same gap probably applies to the crop and to masks in the shown frame (not tested).

Proposal: when a reload's probe gives a frame orientation different from the one the photo's content had, turn the
develop geometry by the difference with the code that turns it for Rotate Left or Right. The old orientation comes from a
value recorded with the content in the catalog, or from the session's probe of the old content when there is no recorded
value. If neither is known, drop the saved matrix so the mode is solved again, as is already done when the frame is
unknown.
