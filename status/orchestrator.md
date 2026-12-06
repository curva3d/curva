# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## Directions in force

*Each direction says which stream, what, why and since when. The orchestrator removes it here when
it is lifted.*

- *(None yet.)*

## Next issues per stream

*The orchestrator fills this in at its first session, from the open issues and milestones.*

| Stream | Next, in order |
|---|---|
| features | — |
| display | — |
| mesh | — |
| architecture | #973: OPO walls and doors (study, test in Curva, improvements) |
| testing | — |

## 6 December 2026 — set up (before the first orchestrator session)

**Set up** at the owner's request (decision 0042): this page, `status/architecture.md`, the rules
in `AGENTS.md`, and the `architecture` label. The architecture stream's first issue is #973
(OPO walls and doors).

**Found while setting up, for the first orchestrator session to deal with:**
- **12 issues are labelled `in-progress` with no activity since 21 November** (#514, #491, #490,
  #489, #479, #476, #475, #448, #333, #294, #203, #178). Under the stale-claim rule they should go
  back to `agent-ready`, unless a stream says it is still on them.
- **Pull request #206** (spec: shadows in drawings, for the owner's approval) has waited since
  19 November. Ask the owner, or close it.
- **Pull request #725** (BoundingBox, #688) has had no activity since 25 November. Ask its stream to
  finish it or close it.
- **The merge queue is not on yet.** The "Protect main" rule requires the three checks but not the
  queue, so two pull requests can still merge together and break `main` (as #965 and #966 did,
  fixed by #972). Only the owner can turn it on (steps in the 26 November chat: tick "Require merge
  queue", method Squash).
