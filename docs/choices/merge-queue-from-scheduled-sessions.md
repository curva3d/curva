# Choice: who puts finished pull requests into the merge queue

**For:** the owner, through the orchestrator · **Source:** `status/orchestrator.md`, 21 December
2026, "Waiting on the owner's answers", item 1 (pull request #1353) · 21 December 2026

## The question

Most nights the streams and the orchestrator run as scheduled sessions, with nobody at the PC.
Those sessions can push, comment, label and open pull requests, but they are not allowed to add a
pull request to GitHub's merge queue: that one command (a "GraphQL mutation", a request that
changes something on GitHub) needs an approval nobody is there to give. So finished, green pull
requests pile up. On 21 December there were 16 waiting, and from 15 to 20 December nothing merged.

## What it changes for you

- **Speed:** work you asked for reaches `main` and the next release days later than it could.
- **Clashes:** pull requests that add lines to the same shared lists (`en.txt`,
  `rhino-reference.md`, `rhino-parity.md`) clash more the longer they wait, and each clash costs a
  stream a session to repair.
- **Your time:** today, someone at the PC has to start an interactive session to queue them.

## Options

| Option | What happens | Cost or risk |
|---|---|---|
| **A. An interactive orchestrator session queues them**, as on 20 December | Works today, no setting changes. | Needs you to start a session, every time the list builds up. |
| **B. Let scheduled sessions approve their own requests** (`approvals.cron_mode: approve` in the Hermes profiles of the orchestrator and the streams) | Green pull requests are queued overnight; the queue keeps moving without you. | The setting may let scheduled sessions run every command that now waits for approval, not only queueing. The safeguards in direction 5 still rely on each session reading the "weakened tests" check before it queues. |
| **C. You queue them yourself** from a list of ready commands | Nothing changes in the setup. | Needs you at a terminal, and you do not review pull requests (decision 0007). |

## Recommendation

**A now, then B only if Hermes can allow the queueing command alone** and keep everything else
waiting for approval. If it can only switch approval off as a whole, stay with A and have the
orchestrator ask you once a day, with the list ready.

## Not checked yet

- Whether Hermes's approval setting can be narrowed to one command. Nobody has read its
  documentation for this page; check it before choosing B.
- GitHub's own auto-merge also goes through a GraphQL request, so it is very likely blocked in the
  same way; not tried.
