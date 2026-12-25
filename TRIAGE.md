# Backlog triage (read-only, push nothing)
Input: oldest-issues.json on this branch (oldest open lightcraft issues with body, last comments, linked PRs). Handle only the array indexes your prompt gives, in order. The public GitHub API is rate-limited, so use this data first.
For each issue, check the claim against upstream main by reading code and git log (build only if a cheap targeted test decides it). Classify:
- FIXED: main already does it. Give the commit or PR, file:line, and the first release tag containing it (git tag --contains). Say whether a comment already says so.
- ACTIONABLE: a concrete defect or small, clearly specified gap still on main that no open PR covers and nobody has claimed. Give file:line, root cause, a proposed fix, a failing test idea, and size S/M/L.
- COVERED: an open PR or a live claim handles it (number, who).
- SKIP: feature or product decision, needs hardware, samples or reporter information, or ORF. One short reason.
Final report: one line per FIXED, COVERED and SKIP issue; a short paragraph per ACTIONABLE, oldest first; then your top 3 to fix next. For FIXED, state the evidence precisely enough to post, and mark anything not proven as UNSURE.
