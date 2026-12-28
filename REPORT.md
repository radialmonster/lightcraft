# Report: 7189-d2 (slot E, FIX) — STOPPED at check (a), no code changed

Base: claude/7189-d1 at 20ea00654 (unchanged). No branch claude/7189-d2 was pushed: the brief says to stop and change nothing when check (a) shows the hold would lose something from the sidecar, and it does.

## Root cause (why the decided hold loses sidecar settings)
Symptom it would cause: a raw that can now be decoded, with a Smart Preview made from its embedded preview, gets its sidecar read (Read Metadata from File, folder read, Synchronize Folder) and is held preview-only as decided. The person then follows the warning and Reloads. The photo is promoted, but its white balance is now wrong: it is not what the same read gives on main.
Why, step by step:
1. The sidecar's develop settings are parsed for the state the photo has after the reload ops: sidecar.rs:2313 `reloaded(p, id, &content)` then sidecar.rs:2314 `parsed(&base, ...)`, which ends in sidecar.rs:1672 `parse_sidecar_with(packet, Target::for_photo(photo), ...)`.
2. A held photo stays preview-only there (convert.rs:1239 `facts_for(..., held)` keeps `preview_only`, missing.rs:259-260), so `Target::for_photo` gives `Target::Rendered` (crs.rs:55-58: `!p.develops_raw()`).
3. On the rendered target a Kelvin white balance is turned into another value: crs.rs:475-480 (`Target::Rendered => rel.or_else(shifted).or(abs)`), and no `wb.scale = kelvin` is written (crs.rs:491, only for RawAbsolute/Any). On a raw target it is read as written with the Kelvin scale. The existing test crs/tests.rs:546-555 shows it: Custom 3578 K next to AsShot 3650 K gives ~6275 with no scale on Rendered, 3578 with scale "kelvin" on RawAbsolute.
4. The later Reload that promotes the photo never reads the sidecar again (no sidecar or XMP use in cmd/reload.rs) and does not convert develop white balance (convert.rs:1083 reload_wb_op only sets the source/as-shot white, SetSourceWb; content_facts_op convert.rs:737 only content facts).
5. After promotion the stored value has scale Legacy (develop settings.rs:709-713), which means Kelvin on a raw whose file has matrices (a DNG: 6275 K instead of 3578 K) and relative on a raw developed from a fitted look. A sidecar Kelvin without AsShot (the common case) gives `abs` with Legacy scale on Rendered: right on a DNG, but on a camera with measured matrices and no matrices in the file it becomes a relative shift, the colour error of issue #510.
Decision in code that makes it possible: sidecar settings are converted once, at read time, for the photo's decoding state at that moment (crs.rs `Target`), and nothing keeps the sidecar's raw form to convert again when the decoding state changes later. A hold that leaves the photo preview-only therefore fixes the settings to the rendered meaning for good.
Other symptoms of the same cause: any setting read through `Target` (white balance is the one that differs by target today; crs.rs:475-505 also decides "kept As Shot" and the skipped-field warning per target, so the report the person sees differs too).

## Checks (a), (b), (c)
- (a) FAILS as above: a held photo gets metadata, rating, label, keywords and the other settings, but its white balance is converted for the rendered state and stays so after Reload. That is a loss compared with main's promoting read.
- (b) Not needed after (a). Noted for whoever takes this on: all three paths call `sidecar_op_reloading` on the session thread (xmp.rs:141, folder_metadata.rs:459, sync.rs:1388); the question promotion_upgrade asks costs a few stat calls plus one Smart Preview load (`path.load()`, previews.rs:1875) per promotable preview-only photo, and could only be asked there unless each worker's probe carries it.
- (c) Not run (stopped before writing code). By reading: a held photo keeps its preview-only stamp (missing.rs:264 keep_stamp), so Recheck and Reload ask again and promote through promotion_upgrade.

## Options for a decision (not done)
1. Hold, and keep the sidecar's settings target-independent until promotion: parse the develop part for the SENSOR target (what the photo will be) and store it as a pending settings patch applied by the promotion, showing the rendered conversion meanwhile. Adds state; largest.
2. Hold, and make the later promotion re-read the sidecar when the hold was caused by a sidecar read (Reload already probes the file; the packet read is cheap). Simple, but a sidecar changed or removed in between gives other settings, and edits made while held would be overwritten.
3. Build the Smart Preview in each sidecar pipeline before the promotion (d1's "what is left"): no conversion problem, three worker pipelines plus the non-paced folder read (which has no worker).
4. Promote as on main but keep the preview-interpretation Smart Preview usable until a sensor one is built (promotion no longer makes it stop fitting). Changes the Smart Preview fitting rule; needs a design decision.
My recommendation: 3 for the paced/worker paths if worker builds are acceptable, otherwise 2 with the rule "re-read only if the sidecar is unchanged since the held read".

## Checks run
- Only reading and grep; an engine test build was started and stopped unfinished (no result). No fmt, clippy, tests or wasm check run, since no code changed.
- Open pull requests / the issue: not checked (no GitHub API access to storytold/lightcraft in this session, as in d1); `git ls-remote origin` shows no claude/report-7189-d2 or other 7189 branch than d1's.

## New issues
None beyond the above. d1's follow-up (disconnected chosen Smart Previews folder, previews.rs:1853) still stands.

## Body
Unchanged from claude/report-7189-d1 (Part of #7189): this step added nothing.
