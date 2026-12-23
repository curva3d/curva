# Performance measurements

Measured with `curva --orbit-benchmark`, which opens the window on a scene, spins the view and prints
how long each frame took (on Windows, pipe it: `curva --orbit-benchmark --curves 5000 | more`).
Compare builds made the same way on the same machine: a local `cargo build --release` and the
release workflow's build give different absolute numbers.

## Lines drawn once at their own width (0.4.1, spec `line-weights.md` §2)

13 November 2026, NVIDIA GeForce RTX 3060 (Vulkan), both built locally with `cargo build --release`.
"Before" is 0.4.0, which drew each line three times, a pixel apart.

| Scene | Before: work per frame, frame gap | After: work per frame, frame gap |
|---|---|---|
| 5,000 circles and 200 cylinders | 9.29–9.46 ms, median 4.0–4.1 ms | 9.18–9.39 ms, median 3.9–4.1 ms |
| 20,000 circles | 8.30 ms, median 7.5 ms | 8.62 ms, median 7.6 ms |

The same within run-to-run noise: drawing lines as quads of any width costs no more than before.

## Solids held parsed (0.4.3, `docs/reviews/code-health-2026-11-14.md` fix 1)

14 November 2026, the Windows machine, `cargo run --release -p curva-kernel --example body_costs`: a
40 × 30 × 20 box with all twelve edges rounded (26 faces, 48 edges), moved. "Before" is 0.4.2, which
kept each solid as the engine's native text and read it again for every question; "after" holds the
engine's body once, shared between copies, and keeps what is worked out from it (record, mesh,
bounds, volume, area). Average of repeated calls on the same body:

| Question | Before | After: first time | After: again |
|---|---|---|---|
| is_solid | 4.29 ms | 1.54 ms | 0.000 ms |
| volume | 45.6 ms | 43.5 ms | 0.000 ms |
| bounds | 16.5 ms | 14.6 ms | 0.000 ms |
| mesh | 24.7 ms | 5.1 ms | 0.016 ms |
| edge_curves | 24.3 ms | 0.020 ms | 0.018 ms |
| a moved copy, then is_solid | 3.85 ms | 0.001 ms | 0.000 ms |

A copy of a body (what each undo step makes) now shares its faces instead of copying the text.
Bounds of a body that was moved, or scaled or mirrored along the axes, come from the kept box; a
turned body is still placed and measured exactly.

## Undo shares unchanged objects (0.4.3, `docs/reviews/code-health-2026-11-14.md` fix 2)

14 November 2026, the Windows machine, `cargo run --release -p curva-document --example undo_costs`:
5,000 circles and 200 rounded boxes (5,200 objects). Objects are now held behind an `Arc`, so an undo
step copies the list of objects and shares every object a change left alone; only changed objects
are copied (`Arc::make_mut`).

| | After fix 1 only | After fix 2 |
|---|---|---|
| Copy the state (one undo step) | 0.479 ms | 0.037 ms |
| Compare the state with a copy | 0.187 ms | 0.090 ms |
| 100 edits, each moving one object: undo holds | every object copied 100 times | about 4.2 MB |

Most of the 4.2 MB is the list of 5,200 pointers each step keeps. In 0.4.2 each step held a full copy
of every solid's text as well (the model's JSON is 40 MB), so the same 100 edits held several
gigabytes.

Undo now also has Rhino's two limits, in Settings → General: **Minimum undo steps** (10) are always
kept, and older steps are dropped once undo holds more than **Maximum memory used** (256 MB). A
step's size is estimated from what it does not share with the state next to it.

## Drawing only what changed (0.4.3, `docs/reviews/code-health-2026-11-14.md` fix 3)

14 November 2026, the Windows machine, `cargo run --release -p curva-viewport --example redraw_costs`,
the same 5,200-object model:

| | Before | After |
|---|---|---|
| Tell nothing changed (every frame) | 0.093 ms (compare the whole model) | 0.001 ms (`State::same_as`) |
| Draw again after moving one object | 57.8 ms (sample everything) | 11.6 ms (reuse unchanged objects) |
| Draw again after a selection change | the same as a model change | recolour only, no sampling |

`same_as` compares objects by their shared copy: since fix 2 any change to an object makes a new
copy while the drawn state holds the old one, so no change can be missed, and no change counter has
to be kept by every edit. The viewport keeps what each object drew as, with its layer, and samples an
object again only when it or its layer changed; an instance is always drawn again, since its
definition can change without it. The 11.6 ms left is putting the kept pieces together; the mesh
cache's clean-up of removed objects no longer slows down with the square of the object count.

## Display pipeline baseline (15 November 2026, spec `display-pipeline.md` step 1)

Before any of the new display pipeline. NVIDIA GeForce RTX 3060 (Vulkan), window maximized on a
1280×800 display (the machine was reached over Parsec at the time; the spec's targets are for
1920×1080, which has twice the pixels, so later runs note the size used), built locally
with `cargo build --release`, nothing else building on the machine. Each run done twice; the two
agreed within 0.2 ms (99th percentiles excepted). `--scene` names the standard scenes of the spec
(§6). "Work per frame" is the main processor's time, which includes snapping: the benchmark looks
for snap points every frame with every snap on, as moving the mouse does.

| Scene | Opens | Frame gap (median) | Work per frame | Of which snapping |
|---|---|---|---|---|
| `--scene medium` (5,000 circles, 500 cylinders) | yes | 4.8–4.9 ms | 5.5–5.7 ms | 3.1–3.2 ms |
| `--scene large` (40,000 circles, 10,000 splines, 10,000 solids as copies of 100 shapes, 2,000 trees of 5,344 triangles) | **no, crashes** | — | — | — |
| Large reduced: `--scene large --curves 20000 --splines 5000 --solids 4000 --trees 0` | yes, first frame after 3.4–3.5 s | 20.1–20.4 ms | 23.2 ms | 17.6–17.7 ms |
| Far reduced: the same, `--scene far` (500 km from the origin) | yes, first frame after 3.4–3.6 s | 20.1–20.2 ms | 22.8–22.9 ms | 17.4–17.5 ms |

**Large does not open.** The viewport puts all lines, and all faces, each in one block of graphics
memory, and the graphics card refuses a block over 256 MB. Each part of Large alone is already too
big:

| Part alone | One block would need |
|---|---|
| 40,000 circles and 10,000 splines (128 segments per circle, 32 per spline point) | 376 MB |
| 10,000 solids, copies of 100 shapes (each copy written out again) | 580 MB |
| 2,000 trees (each instance written out again, about 2 minutes of work before the crash) | 1,154 MB |

Steps 4 (objects kept on the graphics card), 11 (instancing) and 13 (memory limit) of the spec
remove this ceiling; until then the largest scene that opens holds roughly 35,000 circles' worth of
lines. **Snapping** takes three quarters of the processor's time on the reduced Large scene; it is
not in the spec, and is tracked in a `display` issue. **Far from the origin** costs no more time;
whether it shimmers is checked by eye in step 2. The graphics card's own time per frame is not
measured yet (step 1b).

### The graphics card's own time (step 1b)

`--orbit-benchmark` now also reports the graphics card's time per frame for drawing the viewports,
read from the card's own clock (an optional extra; a card without it says "not measured"). Glass
blur and egui's panels are not included. Same machine, display and build as above, each run twice:

| Scene | Graphics card per frame | Work per frame (processor) |
|---|---|---|
| `--scene medium` | 1.51–1.52 ms | 5.6–5.7 ms |
| Large reduced | 7.08–7.09 ms | 22.8–22.9 ms |

The processor, not the card, limits both scenes; on reduced Large most of the processor's time is
snapping (#130). Against the spec's margins (§6: under 1.6 ms for *Medium*, 3.3 ms for *Large*, at
1920×1080), *Medium* is just inside at 1280×800, and reduced Large, with less than half of *Large*,
is twice over.

