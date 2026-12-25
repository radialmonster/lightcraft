# Independent review lane
You did not write this change. Review the branch your prompt names against its upstream main, as the project's maintainer would, and find what it breaks or misses. Do not change it. Read AGENTS.md first and check every numbered rule against the diff. Ask whether it fixes the deepest cause or a layer above it.
Check, with file:line and a concrete failing scenario for each finding:
1. Everything else that touches the changed state or API: callers, caches and their keys (missed or needless invalidation), shared registries and library switches, undo, sidecars, catalog, sync, copy/paste, presets, CLI/control channel, MCP, web.
2. Edge cases: ordering, boundaries, filters, re-import, replace/delete, empty, duplicate and same-id input, dry run vs live, partial failure.
3. CPU vs GPU parity, SDR vs HDR, every output space, and cost on interactive paths.
4. Linux, macOS, Windows; network, FAT and exFAT volumes; Wayland; web fallbacks.
5. Process, look and cache version numbers against main and open PRs. A clash that only needs the next number is a note, not a finding.
6. Repo rules: English text only, decoders in craft-libs, sample provenance, tests that assert relations, crash inputs in the sweeps, accessibility of changed UI.
7. Tests: do they fail without the change (revert and run)? Can they race at RUST_TEST_THREADS=2? Run fmt, clippy -D warnings --all-targets, the lib tests of changed crates, and the wasm check when shared code changed. The lightcraft-ui-egui full suite runs out of memory here: use targeted filters.
8. Hygiene: CRLF, scratch files, unrelated changes, other vendors' names in new prose, commit messages, and any PR text given in your prompt against the diff.
A plain conflict with main is not a finding.
Report to the branch your prompt names (orphan, REPORT.md only), short plain text: verdict CLEAN or NOT CLEAN; findings ranked by severity (file:line, scenario, root-cause fix); nits; out-of-scope follow-ups (title, file:line on main, scenario); checks run and not run. Final chat message: three lines.
