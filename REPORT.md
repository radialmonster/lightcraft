# 8324-w1 (storytold/craft-libs)

## b. #8324 — front padding in a final AC-3 Matroska block
Head bd6c9cab56fc0b726c9142193a1c59a0dc7f99dd. Finding is REAL; fixed in one commit.
Commit made by `GIT_COMMITTER_NAME=Claude GIT_COMMITTER_EMAIL=noreply@anthropic.com git am --committer-date-is-author-date 0001.patch` on that head (checked in a second worktree): f564b01b01039aecb7bd2d32b22f4b3fab80d9e5 (author and committer Claude <noreply@anthropic.com>).

Rule: `MkvWriter::write_frame_with_discard_padding` (crates/media/src/matroska/mux.rs:449-451) writes `duration_ns` not adjusted for the padding, and RFC 9559 BlockDuration covers the block's stored samples from its first one. Negative DiscardPadding takes samples off the front. So the samples a final block presents = (BlockDuration in samples) - front padding, clamped at 0, capped at the padding-adjusted count. Expected, 48 kHz, 1536-sample block, 2 ms (96) front padding:
- one block, 30 ms: 1440 - 96 = 1344 (head gave 1440)
- last of several, 30 ms: same 1344 (head already gave this)
- end padding (positive): BlockDuration starts at the block's first presented sample, nothing to subtract; a longer duration only caps; unchanged and correct.
- both: one DiscardPadding per block is either front or end, so "both" means front on one block and end on another; each block follows its own case above.
- duration <= front padding: nothing of the block. Head: one block with 1 ms kept 48 samples; last of several already kept 0.

Root cause: ac3_mkv.rs kept where the duration starts as an unsigned position in presented samples (`base.saturating_sub(front)`). For the track's first block that position is negative (the padding precedes presentation start), and the clamp to 0 moved the start forward by the padding. Every symptom (lone block too long by the padding; a duration shorter than the padding still leaving audio) comes from that one clamp. Fix removes the negative position: the tuple now carries the start (`base`) and a `lead` taken off the duration's own sample count (`saturating_sub(lead)`), so no position ever goes below 0. The DURATION-tag branch passes lead 0 (unchanged).

Neighbour list:
- tag-ended branch in the same function (from = CodecDelay skip, never negative): not affected, lead 0.
- multi-block final block: same result as before (base - front + d == base + (d - front) when d >= front; when d < front both give base).
- timestamp reader for other codecs, native.rs:1170-1200: uses signed ticks, no such clamp; not affected.
- CPU/GPU/web: pure index computation in craft-audio, no other copy.

Test: `a_final_block_keeps_the_same_samples_after_front_padding_wherever_it_starts` (ac3_mkv_tests.rs): a lone block and the last of three keep the same samples for 30/3/2/1 ms, fewer than the duration, and 2 ms leaves 0. Fails without the fix (30 ms: left 1440, right 1344); passes with it. Half-right tried: keeping the clamp (fails at 30 ms); a lone-block-only check would miss the duration < padding case, covered by the 1 and 2 ms rows.

Checks (rustc 1.98.1): cargo fmt --check OK; cargo clippy -p craft-audio --all-targets -D warnings OK, with default features and with --all-features; cargo test -p craft-audio --all-features: 595 passed, 1 failed, 2 ignored. The failure is integration::qoa_oracle (this machine's ffmpeg 6.1.1 refuses our QOA file as input); QOA code is untouched by this change. Not run: other crates, wasm.

Reply for thread PRRT_kwDOVCsRGc7DVOY0:
Confirmed: the start of a final BlockDuration was clamped at zero, so a lone block with front padding kept the padding's length too many samples, and a duration shorter than the padding still left audio. The padding is now taken off the duration's own length before it is added to the block's start; the padding-adjusted cap stays. A test checks that a lone block and the last of several keep the same samples, including durations at and below the padding.

## a. #8318 — wc:bidi namespace declared on an ancestor
Head 557706f52b1be57d10dfbcecf2b1f5698130f135. Real at that head: styles.rs:1020 requires `xmlns:wc` on the same element, and text/xml.rs passes only that element's own attributes. Our writer (writer/props.rs:297) always declares it locally, so our own files round-trip. Who loses: only a file whose `wc` declaration was moved to an ancestor by some other XML tool that re-serialises the document and keeps foreign attributes (namespace hoisting is common in generic XML serialisers). What is lost: the right-to-left flag of a vertical paragraph reads as false; the vertical direction stays. Small and rare.
Verdict: ISSUE (follow-up, not blocking the queue).
Title: ODF import: wc:bidi ignored when its namespace is declared on an ancestor
Body: A vertical paragraph style written with `wc:bidi="true"` loses its right-to-left flag on import when `xmlns:wc="urn:storytold:wordcraft:odf:1.0"` is declared on `office:document-content` (or any ancestor) instead of on `style:paragraph-properties`. Steps: save a vertical RTL paragraph, move the declaration to the root element, reopen. Result: bidi false. Expected: bidi true. Cause: crates/odf/src/text/styles.rs:1020 compares the element-local attribute only.
Proposal: track in-scope namespace bindings in the ODF event reader (a stack of prefix -> URI pushed per element) and resolve the attribute by URI, still rejecting a `wc` bound to any other URI.
Reply for thread PRRT_kwDOVCsRGc7DVh9l:
Real, but narrow: our writer always declares the namespace on the same element, so only a file re-serialised by another tool that hoists declarations is affected, and it loses only the RTL flag of a vertical paragraph. Tracking it as a follow-up issue (in-scope namespace resolution in the reader) rather than in this PR.

## New issues
- qoa_oracle integration test fails with ffmpeg 6.1.1 on this machine (crates/audio/tests/qoa_oracle.rs:56). Not checked on main.
