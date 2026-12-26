# Review: claude/6941-c1 and claude/6961-c1

## (a) claude/6941-c1 at 6af9d32a4 (on PR #6941 head 5e0aef288): CLEAN

The fix is at the cause. One parameter carried two meanings, the JPEG fit's policy and the infrared exclusion. It now travels as PhotoFit { policy, infrared }. starting_colour_at takes `infrared`, and the kept-tone fit (colour.rs:80-89) gets the loader's flag (files/load.rs:144). In the main load path with a profile (load.rs:173), `with.infrared && dcp.is_none()` is harmless: the profile's matrices are not the fallback, so starting_colour_at returns before the typical-camera branch. No version change is needed beyond the PR's own (LOOK_VERSION 42, RENDER_CACHE_VERSION 106; main has 41 and 105). Against main, c1 brings back main's kept tone for infrared photos.

Thread PRRT_kwDOU1ac_M7JDhai (old thumbnails): I agree with leaving it out as pre-existing. Main's thumbnail key (media/session.rs:231) has no fallback to an earlier version, and main already bumped to 105 the same way. A previous-version key would also show a render under an older look. Keep it as the follow-up c1 lists.

Nits:
- No test covers the one production line changed, files/load.rs:144. Setting it to `false` passes every test; the new test drives starting_colour_at_file_gain directly. The c1 report says a synthetic file can't reach this branch through the loader. That is plausible, but I did not verify it. To cover the line, factor the kept-tone closure into a small function that takes `infrared` and call it from both the loader and the test.
- tests.rs:1278 compares the two tones at a tolerance of 1e-4. That only holds because the test's baseline exposure is 0. A comment saying so would help the next reader.

Follow-up (pre-existing, out of scope): an infrared photo whose camera JPEG has false colour, developed with an imported profile that has no tone curve, keeps a tone fitted under the standard policy (colour.rs:87: policy StandardPhoto, same as main). The photo opens under the infrared policy (pairs.rs:394 admits matrices the standard policy rejects), so the two can fit different tones.

## (b) claude/6961-c1 at 753c61364 (on PR #6961 head c978e9a69): NOT CLEAN

Question: is null in a headless session the best answer for an agent? No. A headless caller loses what it had on the PR head, and null now means two different things.

1. (medium) Headless sessions never offer the sample. files/probe.rs:426-431 needs Availability::known(path) == Some(true), and known() always returns None in synchronous mode (availability.rs:255-260). Headless MCP (crates/mcp/src/headless.rs:35, an engine Session that never calls run_in_background) and the CLI are both synchronous.
   Scenario: an agent on `lightcraft-cli mcp` imports a folder of an unsupported CR3 variant. catalog.query gives previewOnlySample: null for every row, on every query, forever. On the PR head it gave {url, guidance} for originals that were present. The caller also can't tell "no sample would help" from "not checked": previewOnly and previewOnlyDamaged don't single out a licensed codec, so the agent can't work out eligibility itself. c1 turned this loss into an assertion. files/tests.rs:2181 now expects null where it expected the sample, so no test shows a real imported file ever getting the sample through a query.
   Fix at the cause: keep eligibility and availability apart in the answer. When raw_sample_wanted is true, give previewOnlySample = {url, guidance, originalFound}, where originalFound comes from known(): true, false, or null for "not checked in a headless session" or "still being checked in the app". Document that an agent should check the file before submitting. The panel notice keeps requiring Some(true). No query waits on a file system, eligibility still comes first, and ineligible rows are still never probed. Both of c1's tests keep their shape (they assert on originalFound or on the notice).
   Second-best alternative: run headless availability in background mode with a no-op waker (as the tests do). That starts a worker and still gives null on the first query.

Nits:
- probe.rs:415-427: raw_sample_wanted(reason, online) is now only ever called with `true`, so the flag means nothing. Either drop it, or have raw_sample_offered pass the known() answer in.
- ui-egui widgets.rs:410 still points to raw_sample_wanted as the rule for `sample`; it is raw_sample_offered now.
- docs/mcp.md: the new sentences are right for c1's behaviour, but if finding 1 is fixed they must describe originalFound instead.

Both new tests look race-free at RUST_TEST_THREADS=2. Each uses its own Session and probe. The gate is a channel with a 60 s bound, and the polls are bounded at 30 s.

## Checks
Ran (RUST_TEST_THREADS=2):
- cargo fmt --check on lightcraft-engine for 6941, and on lightcraft-engine and lightcraft-ui-egui for 6961: clean.
- 6941: engine lib tests camera_preview:: : 167 passed, 1 ignored.
- 6961: engine lib tests filtered to files::, query, availability: 264 passed, 1 ignored.
- 6941 revert: with the file-gain fit's infrared set back to false, the new test fails at tests.rs:1278 ("no typical camera's colour for an infrared photo").
- 6961 revert (old "not offline" rule restored in raw_sample_offered): the new test fails at files/tests.rs:2513 (the synchronous step), as the c1 report says.

Not run: clippy for either branch; the ui-egui headless test preview_only_sample_link_waits_for_a_known_online_original; the wasm check (6961 adds a cfg!(wasm32) branch in shared code); xtask layers, assets and parity; e2e; macOS and Windows.

Hygiene: no CRLF, no other vendors' names in new text, no scratch files.
