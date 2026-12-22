# Contributing to Curva

Thank you for helping. Before you start:

1. **Read `AGENTS.md`.** It holds the rules for every contributor, human or AI: where work comes
   from (GitHub Issues labelled `agent-ready`), code rules, tests and how pull requests are merged.
2. **Sign the Contributor Licence Agreement** (`CLA.md`), once. When you open your first pull
   request, a bot asks you to comment with this exact sentence:

   > I have read the Curva CLA and I hereby sign it.

   Pull requests can only be merged once every author has signed. You keep the copyright in your
   work, and your contribution always stays available under Curva's open-source licences. The
   agreement also lets the project offer Curva under other terms, for example in paid editions.
   Why: `docs/decisions/0026-contributor-licence-agreement.md`.
3. **Licences.** The application crates are GPL-3.0-or-later with a plugin exception; the libraries
   are MIT OR Apache-2.0. See the Licence section of `README.md`.

## Keeping the issue list tidy

1. **Every pull request names the issue it closes** with `Closes #N` in its body. Merging the pull
   request then closes the issue, so no issue stays open after its work is on `main`.
2. **Close an issue only with evidence.** The closing comment names the merged pull request or commit
   that did the work, or the issue it duplicates. An issue that only looks outdated gets a comment
   and stays open until a maintainer decides.
3. **Tracking issues are updated** when a child issue closes. Each tracking issue lists its open
   children as task-list items.
4. **Milestones are swept** at each release: open issues left on a shipped milestone move to
   `Backlog` unless an open pull request is about to finish them.
5. **One open status page per stream.** A status pull request replaces the previous one for its
   stream, and the previous one is closed with a link to the new one. Branches are kept.
6. **Stale drafts** with no update for two weeks get a one-line comment saying whether they are
   superseded (by which pull request), still useful, or abandoned.