"First frame" in the report counts from the program starting, so it includes building the scene:
*Medium*'s 500 cylinders, each made its own by extruding a circle, take about 35 of its 39 seconds
to build, about 60 ms each in the engine (#136, outside the viewport).

## Large opens: uploads in blocks, one copy for all views (step 4a)

Uploads of lines and faces are split into blocks of at most 64 MB (the baseline cards refuse one
block over 256 MB), and views showing the same lines share one copy instead of each sending its
own. Same machine, display and build as above, nothing else building, each run twice. "Work per
frame" now leaves out the opening frames, like the frame gaps; before, the first upload of a
large scene swamped it (276 ms reported for *Large*, 48 ms without the opening frames).

| Scene | First frame | Frame gap (median) | Work per frame | Snapping | Graphics card |
|---|---|---|---|---|---|
| `--scene medium` | 38.3–38.4 s | 4.9–5.0 ms | 4.5–4.6 ms | 3.2 ms | 1.5–1.6 ms |
| Large reduced (as above) | 3.6 s | 20.0–20.1 ms | 19.5–19.6 ms | 17.4 ms | 7.0 ms |
| `--scene large --trees 0` | 3.8–3.9 s | 43.4 ms | 42.4 ms | 39.4–40.0 ms | 15.0–15.1 ms |
| `--scene large` | 58.4–58.5 s | 47.0–47.5 ms | 48.1–48.7 ms | 44.5–45.1 ms | 18.7 ms |

*Medium* and reduced Large take the same time as before, so splitting costs nothing. **Large
opens** (before: crashed). Its first frame takes 58 s, nearly all of it writing out each of the
2,000 trees' 5,344 triangles one by one (instancing, step 11, removes that), and by the block sizes measured above the card's memory
holds about 2.1 GB for it, too much for integrated graphics (memory limit, step 13). Snapping is
still most of each frame (#130). (*Medium*'s first frame is mostly building its cylinders, #136.)

## Selecting without rebuilding the scene (step 4b)

`--orbit-benchmark --select` selects and deselects one object every 10 frames once the window
has settled, and reports the median of the slowest frame gap in the few frames after each change.
Before, the window baked the selection colour into every vertex, so each change rebuilt and sent
all lines and faces again. Now each vertex carries its object's number, and the graphics card
looks it up in a small selection table (one byte per object) that is all a change sends. Same
machine, display and build as above, nothing else building, each run twice:

| Scene | One selection change, before | After | Ordinary frame gap after |
|---|---|---|---|
| `--scene medium` | 116.7–118.3 ms | 5.6–5.7 ms | 4.8 ms |
| `--scene large --trees 0` | 1,113.8–1,121.2 ms | 52.6–52.8 ms | 43.6–43.9 ms |
| `--scene large` | 2,264.6–2,301.7 ms | 56.7–57.9 ms | 47.8–48.7 ms |

(The second "before" run of `--scene large` overlapped another session's build; it agreed with
the first, so it was kept.) A change on *Large* still costs about 9 ms more than an ordinary
frame, against the spec's aim of under 1 ms; the rest of the window's work on a change is next to
look at. The graphics card's time per frame rose from 1.52 to 1.65 ms on *Medium* and from 18.7 to
22.0 ms on *Large*: vertices are 4 bytes larger and each looks the table up.

## Snapping through an index of the objects (#130, first part)

Snapping projected the eight corners of every object's box, and every snap place, each time it
looked for a point. The objects' boxes and the snap places now sit in a tree of boxes (a bounding
volume hierarchy), made once per model change, and snapping looks only into the parts of the tree
whose box comes within reach of the cursor; a box inside one out of reach is out of reach too, so
the same snap points are found. Same machine, display and build as above, nothing else building,
each run twice:

| Scene | Snapping, before | After | Frame gap, before | After |
|---|---|---|---|---|
| `--scene medium` | 3.2 ms | 1.28–1.29 ms | 4.8 ms | 2.6 ms |
| `--scene large --trees 0` | 39.4–40.0 ms | 20.3–20.5 ms | 43.4 ms | 22.6–22.9 ms |
| `--scene large` | 44.5–45.1 ms | 20.5–20.6 ms | 47.0–47.5 ms | 23.5 ms |

What is left on *Large* is crowding, not searching: timed once, the benchmark's view shows the
whole scene, each circle under a pixel, so about 115,000 segments lie within the cursor's 12
pixels, and working out where they cross takes about 15 ms. Thinning out objects too small to see
on screen would remove that, but changes which snap points are offered; it stays open in #130.

## Rhino on the same scenes (16 November 2026, the owner's reference)

The owner asked for Rhino's speed on the benchmark scenes, as the reference Curva is held to.
*Medium* and *Large* were saved from Curva as `.3dm` files (`curva --picture … --scene medium
--run "SaveAs;medium.3dm"`) and opened in Rhino 8 (8.36) through its connection, in millimetres,
on the same machine (RTX 3060). Views as Curva's: Perspective Shaded, Top, Front and Right
Wireframe, each zoomed to the whole scene. Rhino's own `TestMaxSpeed` redraws the active view 100
times; each view was measured on its own (a script cannot time Rhino's redraws, which return before
they finish), so "all four" is the sum. Rhino's views were 431 × 410 pixels; Curva's window is
1280 × 800 with four views of about 640 × 400, so Curva draws about 1.4 times the pixels.

| Scene | Rhino Perspective, Shaded | Rhino Top | Rhino Front | Rhino Right | Rhino, all four | Curva, all four (frame gap) |
|---|---|---|---|---|---|---|
| *Medium* | 1.6–1.9 ms | 5.0 ms | 1.4 ms | 1.6 ms | about 10 ms | 2.9–3.4 ms (Bevy views: 5.7–5.8 ms) |
| *Large* | 33–35 ms | 101 ms | 18 ms | 15 ms | about 167 ms | 24.9–26.2 ms (Bevy views: 25.6–26.4 ms) |

Rhino's *Large* figures are from the second run, after Rhino had made its display meshes. Rhino's
Top view is its slowest: it draws all the circles face-on. Curva's *Large* frame gap is mostly
snapping (about 23 ms, #130); its graphics card's own time is 22 ms.

## Faces drawn by Bevy (16 November 2026, display-on-Bevy step 1, #223)

Every view drawn by Bevy (`--orbit-benchmark --bevy`), faces only (Curva's lines come in step 2),
against Curva's own drawing on the same runs, alternated, two each:

| Scene | Curva's own | Bevy |
|---|---|---|
| *Medium* | 2.9–3.4 ms between frames | 5.7–5.8 ms |
| *Large* | 24.9–26.2 ms | 22.4–28.2 ms |

- **Bevy's fixed cost:** about 2.5 ms of processor time per frame even with an empty scene (its
  update 0.5 ms, handing over 0.2 ms, preparing the drawing 1.9 ms), plus about 0.5 ms per 500
  solids. On *Medium* that fixed cost is the gap. Run on one thread instead of all cores, the empty
  scene costs 1.5 ms, but the gain shrinks with larger scenes; decided in step 5 on *Large*.
- **What did not help:** one Bevy update for all views instead of one per view; handing Bevy only
  what changed; the graphics card's full features (2.6 → 2.4 ms). **What did:** not preparing
  Curva's own copy of the scene for views Bevy draws (6.7 → 5.8 ms).
- *Large*: Bevy draws a 1200 × 800 picture of it in 1.8 ms; the frame gap is snapping (#130).

## Copies drawn once (17 November 2026, display-on-Bevy step 4, #153)

*Large* on the RTX 3060, every view drawn by Bevy with Curva's lines, release build, two runs each
on a quiet machine, before (step 3, #255) and after (#281). Graphics memory is the card's peak use
during the run less its use before, read with `nvidia-smi` every 2 s.

| | Before | After |
|---|---|---|
| First frame | 73.4–74.5 s | 4.4–4.6 s |
| Graphics memory | about 3.2 GB | about 1.3 GB |
| Between frames | 24.3–26.2 ms | 24.5–25.7 ms |

- **Why it was slow:** placing a block instance remade its body in the engine, so each of the
  2,000 trees was a new body, meshed again. Now an instance that only moves, turns, scales evenly
  or mirrors shares its body's faces, and Bevy holds one mesh per shape and draws every copy at
  its place.
- **Spec targets (§2):** first frame under 5 s met. Graphics memory under 1 GB not yet: what is
  left is mostly Curva's lines (see the next section). The time between frames is still
  snapping (#130).

## Circles drawn from their axes (17 November 2026, display-on-Bevy step 4, #153)

Where *Large*'s graphics memory went after copies were drawn once, read by printing each upload:
Curva's lines were 468 MB (14.6 million line ends of 32 bytes). Of those, the 40,000 circles took
328 MB (128 segments each), the 10,000 splines about 100 MB, and the edges of all solids and trees
only 38 MB. An empty scene already takes about 800 MB: the window, Bevy and its lighting.

Now a whole, undashed circle is one entry of 56 bytes, and the graphics card works out its 128
segments as it draws. *Large* on the RTX 3060, release build, two runs each, alternating, same
machine and hour; graphics memory is the card's use above its use before, read with `nvidia-smi`
every second, its peak and its steady level over the run's second half.

| | Before (#281) | After |
|---|---|---|
| Graphics memory, steady | 1312 MiB | 800 MiB |
| Graphics memory, peak | 1440 MiB | 800 MiB |
| Card time for Curva's lines | 12.85–12.91 ms | 11.49–11.58 ms |
| First frame | 4.5–5.6 s | 4.4–5.3 s |
| Between frames | 25.3–32.3 ms | 24.3–25.7 ms |

- **Spec target (§2):** graphics memory under 1 GB is met; the scene now costs about what an
  empty one does (the card's driver hands memory out in large blocks, so smaller changes do not
  show). Other builds were running during the first pair of runs, so its frame times are slower.
- Pictures for agents and sheets still draw circles as segments; only the window's views draw
  them from their axes.

## Far from the origin (17 November 2026, display-on-Bevy step 4, #225)

A window scene is now measured from a point near the model. *Far* is *Large* moved 500 km from the
origin; on the RTX 3060, release build, two runs each:

| | *Large* | *Far* |
|---|---|---|
| First frame | 4.5–4.9 s | 4.5 s |
| Between frames | 24.3–27.3 ms | 23.4–23.6 ms |
| Card time for Curva's lines | 11.50–11.56 ms | 11.50–11.54 ms |
| Graphics memory, steady | 799 MiB | 799 MiB |

*Far* costs the same as *Large*. Whether it shimmers is now a test, not a look by eye: a small model
500 km out draws the same picture as at the origin, through Curva's lines and through Bevy
(`far_from_the_origin_draws_as_at_the_origin`, `far_from_the_origin_bevy_draws_as_at_the_origin`).

## Building a plan (17 November 2026, Live plans step 3, #203)

A plan is Make2D from the top with a clipping plane at 1.2 m keeping what is below (spec
`live-plans.md` §6). Release build on the owner's machine, with other builds running, so times
vary by about 10%. Measured with `cargo test --release -p curva-app plan_build -- --nocapture`,
which names the scene in `PLAN_SCENE` (the test house by default).

**The test house** (26 solids, the plan 70 to 82 lines and fills):

| Step | Before | After |
|---|---|---|
| Cutting each solid at the plane, for fills and cut lines | 158 ms (each cut done twice) | 80 ms (once) |
| Clipping the solids at the plane | 103 ms | 58 ms |
| Hidden lines | 56 ms | 48 ms |
| Putting the drawing in the model | under 1 ms | under 1 ms |
| **Whole plan** | **319–321 ms** | **187–212 ms** |

- Each cut through a solid was worked out twice, once for its fill and once for its cut lines; now
  once.
- **A bug was found and fixed on the way (#308):** a clipping plane that misses a solid was taken
  as cutting it, so solids wholly above the cut, such as the upper floor's slab, were drawn in the
  plan. The fix also skips the geometry engine for those solids, which is most of the clipping
  step's saving. The plan changed with that fix (now 22 solids drawn, not 26); the speed changes
  here leave it identical, line for line.
- Where lines cross is now found through a grid of cells, so only lines near each other are
  compared, in the same order: identical results on five test scenes in four views.
- **Not faster: cutting the solids on all cores.** Run side by side, each cut took 3 to 15 times
  longer than alone, so the whole took as long. The geometry engine seems to do one cut at a time
  inside; worth finding out why.

**The *Large* scene** (10,000 solids, 50,000 curves) did not finish:

| Step | Time |
|---|---|
| Cutting and clipping the solids | 15–19 s |
| Each solid's edges and silhouettes | 60–78 s |
| Where lines cross | over 12 minutes; stopped |

Finding the edges takes 6 to 8 ms a solid, and the dense curves of *Large* overlap so much that
working out their crossings, not finding which might cross, is what takes the time.

**Against the targets (§6):** the test house opens in 0.2 s (target 1 s), and an edit to one wall,
with step 4's kept results, would redo about 7 ms of cutting plus the hidden lines near it, inside
the 50 ms target. *Large* is far from its targets (open under 5 s, edit under 0.1 s) with the
present methods; see the report on #203.

### *Large*, first fixes (17 November 2026, #317)

- **Where lines cross: 700 s → under 1 s.** Counted on *Large*: 210,000 pairs of lines overlap,
  and all but 5,000 take no time. Those 5,000 are the cylinders' top and bottom circles, which lie
  exactly on each other seen from above; each pair took about 140 ms, compared point by point.
  Lines lying on each other already did not cross when straight; now curves do the same. The
  five hidden-line test scenes come out byte for byte the same (and run in 53 s, not 89 s).
- **Edges: far fewer trips to the geometry engine.** A moved copy of a solid (all of *Large*'s
  solids are copies of 100 shapes) asked the engine to copy, place and describe it again each
  time its edges, face kinds or face directions were wanted: about 26 times for a box. It now
  keeps the description once read. Not timed on its own yet.
- **Why cutting does not use all cores:** the geometry engine (solidcore-ops) passes every call
  through one lock, so only one runs at a time. Changing that is upstream's work.
- **Still not finishing:** with both fixes *Large* ran past 40 minutes and was stopped. The time
  now goes to a later step, most likely deciding which pieces of line are hidden (a ray test for
  each piece). Next for #317.
- The test house's plan is unchanged, line for line (193 ms).

### *Large* finishes (18 November 2026, #317 part 2)

Timed step by step on *Large* with part 1's fixes in, the hidden lines took 43 s, but the next
step, leaving out lines drawn twice, ran past 48 minutes: it compared each of 100,000 drawn lines
with every line kept before it, curves point by point. It now compares only lines near each other
(a grid of cells), which gives the same result.

| Step on *Large* | Before #317 | Now |
|---|---|---|
| Each solid's edges and silhouettes | 60–78 s | 7 s |
| Where lines cross | 700 s | 2 s |
| Setting up the visibility tests | not reached | 10 s |
| Which pieces are hidden | not reached | 23 s |
| **Whole plan** (75,000 lines and fills) | **did not finish** | **122 s** |

The test house's plan and the five hidden-line test scenes come out byte for byte the same (the
house in 190 ms).

**Against the targets:** *Large* should open in under 5 s; it takes about 2 minutes, so it is
still some 25 times too slow, though it now finishes. What remains: cutting and clipping the
10,000 solids (15–19 s, one at a time because of the engine's lock), the visibility tests (33 s),
and about a minute not yet broken down (likely putting 75,000 objects into the model). Live plans
step 4 keeps results between edits, which is what the edit target (0.1 s) depends on.

### *Large* in 26 s (18 November 2026, #317 part 3)

Timed stage by stage, the 122 s went: cutting 15–19 s, setting up the visibility tests 12 s, the
visibility tests 31 s, leaving out lines drawn twice 27 s, and putting the 75,000 lines into the
model 41 s. Each was doing far more than it needed:

| Stage on *Large* | Part 2 | Part 3 | What changed |
|---|---|---|---|
| Cutting | 15–19 s | 4.6 s | a solid whose box lies wholly on one side of the plane is not sent to the engine |
| Setting up the visibility tests | 11.7 s | 0.1 s | each shape read once for all its copies, the ray carried back to it |
| The visibility tests | 31.5 s | 15.5 s, then on every core | a tree of boxes: a ray only tries the solids it passes |
| Leaving out lines drawn twice | 26.7 s | 4.5 s | only lines whose boxes overlap are compared closely |
| Measuring the drawing | 6.5 s | none | only when drawing from a view, where it is used |
| Putting the lines into the model | 40.6 s | 0.2 s | each layer's lines moved onto it together, not one at a time |
| **Whole plan** | **122 s** | **26 s** (twice: 26.5 s, 25.9 s) | |

The test house's plan and the five hidden-line test scenes come out byte for byte the same (the
house in 184 ms).

**Against the target** (open under 5 s): about 5 times too slow. What remains is mostly edges,
crossings and cutting, which go through the geometry engine one call at a time (its lock). A
solidcore patch letting each thread run on an engine of its own is written and tested locally, for
part 4.

### Every core, on an engine of its own (19 November 2026, #317 part 4)

The geometry engine ran one call at a time behind one lock for the whole program. Curva now carries
a patched copy of the engine's `solidcore-ops` that gives each thread an engine of its own (decision
0037, offered upstream as tangency-labs/solidcore#3358; the copy is deleted once solidcore has the
fix, #381). The solids of an opened `.3dm`, each solid's cut in a plan and each solid's lines in a
hidden-line drawing are now worked on every core.

Opening the owner's ten test `.3dm` files (kept private, named here by size), release build, 12
cores, against main the same day. Exactly the same objects come in, and the same few are left out:

| File | Before | After |
|---|---|---|
| 8 MB | 6.3 s | 2.3 s |
| 17 MB | 0.5 s | 0.14 s |
| 44 MB | 49 s | 39 s |
| 82 MB | 38.5 s | 9.1 s |
| 118 MB | 7.4 s | 1.5 s |
| 357 MB | 476 s | 136 s |
| 483 MB | 358 s | 96 s |
| 595 MB | 170 s | 57 s |
| 626 MB | 189 s | 22 s |
| 838 MB | 902 s | 377 s |

Plans: the test house in 89 ms instead of 184 ms, *Large* in 21 s instead of 30 s. The 44 MB and
838 MB files still spend most of their time on a few very large single solids, which one core
builds alone.

## The plan build again, on current main (12 December 2026, #203 and #317)

Main is b78799d (origin/main, checked 12 December), so these runs are also #317's measurement on current main. The crossing change (#203, branch `203-plan-speed`) is built on b78799d. The runs are release builds of the benchmark `plan_build_of_the_test_house`, base and new alternating, two each. The machine was busy throughout: 87% CPU on average, with 14 other compiler and busy processes on average (21 at most). Times move a lot between runs: the test house from 128 to 235 ms, *Large* from 23 to 29 s.

| Scene | Base, two runs | With the crossing change, two runs | Output |
|---|---|---|---|
| Test house (82 objects) | 235 ms, 131 ms | 129 ms, 128 ms | the same, byte for byte, both runs |
| *Large* (75,000 objects) | 24.6 s, 23.8 s | 28.6 s, 23.3 s | the same, byte for byte, both runs |

The crossing change works out where lines cross on every core and applies the results in the same order, so the output stays the same. Its speed effect is not separated from the load, and no gain shows above the spread, so it is not claimed as one. A new test checks it against the one-line-at-a-time loop on a grid of circles and squares; all 327 kernel tests pass.

Where *Large*'s time goes: one run with stage timers, added for that run only, under heavier load (41 s in all, against 23–29 s above), so read the sizes rather than the sums.

| Stage | Time | How it runs |
|---|---|---|
| Edges and silhouettes | 2.7 s | mostly on every core |
| Projecting the lines | 3.0 s | one at a time |
| Where lines cross | 4.0 s | on every core |
| Which pieces are hidden | 11.3 s | on every core |
| Leaving out lines drawn twice | 11.8 s | one at a time, in order |

These add up to 32.8 s. Cutting, clipping and putting the lines into the model take the rest of the run.

**Against §6 (open a plan never opened before):** the test house, 0.13 s against under 1 s, meets its target. *Large*, 23–29 s against under 5 s, is about five times over. The target stays as written in §6; today's 23–29 s stands until a redesign is scheduled. Its two largest stages are each over 10 s. Leaving out lines drawn twice depends on the order of the lines, so it cannot simply be split across cores. Projecting the lines looks independent for each line, so it could run on every core with the same result; not tried yet.

## Snapping searches only what could win (17 November 2026, #130)

Snapping offers the nearest snap within reach of the cursor. A meeting point lies on both its
segments and a perpendicular foot on its own, so once the nearest place (an end, a middle, a centre)
is known, only segments nearer the cursor than it can give a nearer point; the rest are no longer
searched, and the tree of object boxes skips them too. A test compares the result with searching
everything at 4,900 cursor positions over a tangle of lines and circles.

Measured as the benchmark measures it (every snap on, cursor in the middle of the Perspective view),
RTX 3060, release build, two runs each:

| | Before | After |
|---|---|---|
| *Large*, snapping per frame | 20.6 ms | 3.6–4.2 ms |
| *Large*, between frames | 24.0–24.5 ms | 16.2 ms |
| *Large*, processor's work per frame | 25.2 ms | 8.9–9.6 ms |
| *Medium*, snapping per frame | 0.48 ms | 0.23 ms |

On *Large* the whole scene is in view, so the cursor still has thousands of ends, middles and
centres within reach; they are most of what remains. #130's aim of under 1 ms is not met yet.
16.2 ms between frames is the screen's own rate (60 a second), so frames now wait for the screen.

## Snapping searches outwards from the cursor (20 November 2026, #130)

With a whole large scene in view, thousands of snap places lie within reach of the cursor; each
was measured and all were sorted to find the nearest. Snapping now searches the tree of places
nearest first and stops at the first place seen that nothing still unsearched can beat, taking the
same place as before, ties included (a test compares it with trying every place in order). The trees
are also made on a thread of their own as soon as the model is drawn (`prepare_snapping`), so the
first snap after a change rarely waits for them.

The benchmark's figure used to be an average that included the first snap, which makes the trees
(half a second on *Large*); it now leaves out the opening frames, as the frame gaps do, and prints
the first snap on its own. Both rows below are measured that way, RTX 3060, release build, two runs
each, the same in both:

| | Before | After |
|---|---|---|
| *Large*, snapping per frame | 1.19 ms | 0.14 ms |
| *Large*, the first snap | 523 ms | 338–390 ms |
| *Medium*, snapping per frame | 0.08 ms | 0.06 ms |

#130's aim of under 1 ms on *Large* is met. The first snap in the benchmark comes straight after the
model is drawn, so it still waits for most of the trees; in use, the pointer moves later.

## Selecting under 1 ms (17 November 2026, display-on-Bevy step 5)

The spec asks that a frame after a selection change take under 1 ms more than an ordinary one.
`--select` selects and clears an object every 10 frames; the figure is the slowest gap between
frames in the few frames after each change, against the usual gap. RTX 3060, release build, two
runs each, with snapping already sped up (#321):

| | Usual gap | After a selection change |
|---|---|---|
| *Large*, a solid selected | 16.1 ms | 16.3 ms |
| *Medium*, a solid selected | 5.6–6.1 ms | 6.0–6.8 ms |

Before, on main without the snapping change, *Large* went from about 27–30 ms to 52–59 ms after a
change. Two causes: Bevy was handed a material for every part in every view at each change (12,000
parts on *Large*, 1–2 ms a view in Curva and more in Bevy, which redid each part handed to it),
now only for the parts of objects whose selection changed; and the benchmark itself listed every
selectable object at each change, 10 ms on *Large*, which a click never does, now once. The
benchmark now selects a solid when there is one, as that is the case that recolours Bevy's
surfaces.

### Choosing by box and boundary (5 December 2026)

`examples/pick_costs.rs` times choosing over a scene like *Large* (40,000 circles, 10,000 splines,
10,000 solids copied from 100 shapes, 2,000 instances of a tree block of two solids), seen whole
from the top in a 1920 × 1080 view: a box 100 pixels across in the middle and a box round
everything, as a window and as a crossing box, and boundaries of 40 corners bending in and out,
100 pixels across and round most of the view.

On main, each piece an object is drawn as (an edge, a curve) looked through every piece for its
object's others, so the time grew as the square of the pieces, and a crossing box asked, for each
surface, whether its object could be picked by going through every object. Both are now one pass:
a table of where each object stands in the list, and a set of what can be picked. Every point was
also put on screen by working the camera out again (`Camera::project`), now worked out once for
all of them, and every triangle of every surface was tested against the region, now only those of
bodies whose box shows over the box round the region, and of those only the triangles that do. A
window boundary checks each piece's lines only against the edges near it, and one point: when no
line meets the boundary, the piece lies on one side of it. Main's crossing box took faces in every
style, as Shaded does now.

Main and then this, release builds, one after the other with other streams' builds running (13
build processes during the second run), so a few tens of milliseconds either way are noise. Main
had no boundaries.

| Over the *Large*-like scene, seen whole | Main (faces always) | This, Wireframe | This, Shaded |
|---|---|---|---|
| Window, a 100-pixel box (2,425 objects) | 3,122 ms | 54 ms | 56 ms |
| Crossing, a 100-pixel box (2,544 objects) | 10,144 ms | 105 ms | 99 ms |
| Window, a box round everything (62,000) | 4,211 ms | 63 ms | 63 ms |
| Crossing, a box round everything (62,000) | 2,647 ms | 61 ms | 80 ms |
| Window, a 100-pixel boundary (910) | | 153 ms | 120 ms |
| Crossing, a 100-pixel boundary (1,297; 1,305 in Shaded) | | 100 ms | 336 ms |
| Window, a boundary round most of the view (61,271) | | 193 ms | 211 ms |
| Crossing, a boundary round most of the view (61,413) | | 83 ms | 122 ms |

## Memory on *Large*: copies share their mesh for picking (18 November 2026, #153)

Curva's main memory on *Large* was mostly copies of the same meshes. Each copy of a body kept
its own mesh moved into place, just so a click or snap could test its triangles, although Bevy
already drew all copies from one shared mesh. And every object's points were held twice: once
as last drawn (so unchanged objects are not worked out again) and once in the list the window
draws from. Now picking and snapping move a shared mesh's corners into place when they look at
them, and the points are held once and shared by both lists. `--orbit-benchmark --scene large`,
release build, RTX 3060, peak memory as Windows reports it, two runs each:

| | Peak memory in use (working set) | Peak memory reserved (private bytes) | Work per frame |
|---|---|---|---|
| Before | 2,117–2,436 MB | 3,793–3,794 MB | 9.7–11.5 ms |
| After | 1,305–1,511 MB | 2,804–2,827 MB | 9.1–9.3 ms |

About 1 GB less. Frames did not get slower: moving corners into place costs nothing that shows
here. (The memory-limit work for the graphics card, spec step 13, is separate.)

## Bevy's fixed cost per frame (23 November 2026, display-on-Bevy step 5)

Where an empty scene's 3 ms of work a frame goes, timed inside Bevy's update (release build,
RTX 3060, Vulkan, one view): Bevy's main step 0.29 ms, handing the scene to its drawing step 0.14
ms, its drawing step 1.23 ms; the rest (about 1.4 ms) is Curva's own window, panels and lines.
Inside the drawing step: preparing the frame's buffers and lights 0.42 ms, recording the passes
0.13 ms, and handing the recorded frame to the graphics card's queue 0.36 ms, almost all of it
the graphics driver's (Vulkan; DirectX 12 was much slower, 4.6 ms a frame in all).

Two changes, measured with the old and new builds run in turn (median of five runs; three on
*Large*), while other builds were running on the machine:

- **Bevy's schedules run on one thread:** handing each system to another thread and waiting for
  it cost more than the systems themselves. Systems that split their own work across threads
  still do. A new view's first picture then needs one more update (three, not two), as Bevy
  readies its pipelines in another order; changes to a view already drawn still show on the next
  picture (a new test checks faces, a shape and a new look).
- **One light cluster per view:** Curva lights with sun-like lights only, which reach everywhere,
  so sorting lights into Bevy's thousands of regions of the view found nothing. Turning clusters
  off altogether stops Bevy drawing the view, so one cluster it is.

| Work per frame | Before | After |
|---|---|---|
| Empty scene | 3.38 ms | 2.82 ms |
| *Medium* | 4.00 ms | 3.73 ms |
| *Large* | 7.00 ms | 6.87 ms |

*Large*'s frames stay at the screen's own rate (16.2 ms). What is left of Bevy's cost is mostly
the graphics driver taking the frame and Bevy preparing buffers it sends each frame; trimming
those would mean changing Bevy itself.

## The *Meshes* scene (23 November 2026, display-on-Bevy step 5)

`curva --orbit-benchmark --scene meshes`: 16 mesh objects, each a ring (torus) of 350 by 1,400
quads, 15.68 million triangles in all (spec target: under 16 ms a frame and under 1 GB). RTX
3060, Vulkan, release build, three runs each, Bevy's schedules on many threads and on one, run in
turn:

| | Many threads | One thread |
|---|---|---|
| Between frames (median) | 33.6, 33.7, 33.7 ms | 33.7, 33.7, 33.7 ms |
| Work per frame | 14.1, 13.0, 13.0 ms | 13.7, 12.8, 12.7 ms |
| First frame | | 11.3, 11.4 s |

One thread is as fast as many on this scene. **The first measurements (29–31 ms) were wrong:**
Bevy drew no faces at all. It packs meshes into shared buffers it lets grow to 512 MB, past the
256 MB a buffer may hold on Curva's device; once a scene's faces passed 256 MB the buffer was
refused without a word, and Bevy drew nothing, background included. Its buffers are now kept
within the device's limit and no mesh it is handed is larger than half of it, so the faces show.

The target is not met: the graphics card spends about 27.7 ms a frame on Curva's lines, which
here are the meshes' edges, every triangle's outline drawn as a smoothed line; Bevy's faces add
about 4 ms. The first snap took 14 s and snapping 9.6 ms a frame, over the meshes' 7.8 million
points. These are the next things to look at for meshes.

### Meshes' wires as plain one-pixel lines (23 November 2026)

Rhino 8 draws a mesh's wires in Shaded and Wireframe (its display modes' "Show mesh wires", mesh
wire thickness 1), so Curva keeps them; at this density both bury the surface under its wires
(Rhino's rings come out solid black, Curva's solid white). Curva drew them as smoothed lines, six
corners a segment; they are now plain one-pixel lines, two corners a segment, as a mesh has
millions. Two runs:

| *Meshes* | Smoothed wires | One-pixel wires |
|---|---|---|
| Between frames (median) | 33.6, 33.7 ms | 16.6, 16.6 ms |
| Curva's lines on the card | 27.7 ms | 10.6 ms |
| Work per frame | 12.9–15.0 ms | 14.0, 14.3 ms |

16.6 ms is the screen's own rate, so the target of 16 ms is met as far as the screen shows.
Rhino 8 on the same 16 rings, timed by drawing the view into a 1920 × 1080 picture 15 times
(which adds copying the picture back): about 84 ms a frame in Shaded.

### Big meshes' silhouettes in Wireframe (2 December 2026, #824)

`curva --orbit-benchmark --scene meshes --wireframe`, RTX 3060, Vulkan, release build, before and
after run in turn, three times each. Other builds were running on the machine, so the times between
frames are noisy; the graphics card's own times agreed within 0.3 ms.

| *Meshes*, Wireframe | Before (no silhouettes) | After |
|---|---|---|
| Curva's lines on the card | 11.2, 11.3, 11.4 ms | 12.8, 12.8, 12.8 ms |
| Between frames (median) | 44.5, 47.5, 51.4 ms | 43.9, 45.8, 46.4 ms |
| Curva's own memory while orbiting | about 11.7 GB | about 12.1 GB |
| Curva's graphics memory while orbiting | 3.4 GB | 3.4 GB |

By its size a ring's turns and points take up to about 24 MB on the card, 380 MB for the 16. The
graphics memory Windows reports did not grow by that; probably they fit in blocks already set aside
while loading, which was not checked. Placing every turn, as smaller meshes do, would take about
67 MB a ring.

The time between frames is far above the 16.6 ms of 23 November, before and after alike: snapping
now takes about 35 ms a frame here, against 9.6 ms then. That is not from this change; the
next section has its cause and fix (#867).

### Snapping over big meshes (3 December 2026, #867)

`cargo run --release -p curva-viewport --example snap_costs`: 16 mesh rings of 980,000 triangles, the
view turning a little before each of 60 snaps. The cursor is between rings, with the nearest rim up to
12 pixels away, as in the *meshes* benchmark. Average per snap, one run before and two after, other
builds running on the machine:

| Snaps on | Before | After |
|---|---|---|
| Int alone | 31.4 ms | 9.3, 9.6 ms |
| Perp alone | 8.6 ms | 3.6, 3.5 ms |
| None | 1.4 ms | 0.0 ms |
| The kinds on at first | 31.2 ms | 9.2, 9.2 ms |

With the cursor on a ring, the kinds on at first take 7.0 and 7.6 ms after, 21.6 and 26.4 ms the
slowest; that was not measured before the change.

### The *Meshes* scene again (5 December 2026)

`curva --orbit-benchmark --scene meshes`, RTX 3060, release build without debug information, no
other build running. Main as of 2e8b8ab, then with snapping pairing only the segments near enough
(#867 follow-up), run in turn:

| *Meshes* | Shaded, main | Wireframe, main | Wireframe, after |
|---|---|---|---|
| Between frames (median) | 24.4, 24.3 ms | 18.7, 17.8, 17.9, 19.2 ms | 15.2, 15.1 ms |
| Snapping per frame | 9.4, 10.1 ms | 9.9, 9.5, 9.5, 10.8 ms | 6.0, 5.9 ms |
| Work per frame | 15.6, 16.7 ms | 16.4, 15.6, 15.6, 18.0 ms | 12.1, 11.9 ms |
| Curva's lines on the card | 11.3, 11.0 ms | 12.9, 12.8 ms | (not changed) |

On 23 November the frame gap was 16.6 ms in Shaded, before Knot and Vertex snaps (#692) slowed
snapping here to about 35 ms; #867 brought that back. Wireframe now meets the 16 ms target. Shaded
is held by the graphics card: the frame gap is well above the processor's work.

`snap_costs`, the default snaps, per snap, main then after, two rounds in turn: between rings 9.6
and 10.7 ms, then 5.9 and 6.3 ms; on a ring 7.1 and 9.1 ms, then 5.0 and 5.4 ms. Perp alone on a ring
measured 8.0 and 12.7 ms on main and 11.6 and 11.9 ms after: too noisy to say whether it changed.

### Meshes' wires from each mesh's points (5 December 2026)

The same scene and machine, nothing else building, main (with #923) and then with meshes' wires
drawn from each mesh's points (`mesh_wires.rs`), run in turn:

| *Meshes* | Shaded, main | Shaded, after | Wireframe, main | Wireframe, after |
|---|---|---|---|---|
| Between frames (median) | 23.8, 23.8 ms | 18.4, 18.4 ms | 14.8, 14.8 ms | 10.8, 10.9 ms |
| Curva's lines on the card | 10.6, 10.6 ms | 5.2, 5.2 ms | 12.6, 12.6 ms | 6.9, 6.9 ms |
| Work per frame | 10.3, 10.1 ms | 10.6, 9.7 ms | 9.7, 9.8 ms | 9.7, 9.8 ms |

Memory while orbiting in Shaded, read per program from Windows' counters: graphics memory at its
peak 3.6 GB on main, 2.7 GB after; Curva's own about 12.5 GB on main, about 9.6 GB after.

Shaded stays over the 16 ms target, held by the graphics card: with Curva's lines at 5 ms, most of
its time is Bevy drawing the 15.7 million triangles.

### Backs left out where none can show (5 December 2026)

The same machine, release builds without debug information, main (33409b7) and then with closed
shapes' backs left out where none can show (`pilot/scene/backs.rs`), run in turn:

| | Main | After |
|---|---|---|
| *Meshes*, Shaded, between frames (median) | 18.0, 17.9 ms | 13.6, 13.4 ms |
| *Meshes*, Wireframe, between frames (median) | 10.8, 10.8 ms | 10.7, 11.0 ms |
| *Medium*, between frames (median) | 5.8 ms | 5.9 ms |
| *Large*, between frames (median) | 22.2, 22.2 ms | 20.8, 20.9 ms |
| *Large*, Curva's lines on the card | 16.45, 16.45 ms | 16.44, 16.50 ms |

Other streams' builds and tests ran during most of these runs (not the Wireframe ones), so the
processor's work per frame cannot be compared: it ranged from 12.5 to 14.7 ms on *Large* for main
alone. The frame gaps on *meshes* and *Large*, which the graphics card holds, agree with an earlier
quiet run of a first version of the change: *meshes* 17.9 and 18.0 ms on main, 13.4 and 13.5 after;
*Large* 22.1 and 21.0 ms. Wireframe draws no faces in Bevy, so it does not change.

*Meshes* in Shaded now meets the 16 ms target. On *Large*, Bevy's faces take about 1 ms less.

### Meshes drawn from shared positions (5 December 2026)

Each corner of each mesh triangle had a position of its own, with its own normal: on *meshes*, 47
million positions for 15.7 million triangles, where the rings have 7.8 million points. Corners of
one point now share a position wherever they carry the same normal and colour (`meshes.rs`). The
same machine, release builds without debug information, main (a080af8, with the backs left out)
and then with this, run in turn. Memory is each program's peak, read from Windows' counters twice a
second through the run. Other streams' builds and tests ran during all runs but the first, so the
processor's work per frame cannot be compared.

| *Meshes* | Shaded, main | Shaded, after | Wireframe, main | Wireframe, after |
|---|---|---|---|---|
| Between frames (median) | 13.4, 13.5 ms | 11.5, 10.5 ms | 12.9, 12.4 ms | 13.0, 11.7 ms |
| Graphics memory at its peak | 2.67, 2.61 GB | 1.42, 1.36 GB | 2.86, 2.86 GB | 1.86, 1.86 GB |
| Curva's own memory at its peak | 9.64, 10.40 GB | 6.37, 6.48 GB | 10.21, 9.52 GB | 6.75, 6.75 GB |
| First frame | 21.9, 21.7 s | 23.2, 21.1 s | 20.8, 23.6 s | 21.3, 21.8 s |

Curva's lines on the card did not change (5.1 to 5.3 ms in Shaded, 6.8 to 6.9 ms in Wireframe).
*Large* has no meshes and did not change: 20.8 and 21.0 ms between frames, graphics memory 1.11 GB
both times, Curva's own 3.65 and 3.67 GB.

An empty scene takes 1.05 GB of graphics memory by the same counters (the window, Bevy and its
lighting), so the rings now take about 0.3 to 0.4 GB in Shaded, from about 1.6 GB, and about
0.8 GB in Wireframe, which also holds their silhouettes. The first frame stays at about 22 s on
*meshes*. *Large*'s, 16.7 and 17.7 s here, was 4.4 to 5.6 s in November on a quiet machine; it is
to be measured again on one.

### The first picture (5 December 2026)

**What "first frame" measured.** The benchmark's line gave the time its first frame began. That
frame then works the whole scene out before drawing it, on *Large* for about 10 s more. The line now
gives the **first picture**: when the second frame begins, once the first is drawn. Every "first
frame" above was measured the old way.

**Two passes before it.** The benchmark worked the whole scene out once to frame the views, before
the window's first frame, and the first frame worked it out again. The first frame now frames the
views from what it works out (`Curva::frame_benchmark`), so there is one pass.

**What a pass spent its time on**, found with timers in local builds:
- *Snap ties* (#296, #793, 26 November): each snap site of a curve found the place it lies on by
  working out every place of its kind on the curve again. A spline's middle needs its length and
  three nearest-point searches, so *Large*'s 10,000 splines took about 6.4 s. A polyline's corners
  and segment middles were worked out once for every corner, so its time grew as the square of its
  corners. Each kind of place is now worked out once per curve and, past 8, found by its exact
  point (`snap/ties.rs`). The ties are the same to the last digit: a test checks them against the
  old way over points, lines, polylines that double back, closed polylines, circles, arcs, open and
  closed splines, and compound curves whole and by segment.
- *Curves one after another:* a curve drawn again needs nothing held between objects, so curves are
  now worked out on all the processor's threads at once (12 here, `outlines/space.rs`). Other
  objects still go in turn. What each draws is added in the model's order as before; a test draws
  a mixed model both ways and compares.

The same machine, quiet (no other stream's build or test ran), release builds without debug
information. Main is 4cee4b8, and this is that with the change. The first-picture times come from
local builds of both with timers; the times per frame from builds without them (main's from
de42c5a, whose drawing is the same).

| | *Large*, main | *Large*, this | *Meshes*, main | *Meshes*, this | *Medium*, main | *Medium*, this |
|---|---|---|---|---|---|---|
| First frame begins | 16.8 s | 3.6 s | 20.3 s | 1.6 s | 39.0 s | 37.4 s |
| Working out the scene in it | 8.6 s | 7.1 s | 17.4 s | 17.2 s | 0.1 s | 1.8 s |
| **First picture** | **29.2 s** | **14.5 s** | **46.7 s** | **26.4 s** | 39.8 s | 39.9 s |

Without timers, this gave first pictures of 14.6 and 11.1 s on *Large*, 26.1 s on *meshes* and
39.0 s on *Medium*. *Medium*'s pass is short, but on main the pass before the window had meshed
its 500 solids already. Making that scene takes 37 s, so its first picture does not change.

| Without timers | Main | This |
|---|---|---|
| *Large*: between frames (median), work per frame, Curva's lines on the card | 20.9, 20.9 ms; 12.6, 12.4 ms; 16.45 ms | 20.9, 20.9 ms; 14.0, 12.4 ms; 16.42 ms |
| *Medium*: the same | 4.9 ms; 4.6 ms; 1.51 ms | 5.0 ms; 4.7 ms; 1.53 ms |
| *Meshes*: the same | 10.5 ms; 9.5 ms; 5.26 ms | 10.5 ms; 9.5 ms; 5.27 ms |

**Where *Large*'s 14.5 s go now:** 3.6 s before the first frame, 3.0 s of it making the scene;
7.1 s working it out, of which the curves on all threads take 0.9 s and the other objects in turn
5.6 s, 5.2 s of that on solids' exact edges for snapping (`Body::edge_curves`, one solid at a
time); 0.8 s for the scene's parts (`SceneParts::shared`); then 2.9 s until the second frame,
drawing the first, as on main. *Meshes*' 17 s are its 16 rings drawn in turn. Next: solids, and
blocks of them, drawn on all threads too.

### Solids on all threads (6 December 2026)

After curves, *Large*'s pass spent 5.1 s on its 10,000 solids' exact edges for snapping
(`Body::edge_curves`), one solid at a time. Solids, surfaces and instances of blocks holding only
curves, solids and surfaces now go on all threads too, in runs, each with a cache of its own
(`outlines/space.rs`). The geometry engine is one for the whole program, behind a lock: drawn that
way at first, the threads waited for one another, 63 s of their time for no gain. Each run now asks
an engine of its own (`curva_kernel::parallel::on_own_engine`), as importing and repairing do.

The same machine, quiet, release builds without debug information, main 49337ee against this. The
timers' runs come from local builds of both with timers; the first pictures without timers from
builds without them.

| | *Large*, main | *Large*, this | *Medium*, main | *Medium*, this |
|---|---|---|---|---|
| Working out the scene | 7.0 s, 6.9 s | 3.0 s, 2.8 s | 1.8 s | 1.9 s |
| Of which solids' exact edges | 5.1 s, in turn | 8.0 s of the threads' time | 0.01 s | 0.02 s |
| **First picture** (without timers) | **12.3 s, 12.9 s** | **9.5 s, 9.3 s** | 39.4 s | 40.7 s |

*meshes*' first picture is unchanged (26.3 s against 26.6 s). The work per frame stays within the
runs' spread (12.3 to 15.0 ms on *Large* both ways).

What *Large*'s first picture still waits for: making the scene (2.7 s, the benchmark's own), the
parts handed to the graphics card (0.8 s; making them at once saved only 0.1 to 0.2 s), drawing the
first frame (0.7 to 2 s, the graphics pipelines made in it among it), and the exact edges, still
8 s of the threads' time, which copies of one shape could share (#963).

### Meshes on all threads (6 December 2026)

*meshes*' pass drew its 16 rings, 980,000 triangles each, one after another. Meshes now go on all
threads too (`outlines/space.rs`). Runs had at least 64 objects each, so the 16 rings would all
have gone in one run on one thread: a mesh now counts as one object for each thousand faces, so
each big ring goes in a run of its own, while small objects still share runs. Drawn one per run
on all threads at once, the rings did not raise the memory peak.

The same machine, release builds without debug information, main with #970 against this, run in
turn both ways round. The first three runs had nothing else building; the last three ran while
another stream built (14 builds or tests running).

| *meshes* | main | this |
|---|---|---|
| **First picture**, quiet | **26.7 s** | **15.7 s, 13.7 s** |
| **First picture**, busy | **35.2 s, 36.4 s** | **18.7 s** |
| Time between frames (median) | 10.4 to 14.4 ms | 10.3 to 13.3 ms |
| Private memory peak | 6.34 to 6.45 GB | 6.32 to 6.45 GB |
| Graphics memory peak | 1.36 to 1.42 GB | 1.36 to 1.42 GB |

*Large* and *Medium* hold no meshes, so their runs are split as before (*Large* 8.1 s, busy).

### Copies share their exact edges (7 December 2026, #963)

*Large*'s exact edges for snapping still took 8 s of the threads' time. Its 10,000 solids are
copies of 100 shapes, and each copy worked its edges out from its own record. A shape now works
them out once, from its faces as made, and keeps them beside its shared display mesh; each copy
only places them (`Body::edge_curves` and `Body::edge_curve`, `body_edges.rs`).

`cargo run --release -p curva-kernel --example body_costs`, main dce6dcd against this, three runs
each in turn both ways round while other streams built (3 to 5 compilers running): the rounded box
above, moved.

| | Main | This |
|---|---|---|
| Its exact edges, the first time | 6.6 to 7.1 ms | 2.2 to 2.4 ms |
| The same again (average of 20) | 2.1 to 2.2 ms | 0.014 to 0.016 ms |
| The exact edges of 100 new copies of it (average of 5) | 555 to 801 ms | 1.4 to 1.8 ms |

`curva --orbit-benchmark --scene large`, release builds without debug information, six runs each
in turn both ways round. Other streams built all the while (7 to 11 compilers running, the
processor 88 to 99 % busy), so every time is longer than on a quiet machine.

| *Large*, busy | Main | This |
|---|---|---|
| **First picture** | **9.6 to 11.2 s** (median 9.9 s) | **8.5 to 9.6 s** (median 8.9 s) |
| Time between frames (median) | 21.3 to 21.8 ms | 21.1 to 22.7 ms |
| Work per frame | 18.9 to 19.8 ms | 18.9 to 22.2 ms |

Four more runs each, with only 3 to 5 compilers running:

| *Large*, quieter | Main | This |
|---|---|---|
| **First picture** | **7.7 to 9.7 s** | **6.3 to 7.4 s** |
| Time between frames (median) | 20.9 to 21.3 ms | 20.9 to 21.1 ms |
| Work per frame | 15.0 to 18.3 ms | 15.3 to 17.8 ms |

In the runs with the same load, the work per frame was 0.3 ms more on this branch (15.3 to 15.4 ms
against 15.0 to 15.1 ms), though it changes nothing done per frame; snapping per frame took 0.37
to 0.38 ms against 0.36 ms.

### Scorecard against the targets (7 December 2026, display-on-Bevy step 5, #227)

**How the first picture is read** (the orchestrator's reading of spec `display-on-bevy.md` §2,
7 December 2026): from when the model is ready, which is the target, and always beside it from when
the window opens, which is what the user waits. The benchmark makes its own model after the window
opens (`starting_panes`), about 3 s on *Large*, so the two differ by that. The benchmark now prints
both. **Graphics memory** is read as the scene's own share above an empty window, which takes
1.05 GB by Windows' counters with nothing in it; both figures are given.

RTX 3060, release build without debug information, main dce6dcd. Other streams were building
(9 builds running), so times are, if anything, slower than on a quiet machine.

| Scene | Target | Measured | Met |
|---|---|---|---|
| *Medium* | No more than 10% slower than before Bevy between frames; faster than Rhino (about 10 ms) | 7.0 ms between frames (4.9 to 5.0 ms quiet, 5 December) | Yes |
| *Large*, speed | Faster than Rhino (about 167 ms) | 20.9 ms between frames | Yes |
| *Large*, graphics card | At or below before Bevy | Curva's lines 16.4 ms, as before | Yes |
| *Large*, **first picture** | Under 5 s | **4.8, 5.0, 5.1 s from the model being ready** (one run 7.2 s); 7.8 to 8.0 s from the window opening (one run 11.0 s) | **On the line** |
| *Large*, graphics memory | Under 1 GB | 1.11 to 1.17 GB in all, so **0.06 to 0.12 GB** for the scene | Yes |
| *Meshes*, speed | Under 16 ms per frame | 12.9 ms between frames (99th percentile 18.3 ms) | Yes |
| *Meshes*, graphics memory | Under 1 GB | 1.36 GB in all, so **0.31 GB** for the scene | Yes |
| *Medium*, first picture (not a target) | | 3.1 s from the model being ready; 48 s from the window opening, nearly all of it making its 500 solids | |

*Far*, selecting and lines were measured in their own steps (above: "Far from the origin",
"Selecting under 1 ms", and the pictures compared pixel by pixel in the viewport tests).

**What *Large*'s first picture still waits for**, from the model being ready: working out the
scene (2.8 s, most of it solids' exact edges for snapping, which copies of one shape could share,
#963 with the features stream), the parts handed to the graphics card (0.8 s), and drawing the first
frame (0.7 to 2 s; #1014 makes Bevy's share of it 135 ms from 470 by readying its pipelines while
Curva opens). With #963 it should be well under 5 s. A stricter clock, from the window opening,
would make it a target for opening speed, under #476.

### Scorecard again on main (20 December 2026, display-on-Bevy step 5, #227)

The same scenes and the same machine as the scorecard above (RTX 3060, Vulkan; a release build with
line tables only), on main with the speed fixes of #1182, #1190 and #1262. One run each, other
streams not building. Rhino's figures are those measured on 16 November, not measured again.

| Scene | Target | Measured now | Rhino 8 | Met |
|---|---|---|---|---|
| *Medium* | Faster than Rhino (about 10 ms) | 5.8 ms between frames (99th percentile 7.2 ms) | about 10 ms | Yes |
| *Large*, speed | Faster than Rhino (about 167 ms) | 21.8 ms between frames (99th percentile 24.0 ms) | about 167 ms | Yes |
| *Large*, graphics card | At or below before Bevy | Curva's lines 17.4 ms (16.4 ms on 7 December) | | Within a run's noise, to watch |
| *Large*, **first picture** | Under 5 s | **2.8 s** from the model being ready, 5.6 s from the window opening | | **Yes** (was 4.8 to 5.1 s) |
| *Meshes*, speed | Under 16 ms per frame | 11.6 ms between frames (99th percentile 15.6 ms) | | Yes |

Not measured this time: graphics memory (nothing uploaded has changed), *Far*, selecting and lines,
which their own tests keep.

**The benchmark waits for the snapping trees on its first snap.** Since #1262 a snap no longer waits
for the trees but tries every place in turn while they are made, which on *Meshes* (1.4 million
places) takes about 20 ms a snap for the six seconds the trees need. The benchmark measures a
settled window, so its first snap now waits as every snap used to (`Outlines::wait_for_snapping`);
*Meshes*' first snap reports 6.1 s. Without that wait the benchmark read 27 ms between frames on
*Meshes*, which was the six seconds of building, not the steady state. A person gets 20 ms frames
for six seconds where they used to get one frozen frame of six seconds.

## Ambient occlusion's cost (6 December 2026, display-on-Bevy step 6, #226)

What a style's Ambient occlusion layer costs on the views Bevy draws (#1027): Bevy's
`ScreenSpaceAmbientOcclusion` at its default quality, Curva's `occlusion-layer` shading, and SMAA
in place of four samples per pixel. `--orbit-benchmark --occlusion` draws the perspective view with
a copy of Shaded with the layer on; the other views stay as they were.

The same machine (NVIDIA GeForce RTX 3060, Vulkan), one release build without debug information,
each scene run four times, layer off, on, on, off. Other streams were building (3 to 7 builds or
tests running), so *Medium*'s first picture was slow in every run, on and off alike.

| Scene | Time between frames (median), off | on | First picture, off | on |
|---|---|---|---|---|
| *Medium* | 6.4, 6.4 ms | **7.6, 7.4 ms** | 44.4, 45.0 s | 46.2, 47.3 s |
| *Large* | 20.9, 21.0 ms | **27.6, 27.7 ms** | 7.8, 8.0 s | 7.9, 8.2 s |
| *meshes* | 11.7, 11.1 ms | **16.2, 16.1 ms** | 16.1, 14.3 s | 15.3, 14.7 s |

The layer adds about 1 ms between frames on *Medium*, 5 ms on *meshes* and 7 ms on *Large*, where
frames go from about 48 to 36 a second; the first picture does not change beyond the noise. The
processor's work per frame barely moves (*Large* 15.7 to 16.1 ms off, 16.4 to 16.7 ms on), so the
time is the graphics card's, in Bevy's passes: its depth and normal prepasses, the occlusion and
its denoising, and SMAA, all at full size. On a card without the five storage textures the layer
needs, views draw as without it, at no cost.

### Shadows' cost (20 December 2026, display-on-Bevy step 6, #226)

What a style's Shadows layer costs: `--orbit-benchmark --shadows` draws the perspective view in Shaded
with the layer on (the sun's shadows, #1001, #1078); the other views stay as they were. The same
machine (RTX 3060, Vulkan), one release build, each scene run four times, layer off, on, on, off, no
other stream building.

| Scene | Time between frames (median), off | on | First picture from the model ready, off | on |
|---|---|---|---|---|
| *Medium* | 5.5, 5.5 ms | **6.7, 6.7 ms** | 0.8, 0.8 s | 0.9, 0.9 s |
| *Large* | 21.7, 21.8 ms | **34.2, 34.2 ms** | 3.0, 2.8 s | 2.8, 3.0 s |
| *Meshes* | 10.8, 10.8 ms | **22.4, 22.4 ms** | 11.8, 12.1 s | 11.9, 12.2 s |

The layer adds 1.2 ms between frames on *Medium*, 12.5 ms on *Large* (46 to 29 frames a second) and
11.6 ms on *Meshes*, which with it leaves the 16 ms target for *Meshes*; the first picture does not
change. It is on only in a style that asks for it (the white study model), and the issue asks for it off on a baseline device. Edge smoothing's cost is in the
Ambient occlusion table above (SMAA in place of four samples per pixel).
### Bevy readied while Curva opens (6 December 2026)

Bevy makes each pipeline the first time it is needed, while Curva waits (#699). Curva now starts
Bevy on a thread of its own as the window opens (`pilot/warm.rs`) and draws there two small views,
flat and in perspective, with a square of each kind of face, twice (the second time with the sky's
light ready). The first frame takes that Bevy. Bevy's part of the first frame, from
`CURVA_FRAME_LOG`, release builds:

| Scene | main | this |
|---|---|---|
| *Large* | about 470 ms (29 new pipelines) | 133 to 140 ms (none) |
| *meshes* | 722 ms | 372 ms (none) |
| *Medium* | 403 ms | 54 ms (none) |

The time to the first picture gains about 0.3 s on *Large*, within the run-to-run noise.

## Real project files (19 November 2026)

The owner's own project files, kept on the owner's machine and not named here. `curva
--orbit-benchmark --open <file>` now orbits a model read from a file (`.3dm`, `.dwg`, `.dxf` or
`.curva`) instead of a generated scene. Release build, RTX 3060, the files that open in under a
minute (the larger ones take minutes to read for now):

| File | Objects | Frame gap (median) | Work per frame | Graphics card (Curva's lines) |
|---|---|---|---|---|
| Drawing, 0.2 MB `.dwg` | 116 | 7.2–8.5 ms | 6.7–7.9 ms | 4.2 ms |
| Drawing, 3.6 MB `.dwg` | 4,893 | 28.8–29.6 ms | 26.7–28.4 ms | 27.0–27.2 ms |
| Model, 8 MB `.3dm` | 101 | 5.5 ms | 5.0 ms | 0.02 ms |
| Model, 17 MB `.3dm` | 22,322 | 8.0 ms | 7.6 ms | 1.2 ms |
| Model, 44 MB `.3dm` | 159 | 6.8 ms | 6.7 ms | 0.03 ms |
| Model, 82 MB `.3dm` | 1,138 | 10.7 ms | 11.3 ms | 0.3 ms |
| Model, 118 MB `.3dm`, mostly curves and hatches | 147,674 | 16.8 ms | 17.0 ms | 0.95 ms |

The 3.6 MB drawing was 14.9 million points: its text 7.3 million (about 730 points a letter
outline) and the splines inside its blocks 5 million, as curves are sampled at a fixed number of
points per control point. Annotations' outlines now keep only the points within 1/500 of their own
size of the sampled outline, and splines within 1/5000 (snap places are still found from every
sampled point). It is now 1.1 million points:

| 3.6 MB drawing | Graphics card (Curva's lines) | Frame gap | Work per frame |
|---|---|---|---|
| Before | 27.0–27.2 ms | 28.8–29.6 ms | 26.7–28.4 ms |
| After | 1.9 ms | 24.7–26.6 ms | 25.6–27.1 ms |

The gap barely moved because the main processor's work per frame is the limit there: timed panel
by panel, the Layers panel takes 14.8 ms of each frame on that drawing (7.8 ms on the 118 MB model),
passed to the features stream, whose code it is. On the 118 MB model the graphics card's time fell
from 0.95 to 0.09 ms and the 0.2 MB drawing's from 4.2 to 0.16 ms.

### Opening the 3.6 MB drawing: letters filled by lyon (19 November 2026)

That drawing read in 0.4 s but showed its first frame after about 21 s. Working out what to draw
took 24.6 s, 19 s of it for its 356 texts: each letter was made into a flat face by the modelling
engine and meshed, about 3 ms a letter. Letters are flat, so their outlines are now sampled and
filled in their own plane by lyon, as decision 0030 has it (`fills.rs`):

| Working out what to draw | Texts | Dimensions | Blocks | All |
|---|---|---|---|---|
| Before | 19.0 s | 1.5 s | 3.5 s | 24.6 s |
| After | 2.8 s | 0.5 s | 1.2 s | 5.6 s |

Most of what is left of the texts' time is laying out and sampling the letters' outlines. After
any change to the model, blocks and dimensions are worked out again (1.3 s on this drawing), which
is next to look at.

Unchanged blocks now keep what they drew while the block definitions and what they read for
annotations (unit, layouts, hatch patterns, annotation styles) are the same; a block holding text
with fields or a dimension is still drawn again each time. Working out that drawing again after an
edit elsewhere: 1.5 s before, 0.33 s after.

Dimensions and hatches now keep what they drew too, while those same settings and the length
display are the same; only text with fields, scale bars and tables, which read other things, are
drawn again after every edit. Working out that drawing again after an edit elsewhere: 0.43 s
before, 0.043 s after (20 November 2026).
