# Report: PR round pr-7001-7002 (round c1)

Both branches are the PR head plus one commit. Neither was rebased and main was not merged. Merge base for both: 2c204b43b745c69bb77b34519983d86bd25c3932.

## PR #7001 (fix/issue-5729), branch claude/7001-c1

Base (PR head): 4a7a7ca41689fe261c377a5e2096767b27381d61
Head: 7ed7c6580ce40a540150ea34cfa2e2259660a5ff

### Decision
Thread PRRT_kwDOU1ac_M7JEJAZ (docs/whats-new.md:8) is real. Export with Previous runs `app.export` with the saved settings. The Export dialog saves `background: true` (crates/ui-egui/src/dialogs/confirm.rs:363), so the deferred reply is `{background: true, total}` and does not list the written files. The What's New entry implied that the reply always lists them. The entry now says what the reply gives, including the background case, and points to `ui.inspect` → `export.last` for the finished files. The docs/control-protocol.md row already describes the background case. Nothing else in the PR diff has this problem.

This is a docs-only change, so it has no test.

### Checks
No cargo checks ran: the commit changes only docs/whats-new.md.

### Thread reply
PRRT_kwDOU1ac_M7JEJAZ: Agreed. The What's New entry now says that when the previous settings came from the Export dialog, the export still runs in the background, the answer is `{background: true, total}`, and the finished files are in `ui.inspect` → `export.last`.

### PR title/body
No change needed.

## PR #7002 (fix/issue-6269), branch claude/7002-c1

Base (PR head): 966f88b8fde1bdf8ee2aa93d657fc54db2406507
Head: 3b545e62eddbb7338e997817c2c3e3ddaebdbcf2

### Decisions
Thread PRRT_kwDOU1ac_M7JEI1Q (local.rs:989) is real. `LocalListings::publish` could raise both flags in one draw. It then called `app.toast` twice, and both calls write the single `app.ui.toast` slot, so the cap toast replaced the listing-error toast before anyone saw it. The error was already recorded as noticed, so it was never shown. Now `publish` shows one combined toast when both flags are set, and the single toasts otherwise. New test `a_listing_error_and_a_capped_expansion_in_one_draw_are_both_told`: it fails without the fix ("the listing error is still told: Only the first 256 subfolders were opened; …") and passes with it.

Thread PRRT_kwDOU1ac_M7JEI1R (docs/library-shortcuts.md:124) is real but minor. `LocalExpandAdmitted::admit` refuses only after the set already holds 256 folders, so an expansion of exactly 256 opens everything and shows no toast. The doc now says that folders past the cap stay closed and a toast says so, and that exactly 256 opens them all without a toast. It also says the reply cannot yet tell whether folders were left closed.

Bot remark that `localExpansion.capped` lacks place identity: not taken. The brief says to add it only if `errors` and `pending` carry it, and they don't. `errors` is keyed by folder path alone and `pending` is one boolean (`LocalListings`, local.rs). Adding a place only to `capped` would make it inconsistent with them. If places get added, all three should change together, which is outside this PR.

### Tests and checks
- `cargo test -p lightcraft-ui-egui --lib -- panels::left::local::tests`: 29 passed. The new test fails with the fix reverted and passes with it.
- `cargo fmt -p lightcraft-ui-egui`: applied, now clean.
- `cargo clippy -p lightcraft-ui-egui --all-targets -- -D warnings`: did not pass, but not because of this change. It fails with 20 `clippy::drop_non_drop` errors from toolchain 1.98, all in test files this PR does not touch (widgets/icon_button_tests.rs, widgets/tests_text_button.rs, widgets/date_picker/interaction_tests.rs, panels/edit/point_color_controls_tests.rs, panels/right/history_sdk_action_tests.rs). It reports nothing in local.rs. List these as a follow-up for main.
- Not run: the full ui-egui suite (runs out of memory here), `cargo xtask ci --quick`, and the wasm check (no shared/engine code changed).

### Thread replies
PRRT_kwDOU1ac_M7JEI1Q: Agreed. Both toasts wrote the same slot, so the cap toast replaced the error toast. When both happen in one draw there is now one combined toast. A new test covers this; it fails without the change.

PRRT_kwDOU1ac_M7JEI1R: Agreed. The doc now says that folders past the 256-folder cap stay closed with a toast, and that an expansion of exactly 256 opens them all without one.

Bot remark on place identity in `localExpansion.capped`: not changed. `errors` and `pending` don't carry a place either (`errors` is keyed by folder path, `pending` is a boolean), so `capped` follows them. Adding places should change all three together, which is beyond this fix.

### PR title/body
No change needed.

## Follow-ups
- `localExpansion.errors` and `capped` are keyed by folder path only. If one folder is reachable under two Local places (nested places), automation cannot tell which place's expansion failed or was capped (crates/ui-egui/src/panels/left/local.rs, `LocalListings`). This predates the PR.
