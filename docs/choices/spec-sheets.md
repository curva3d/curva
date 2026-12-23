# Specs waiting on the owner

Choice pages for draft specs that need the owner's approval, and the open questions inside them.
Same form as the pages in `README.md` and `backlog-sheets.md` in this folder: the question, what it
changes for him, two or three options, a recommendation, and what nobody has checked. They decide
nothing by themselves; the orchestrator puts them to the owner and relays his words. Kept in their
own index so this pull request does not clash with others that edit `README.md`.

| Page | Question | Recommendation |
|---|---|---|
| [walls-spec-1380.md](walls-spec-1380.md) | The walls, layers and corners spec (#1380, merged as a draft): wall height, a per-corner setting, wrapping in the starting styles | Height from the style, starting at 3 m; corners follow styles only; starting styles do not wrap yet; approve |
| [roofs-spec-1415.md](roofs-spec-1415.md) | The roofs spec (#1415, replacing #1361): shapes OPO cannot make yet, starting slope, roofs in plans, where roof layers come from | Refuse those shapes with a message; VisualARQ's 32.66°; cut at plan height; roof styles hold their own layers; approve and close #1361 |

Written on 23 December 2026 from the two specs, the orchestrator's page of 23 December (pull
request #1518) and the VisualARQ test notes in `docs/commands/visualarq-tests/behaviour/`. Text
only: nothing here was built, run or measured.
