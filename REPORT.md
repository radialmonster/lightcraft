# #5563, round w5: HDR Whites on the per-channel tone, described

Branch claude/5563-w5, head 3649bef8b084eed1e580fa2a2704ea21f80f54d7, base e5752ceb93bb83e90668d4dce8a99b24c1a60da8 (the pull request's head) plus one commit. No merge of main.

## What changed
docs/process-versions.md, the V47 row, only. The sentence "each channel's tone takes the same shaping, as the curve itself does" was wrong for the per-channel tone and is replaced. It now says that on the per-channel tone (V18's fitted default curve, V23's imported profile curve) the tone curve, then the headroom shaping, maps only the largest and the smallest linear ProPhoto channel. The middle channel keeps its fraction of the way between them and is placed between the two mapped values. So when the largest channel maps above SDR white, the shaping moves the middle channel too, even when that channel is below SDR white. The sentence after it (saturated colours gain or lose saturation, keeping the order of their channels) is unchanged.

Read first, and the text matches it:
- CPU: crates/pipeline/src/default_tone.rs:70-86 (`rgb_tone`: `tone` on `p[hi]` and `p[lo]`, the others `fb + (fa - fb) * (p[k] - b) / (a - b)`), called from finish.rs:1727-1736 with `map = shape_headroom(tone.apply(v), ...)`.
- GPU: crates/gpu/src/wgsl/finish.wgsl:174-188 (`rgb_tone`: `shape_headroom(tone_apply(a))` and the same for b, the others interpolated the same way).
- `shape_headroom` (finish.rs:1623, finish.wgsl:159) changes only values above 1, so the endpoint below white is unchanged, and a middle channel below white moves only through the interpolation.

## Root cause
The row described the per-channel tone as if every channel were mapped on its own, but the code maps only the largest and smallest channels and interpolates the middle one.

## Checks
No code changed. No test reads docs/process-versions.md (grep over crates and xtask), so no docs test applies; none ran. No build ran for this branch.

## Thread reply
PRRT_kwDOU1ac_M7J6VNO: The V47 row now says that on the per-channel tone the curve and the headroom shaping map only the largest and smallest linear ProPhoto channels, and the middle channel keeps its fraction of the way between them. So it moves whenever the largest channel maps above SDR white, even when it is below white itself (as in `default_tone::rgb_tone` and `finish.wgsl::rgb_tone`).

## Pull request text
Nothing in the title, body or What's New changes: they don't describe the per-channel case.
