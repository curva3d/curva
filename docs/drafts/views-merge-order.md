
## 6. Merge log: check/views-joined

Each step is one merge commit on check/views-joined, pushed after it. Head at the time of writing: the view-settings merge (3aadac82d, pushed). origin/main is already contained in the joined branch.

| Step | Branch | Conflicts and decision |
|---|---|---|
| 1 | layouts-4-printing | start |
| 2 | sheet-set-2 | none |
| 3 | callout-review | printing.rs kept main's write-beside change; lib and layouts both fields and tests kept; en.txt kept layouts' title-block prompts. Newer tip d4065d65 already in. |
| 4 | first-sheets | save_view: joined id rule plus first-sheets' keep_view body (same job done two ways, joined rule kept); layout command: first-sheets' named sheets, shared helper also takes the next number; both test modules kept |
| 5 | title-block-swap | rows and about lines both kept; lib kept |
| 6 | views-kept | Title rule: joined copy kept, views-kept's dropped; Escape: one step per press (running command, then detail, then selection); properties: detail rows moved to detail_properties.rs, only space_text line kept; tests moved to files, joined inline copies dropped |
| 7 | match-settings-menu | none |
| 8 | section-jogs | section line files take main's #1682 side; joined side kept for panels and grips; message file: joined copy plus missing keys only. The two refusals ported as their own commit (1a014a1c7): section_frame, section_spans, runs_back, refusal, tests |
| 9 | interior-review | groups.rs joined side; interior.rs and interior_elevation.rs take interior-review; outline_join.rs, rooms.rs, wall_faces.rs taken from bd43a60e5 (check/walls-family). Not compiled: check interior.rs finds its functions in those files |
| 10 | sheet-dimension-review-2 | printing.rs joined name note_empty_fields kept over the renamed one; about lines added where missing |
| 11 | view-settings | lib and views joined side kept; en.txt both lists, no duplicate keys |
| 12 | marks-sheet-number | not done: see the note below |

Step 12 note: the sheet number under a section mark needs the section's saved view (section_view_ids_of, on Document) and its sheet. The section mark drawing gets only State, so threading Document through the drawing is a wider change than a small commit. Needs a decision on the scope.
