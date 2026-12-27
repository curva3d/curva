# Choice: let the CLA check run again on pull requests (#1083, #905)

**For:** the owner, through the orchestrator · **Issues:** #1083, #905 (Backlog) · **Source:** the
testing stream's finding on #1083 (15 December 2026), your answers of 5 December on #905 ·
21 December 2026

## The question

The CLA check asks every outside contributor to sign `CLA.md` before their pull request can merge
(decision 0026). Since 2 December 2026 it has not started on any pull request: every run ends in
`startup_failure` before a step runs. Commenting `recheck` still runs it, which is how pull requests
get it today. On 5 December you decided that a `recheck` run counts meanwhile, and that the CLA
check becomes required on `main` once it is fixed.

The testing stream found the cause (comment on #1083): GitHub now blocks the `pull_request_target`
trigger on public repositories unless the repository has its own Actions policy allowing it, and
this repository has none. The workflow file itself needs no change. **Only a repository admin can
add that policy, so this one is an action for you, not for a stream.**

## What it changes for you

Nothing in the app. Today it costs every stream an extra `recheck` comment on each pull request,
and if an outside contributor opens a pull request, nobody is asked to sign. Once fixed, the check
would also be added to `main`'s required checks (today only the three `checks` jobs are required).

## Options

| Option | What happens |
|---|---|
| **A. You add the policy in GitHub's settings** | Settings > Actions > Policies: allow `pull_request_target` and `issue_comment` for `.github/workflows/cla.yml` (the steps on #1083). A few minutes, once. The check starts by itself again; the orchestrator then makes it required, as you decided on 5 December. |
| **B. A stream rewrites the workflow to avoid that trigger** | No setting to change, but the replacement needs care: the check must never run code from a contributor's pull request with write access. More work and more risk than A. |
| **C. Leave it as it is** | Streams keep commenting `recheck`. Outside contributors are not asked to sign unless someone remembers. CLA cannot become required. |

## Recommendation

**A.** It is the fix the testing stream found, it needs no code, and it is the setting the
workflow was written for: it never checks out pull request code, and its action is pinned to one
commit.

## Not checked yet

- GitHub's new policy and the exact menu path are as the testing stream reported them; this page's
  writer did not open the settings (no admin access). The failure itself is confirmed: the five
  latest `pull_request_target` runs, on 21 December up to 00:51 UTC, all ended in
  `startup_failure`.
- The action the workflow uses comes from an archived repository. It still works; a replacement
  would be a separate, later question.
