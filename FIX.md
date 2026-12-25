# Fix lane
1. Recheck first: read the issue data in your prompt, recent upstream/main commits and code in the area. If it is already fixed or another open PR covers it, stop and report that.
2. Branch from current upstream/main (or the start sha your prompt gives). Find the root cause and every way a user reaches the problem (GUI, CLI, automation/MCP, web). Follow how neighbouring code does it. Read the standards AGENTS.md names for what you touch (accessibility, naming, testing, pull-requests), at https://raw.githubusercontent.com/storytold/craft-contrib/main/standards/.
3. Keep it to the one issue. Note other bugs as follow-ups with file:line and a scenario.
4. Add tests that fail without the change (revert, run, report). Update docs the change makes wrong, and add a What's New line if neighbouring features do.
5. Run fmt, clippy -D warnings --all-targets and lib tests for every changed crate, plus the wasm check when shared code changed. `cargo xtask ci --quick` if it fits; the ui-egui full suite runs out of memory here, so use targeted filters. After two failed attempts at the same check, stop and report.
6. Commit with your session's own Co-Authored-By and Claude-Session trailers. Push only the branch your prompt names.
7. Report branch (orphan, REPORT.md only): head sha and base sha, root cause, what changed, tests and which fail without it, checks run and not run, follow-ups, and a draft PR title and body (plain English, `Fixes #N` or `Part of #N`, no session links or footers, no other vendors' names). Final chat message: three lines.
