# 0042: An orchestrator, and an Architecture stream

**Status:** Decided by the owner in chat · 6 December 2026.

The project had grown to four streams (features, display, mesh, testing) working side by side,
with no one keeping the whole picture. The owner decided:

1. **An orchestrator session.** A fifth Claude Code session on the Windows machine, opened like
   the others. It keeps the backlog in order, decides which stream takes what, routes requests
   between streams, watches clashes and merges, prepares releases, and sends the owner one short
   report. It **may also direct**: pause a stream, or move an issue from one stream to another.
   It writes no feature code. Rules in `AGENTS.md`, section "The orchestrator".
2. **An Architecture stream starts now** (milestone M4), although the big-scene speed target is
   not met yet (*Large* shows its first picture after about 14.5 s, against 5 s). The owner had
   asked for big-scene speed first; he chose to start anyway, since Architecture's first weeks are
   study, specs and the building model, which do not need big-scene speed yet. The display stream
   keeps working on speed in parallel.
3. **Its first work is OPO, wall and door.** The stream studies the OPO format in
   `github.com/opo-format` (the spec in `opo`, the Rust crates in `opo-rs`, the objects in
   `library`), tests walls and doors made with OPO first, and writes up how OPO and Curva can each
   improve. This follows OPO's decisions 0021 (OPO is Curva's object format) and 0025 (Curva work
   happens in Curva; wall and door first, end to end).

**Why:** with four streams and a fifth coming, one session needs to see across all of them, so
the owner doesn't have to. Architecture is the next milestone, and OPO is ready enough to test:
its Rust crates read objects, run recipes and draw plans.

**Rejected:** a scheduled orchestrator in the cloud (less hands-on, can't react between runs); an
orchestrator that only coordinates and cannot pause or reassign (the owner wanted it able to
direct); waiting for the 5 s target before starting Architecture; starting with levels and walls
built without OPO.

**Revisit if** the orchestrator slows the streams down more than it helps, or if the Windows
machine can't keep up with five sessions building at once (display timings get noisy first).
