LightCraft overlap audit · laneC

All 17 radialmonster heads merge individually into f888da8e13f2d09be1824198a5b5868cb3c1b1a2. Combining them gives 14 textual collisions in 136 pairs plus a clean merge with missing fields (#5573/#5576). Resolve the two competing V19 meanings before publishing either.

PASS 699/699 open heads fetched and compared to main. PASS 3,362 pair checks with git merge-tree including shared paths, our entire set and extra cross-file checks. Rust syntax and shader scans narrowed shared declarations, then I checked hunks, callers and complete literals. 529 other heads already conflict with main. I simulated keeping each side of those conflicts separately. 453 pairs conflict with PR-side resolutions, 217 also with main-side resolutions. Only 27 involve two heads currently clean on main.

A means duplicate or partial duplicate, B interacting behavior. The file lists give textual conflicts by PR number. B pairs absent from those lists merge textually. Remaining listed pairs are C. Rebase after the other lands and retain both edits. A question mark means the hunk disappears with main-side resolution, so check again after that PR rebases. Internal pairs appear once. Paths omit crates, src and .rs, and ui means ui-egui. No code changes, builds, GitHub comments or PR edits. Static findings only. No provenance exclusions encountered. PASS git diff --check. Report only on radialmonster/lightcraft scratch/report-laneC.

#5576 Rename recovery (4ec97e353)
A #2914 writes move intents and #3119/#2915 recover them. These older October branches conflict with main in 2, 51 and 59 files respectively. Keep #5576 for current rollback, shared sidecars and Undo. Port their reporting and background support onto one journal, never replay two.
B #5293 validate XMP ownership before recording, then guard forward and compensating moves. #3421 refresh moved sidecars after repairing inverse names. #5225 flush catalog before clearing intent or publishing sync. #5128 recover paths before Local cleanup. #5065/#2751/#1925/#2884 preserve verified cross-drive copies, ordered folder reversal and cancellation boundaries. #3744 keep access checks on retries.
engine/lib apply_with_files — 5293,5065,4743,4742,3964,3944,3421,3119?,2915?,2914,2751?,2211
engine/rename exports — 5293,2914,2751?,1925
engine/rename/plan plan execution — 5293,3744,3119,2915,2914,2884,2211,1925
engine/Cargo.toml target dependencies — 5233,3748?,2943?,2934?,2931?,2927?,1612?,1611?,1610?,1609?,1608?,1607?
engine/library open/flush — 5225,5128,3119,2915,1551,1400,1303,1075,1054,1043,1034,1025,1004,870,856,841,818
engine/tests/move_to_share failure tests — 5065
Cargo.lock rustix — 4997,4973,3268,2943,2934,2931,2927
engine/rename/fs copy/respell — 3744,2211
Cargo.toml rustix — 3725
engine/rename/moves sidecar state — 3119?,2915?

#5573 Album navigation (0cfb25d07)
B #5576 merges cleanly but merged engine/tests/filesystem_history lines 866 and 915 need album_selection: None. #5225 library_sync:265 also needs that field and stem_shares. #3093 restore filter before visible selection. #3939 capture order inside the shared commit path. #2943/#2934/#2931/#2927/#5065/#2751 keep selection with partial file Undo. Update complete UndoEntry literals including #2305/#3285/#3315/#3316/#3317 and the #4099/#4100/#4103 stack. #4937 use displayed custom order.
engine/lib commit/UndoEntry — 5065?,4743,4742,3964,3944,3939,3317?,3316?,3315?,3285?,3119,3093,2943,2934,2931,2927,2915,2914,2884,2751?,2479,2477,2305?,2211,1925,1303,1226,1075,1054,1043,1034,1025,1004,870,856,776?
engine/tests/filesystem_history history literals — 5065?,4743,3964,3944,3317?,3316?,3315?,3285?
engine/tests/persist Undo fixtures — 5065?,4743,3964,3944,3317?,3316?,3315?,3285?,2211?,1303?,800?
ui/panels/right/red_eye_controls_flow_tests debug expectation — 4743,3964,3944

#5572 Auto measurement (fcff35bfb)
B #4880 inserts Auto Fix beside tests. Pass its corrected settings to auto_tone once so the new measurement includes WB without doubling it.
pipeline/auto test boundary — 4880

#5570 Busy MCP (37341ff8e)
B #4833 move refusal into the new CLI handler. #3744 preserve scoped library opening and send exactly one initialization error on failure.
lightcraft-cli/main library_error/open — 4833,3744,3119,2915

#5569 Recently Deleted (b5d1b37f2)
B #5292 derive copied paths and count from one deduplicated survivor-filtered set. Recheck before confirmation. #2943/#2934/#2931 exclude surviving references from physical trash operations too.
engine/cmd/library/specs filesKept — 5292,3744?,3725?,3363?,3294?,3115?,3108?,3107?,3106?,2943?,2934?,2931?,1153?
engine/tests/import result — 5292
ui/dialogs count — 5292
ui/dialogs/confirm confirmation — 5292,2897?,2752?
engine/export path helper — 4719?,4515?,4514?,2822?,2463?,1704?

#5568 Banded finish (b5bdeb183)
B #5553 check grid completion for every band before publication. Keep global row coordinates separate from binding offsets. #5567 unify prepare_cpu and prepare_stages, sharing masks and cached samples. #5439 pass cached whole-frame bright_key into both finish paths. #2598 retain signed NR through CPU preparation. #1390/#1240 distinguish window origin from storage offset and retain texture fallback. #3116 preserve alpha. #4053/#2111 forward mask terms per band. #5100/#4498/#1349 keep neighborhood work whole-frame. #1147 reuse validated masks.
pipeline/lib render_impl — 5567,5439,5100,4498,4103,4100,3116,2598,1390,1349,1226?,1147,644?
gpu/params band fields — 5553,1390,1226?
gpu/render dispatch/readback — 5553,5439,4103,4100,4053,3116?,2111,1390,1349,1240?,1226?,818
gpu/wgsl/finish.wgsl row offset — 5553,1390
gpu/tests/it/fallback binding test — 818
docs/gpu-pipeline.md limits — 818

#5567 Targeted colour (bbd8b104d)
B #5439 use one frame key in diagnostic and final renders. #2598 sample after signed filtering. #5557/#5563 keep tone changes before the correct sampling stop. #4081/#4084/#4099/#4100/#4103 use actual mixer input and band definitions. #4053 distinguish local and global Point Color. #3664 evaluate updated curves before sampling. #1390/#1147 preserve window coordinates and mask cache. #5100/#4498/#1349 share the updated preparation path.
pipeline/lib render_impl — 5439,5100,4498,4103,4100,3116,2598,1390,1349,1226?,1147,644?
engine/cmd/color targeted hue — 4103,4100,4099,4084,4081,4053,3664,1226
engine/tests/color mixer tests — 4103,4100,4099,4084,4081
pipeline/finish stage stops — 4053?,2111?,1953?,1390?,1226?,1059

#5565 Rotation pointer (7ca11aa3e)
B #4441 share the native rotation cursor with radial masks. #3215 apply reduced transparency when generating the bitmap and invalidate it on preference changes.
ui/panels/detail/crop rotate_cursor — 4441,3215,818?
ui/headless view fields — 2877?,2875?

#5563 V21 HDR Whites (5002bc92f)
B #5557 shape output luminance once then constrain chroma against that result on CPU and GPU. #5439/#2598 retain their earlier gates and replace placeholder fallback tests. #5148 preserve separate RGB profile curves and define HDR behavior there explicitly. #4099/#4100/#4103 keep profile and exposure ordering. #3266 avoid applying Whites twice.
develop/settings Process — 5557,5439,4698?,3266?,2598,1953?,1349?,1226?
gpu/params uniforms — 5557,1226?,818?
gpu/wgsl/finish.wgsl tone — 5557,5148,4103,4100,4099
pipeline/finish tone/grain — 5557,5439,5148,4698,4103,4100,4099,3407,3339?,3266?,2598,2445?,1953,1349?,1226?
pipeline/tests_grain versions — 5557,5439,4698?,3266?,2598,1349?
docs/process-versions.md wire values — 5557,5439,4698?,4103,4100,4099,4084,4081,3407?,3266?,2598,1953?,1349?,1226?,980?

#5562 Find Missing (7fc281545)
B #4836/#4701 pass Session instead of Catalog, distinguish chosen paths from worker results. #5131 preserve revision when narrowing candidates. #5128 validate before removing Local records. #3748 recheck original and copies together. #5300/#2211/#2477/#2479 preserve hash kind and reverify deferred hashes. #3969 read metadata only for accepted matches. #1231/#1209 adapt FoundFile literals. Older #4099/#4100/#4103 fixtures need snapshots.
engine/cmd/missing plan/commit — 5128,4701,3748,2479?,2477?,2211,1231,1209
engine/tests/import relink tests — 3748
ui/menus/run worker — 3748,2211

#5558 CRW balance (118dc5ee0)
B #5560/#5153 also claim render version 94. Allocate a fresh version per independently shipped change, including older source bumps below. #4271 keep balanced_with separate from wb_estimated in all constructors. #4884 carry estimate provenance through ICC application. #3097 retain CR3 white handling with the new decode signature.
engine/media/source render version — 5560,5153,5019?,4975?,4498?,3902?,3796?,3109?,3097?,2367?,2188?,1206?,1115?,784?
engine/camera_preview/colour ColorData — 4271
merge/output ColorData — 4271
raw/dcp profile copy — 4271
raw/dcp_legacy_tests fixtures — 4271
raw/lib ColorData — 4271
engine/smart source version — 3616?,270?
raw/convert decode — 3097
docs/camera-preview-colour.md coverage — 1226?,270?

#5557 V20 chroma (d2abdd231)
B #5439/#2598 preserve prior processes and their wire values. #5148 constrain fitted chroma only on the luminance path. #4099/#4100/#4103/#3407 keep curve and toe decisions consistent across CPU and shader.
develop/settings Process — 5439,4698?,3266?,2598,1953?,1349?,1226?
pipeline/finish tone/grain — 5439,5148,4698?,4103,4100,4099,3792?,3621?,3407,3339?,3266,2598,2445?,1953?,1349?,1226?
pipeline/tests_grain versions — 5439,4698?,3266?,2598,1349?
docs/process-versions.md wire values — 5439,4698?,4103,4100,4099,4084,4081,3407?,3266?,2598,1953?,1349?,1226?,980?
gpu/wgsl/finish.wgsl chroma — 5148,4103,4100,4099,3407,1953
docs/parity-checklist.md coverage — 3761,2326
gpu/params uniforms — 1226?,818?

#5553 GPU completeness (926f4bee9)
B #5439 validate source before cached planning. #2598 register both kernels and defer signed-stage cache insertion until completion. #4053/#2111/#1390/#818 pass completion counts through every finish_block caller. #1147 publish masks only on success.
gpu/render validation/cache — 5439,4053,3116?,2598,2111,1390,1349?,1240?,1226?,1147,818?
gpu/tests/it/equivalence test insertion — 5148,5100,4498,3792,3621
gpu/params finish_block — 4053?,3266?,2111?,1390,1226?,818?
gpu/tests/it/fallback failure test — 4053
gpu/ctx kernels — 2598
gpu/wgsl/map.wgsl WB — 2598
gpu/wgsl/finish.wgsl dispatch guard — 1390

#5439 V19 Highlights and Blacks (c4a4f1c27)
A #4100 (November 11) and its #4103 descendant already address fixed Highlights thresholds with exposure-shifted frame range. #4100 is older and stacked. #5439 is current and adds RAW Blacks. Keep ours, compare their range against the bright-key ramp, port useful tests and retire the overlapping part. Never apply both.
B #2598 also assigns V19. If neither has shipped, merge both under one agreed V19 before release. Otherwise preserve the shipped meaning and assign the other a new version. #3266/#3407 reconcile tonal weights and toe lift with post-map Blacks. #1390/#3985/#3986/#3987 use whole-frame statistics across windows and negative conversion. #1147 separate proxy and mask invalidation. #3621/#3792/#4698/#818 update FinishParamsInput literals.
docs/whats-new.md release entries — 5300?,5060?,4990?,4937?,4920?,4836?,4744?,4709?,4698?,4515?,4514?,4442?,4377?,4376?,4370?,4369?,4366?,4363?,4362?,4359?,4283?,4223?,4192?,4108?,4096?,4046?,4034?,3945?,3935?,3902?,3895?,3892?,3889?,3879?,3835?,3745?,3683?,3593?,3581?,3578?,3543?,3507?,3504?,3502?,3493?,3483?,3476?,3470?,3466?,3395?,3387?,3361?,3343?,3339?,3308?,3294?,3266?,3259?,3257?,3255?,3243?,3227?,3223?,3218?,3215?,3204?,3166?,3157?,3156?,3119?,3109?,3093?,2943?,2941?,2934?,2931?,2915?,2892?,2891?,2822?,2390?,2388?,2358?,2283?,2030?,2010?,1953?,1933?,1674?,1635?,1422?,1420?,1415?,1349?,1156?,931?,768?
pipeline/lib plan/cache — 5100,2463?,1390,1382?,1226?,644,270?
develop/settings Process — 4698?,3266?,2598,1953?,1349?,1226?
pipeline/finish tone — 4698?,4103,4100,4099,3266,1349?,1226?,818?,644?
pipeline/tests_grain versions — 4698?,3266?,1349?
docs/process-versions.md wire values — 4698?,4103,4100,4099,4084,4081,3407?,3266?,2598,1953?,1349?,1226?,980?
pipeline/local frame context — 4498,4103,4100,3987,3986,3985,1390,1147
gpu/render finish inputs — 4103,4100,1390
gpu/wgsl/finish.wgsl ramp — 4103,4100,3266
pipeline/curve_input bright_key — 4103,4100
pipeline/light_v3 Blacks — 4103,4100,4099,3266?,1349?
docs/parity-checklist.md coverage — 4103,4100,4099,4084,4081,3543?,3507?,3504?,3502?,3483?,3447?,3407?,3344?,3266?,3257?,3223?,3092?,2855?,2326?,2310?,2259?,2222?,1953?,1828?,1732?,1551?,1418?,1382?,1342?,1332?,1240?,1231?,1226?,1168?,1072?,980?,955?
gpu/params uniforms — 3266
gpu/lib run — 1240?,818?

#2598 Signed RAW noise (afc499937)
B #3864 preserve signed input through optimized joint NR. #1349 order luminance and colour filters before final clamp. #4163/#2390/#2367/#1390 retain signed samples in retouch sources and window caches. #5100/#4498/#3985/#3986/#3987/#1382/#1147 distinguish signed stages in plan and cache keys. For all four process PRs, port stale process additions without reusing assigned numbers.
gpu/render linear stages — 5100,4498,4163?,1390,1349,1147,818?
pipeline/lib plan/cache — 5100,4498,3987,3986,3985,1390,1382,1349,1226,1147,270?
develop/settings Process — 4698?,3266?,1953?,1349?,1226?
pipeline/finish tone — 4698?,4103,4100,4099,3266?,1349?
pipeline/tests_grain versions — 4698?,3266?,1349?
docs/process-versions.md wire values — 4698?,4103,4100,4099,4084,4081,3407?,3266?,1953?,1349?,1226?,980?
pipeline/spots patch sampling — 4163?,2390?,2367?,1390?
pipeline/local linear — 270?

#2527 Kelvin (0f4f63829)
No A/B/C pairs. Prerequisite #2514 is merged.

#1425 Duplicate imports (0e59dc83a)
A #2034 (October 16) duplicates base-hash indexing and intentional duplicate creation for Synchronize Folder. #1425 (October 13) is older and covers per-file review. Keep it and route their sync option through one commit policy.
B #5300 unify SHA-256 and legacy identity before adding duplicate suffixes. #2211/#3945/#2477/#2479 never infer uniqueness from deferred hashing. #4743/#4742/#3964/#3944 distinguish output facts from input identity. #4046 apply overrides to paired candidates deliberately. #3751/#3737/#1127/#1095 retain import options. #2886/#2887/#2888/#4923 account only committed overrides across skips and batches.
engine/cmd/convert content_op — 5300,4743,4742,4515,4514,3964,3944,3727,2822,2211,2051?,1735
engine/import/commit duplicate policy — 5300,4743,4523,3964,3944,3922?,3751,3737,2888,2887,2886,2873?,2211,2034,1735?,1386?,1127,1095,587
engine/import/job lookup — 5300,4743,3964,3945,3944,3886?,3751,3737,3607?,2888?,2887?,2886?,2479,2477,2211,2034,1735,1127?,1095?,587
engine/import/scan hash index — 5300,4743,3964,3944,2211?,2034
engine/…catalog catalog identity — 5300,4523,2211?,2051?,1735?
engine/merge output hash — 5300,3493?
engine/sync base_hash — 5300,2211
engine/tests/import duplicate fixtures — 5128,4955,4743,4742,4515,4514,4283,4034,3964,3944,3939,3748,3744,3727,2822
ui/dialogs/import/task batch count — 4923,4046,1127?,1095?
engine/cmd/library/specs parameters — 4702?,4429?,4338?,4046?,2873?,1127?,1095?
engine/import/types options — 4046,3751,3737,1127?,1095?
docs/parity-checklist.md coverage — 3945?,3363?,3287?,2872?,2869?,2310?,2211?,1943?,1635?,1170?,1117?
engine/tests/merge reuse test — 3797
engine/import exports — 3751,3737,1127?,1095?
ui/dialogs/import review — 2961?,1127,1095,818

Merge order

Independent first group — #2527, #5565, #5570, #5572, #5558. Then #5569, #5562, #1425. Land #5576 before #5573 and update both new fixtures in that rebase.

For rendering, agree version ownership first. Land #5553, #2598, #5439, #5557, #5563, #5567, #5568. Rebase each once on the accumulated result. This puts validation and signed sampling before frame measurement and leaves banding to reuse the final preparation path.

PR-body notes

#5576 should share a single recovery record with the background move work.
#5573 must initialize selection in the new rename fixtures.
#5439 and #2598 currently assign different behavior to V19.
#5568 requires completion checks across every output band.
#1425 and #2034 should share one intentional-duplicate policy.
