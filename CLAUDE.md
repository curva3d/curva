# CLAUDE.md

Read `AGENTS.md` first. It holds all the rules. Then read `status/orchestrator.md` (directions for every stream: follow them), `STATUS.md`, and the status pages it points to, to see where things stand.
This file only adds notes specific to Claude Code.

- Use plan mode for anything non-trivial: write the plan (files touched, approach, tests) before editing.
- Start every task in a fresh session that reads `AGENTS.md`, `status/orchestrator.md`, the status pages and the issue.
- Work in a Git worktree per issue (`git -C C:/curva worktree add C:/curva-wt/<issue> -b <issue>-<short-name>`), and remove it once its pull request is merged or closed. Curva lives on the internal drive since 6 December 2026 (owner's decision): repository `C:\curva`, worktrees `C:\curva-wt\<name>`, one build folder per stream `C:\curva-target\<stream>` (set `CARGO_TARGET_DIR`), scratch `C:\curva-scratch\<stream>`. `E:` (a USB drive that stalled) keeps only `E:\curva-samples` (read only) and old scratch.
- To remove a worktree, first move the session out of it (`cd /c` or `Set-Location C:\`) and stop any build running in it: Windows will not delete a folder a program is inside, and leaves an empty folder behind. Then `git -C C:/curva worktree remove --force <path>`. Only remove your own finished worktrees, never one with uncommitted changes or another session's work, and never `C:\curva`, a `C:\curva-target\<stream>` build folder, `C:\curva-scratch` or `E:\curva-samples`. If removing fails, leave it: the orchestrator clears leftovers.
- Update your stream's status page (`status/<stream>.md`; the orchestrator writes `status/orchestrator.md` and `STATUS.md`) before ending a session.
