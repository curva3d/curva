# Choice: who writes the spec for the bigger history model (#916)

**For:** the owner, through the orchestrator · **Issue:** #916 (audit finding F-06, milestone M4)
· **Source:** `status/orchestrator.md`, 21 December 2026, item 3 · 21 December 2026

## The question

"Objects that remember how they were made" is Curva's central promise, and smart objects (OPO),
walls, doors and clean IFC all lean on it. The audit of 4 December found that today only a few
commands record anything (Mirror, Offset, mesh from a solid, and the live booleans), each object
can remember only one source, and adding a new kind of object means touching hundreds of files.
It asked for a spec for a larger model, approved by you before code. The issue is still labelled
for the features stream and not `agent-ready`, so nobody may start it. The architecture stream has
no open issue left.

## What it changes for you

Nothing on screen yet: this is the spec stage. Later it decides whether, for example, an extrusion
remembers its profile and height, and a loft its curves, so that editing the curve rebuilds the
solid; and how quickly new kinds of smart objects can be added. It would also fix #912 (history
rebuilding every remembered object after every command), which slows large models.

## Options

| Option | What happens |
|---|---|
| **A. Move #916 to the architecture stream, `agent-ready`, spec only** | The stream that most needs the model writes the proposal now. The building of it touches core code that features owns, so the spec must say which stream builds which part. You approve the spec before any code. |
| **B. Leave it with features, after its 0.1.9 list** | Features owns the core code, but its list is long, so the spec would start weeks later. |
| **C. Leave it unassigned for now** | Nothing changes; architecture keeps building smart objects on the small model, and moving them later costs more. |

## Recommendation

**A.** It costs nothing until you approve a spec, and architecture is the stream waiting for it.

## Not checked yet

- How much of the present walls, doors and slabs code would have to move onto a new model; the
  audit did not measure it.
- The audit's other high findings (#912 to #915, Backlog) are a separate question: whether they
  join a release.
