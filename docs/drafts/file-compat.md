# File compatibility: what happens today

Branch `check/file-compat` from `main`. Read by hand from the code, not run. Each row is one check the owner asked for; "Fails" means the code as it stands does what the check forbids.

## The file as a whole

| Check | What happens today | Verdict |
|---|---|---|
| Version of the format | `migrate::upgrade` (`crates/curva-document/src/migrate.rs`): a file without a version is version 0; version 1 is current; a newer version is refused with "saved by a newer Curva ... update Curva to open it" | Passes for a newer version |
| Old files (version 0) | `to_version_1` fills named views, construction planes, layers, unit, groups, blocks and circle planes | Passes for the fields it names; other fields rely on serde defaults (see records) |
| Unknown field in a same-version file | No `deny_unknown_fields` on any record (0 uses in the workspace), so serde ignores the field and **Save writes the file without it** | **Fails** (check 2) |
| One damaged record | `FileContents` is read in one step (`lib.rs`, `Document::open`): one bad record makes the whole open fail with serde's message, which does not name the object | **Fails** (check 3) |
| Ids pointing nowhere | Not checked by reading: no test found that a layer, style, view or level id that no longer exists is tolerated | **Unverified** (check 4) |

## Records

| Record (where) | Newest fields | Default when missing | Verdict |
|---|---|---|---|
| `FileContents` (`lib.rs`) | `styles` (`serde(default)`) | none; `format` and `version` required | Passes for styles; a file without `state` fails |
| `State` (`state.rs`) | many, incl. `sheet_margins`, `default_title_block`, `levels`, `unit` | to check per field | Unverified per field |
| `SavedView` (`views.rs`) | `section_cut` (serde default, skipped when none) | none | Passes |
| `Layout` / `Detail` (`layouts.rs`) | `hidden_layers`, `look` (serde default) | empty / none | Passes for those; `Detail.locked` and `projection` have no default |
| `Object` and shapes (`object.rs`, `shape.rs`) | layer, name, hidden | layer 0, not hidden (migration) | Passes |
| `Dimension`, `Radial`, `Angle` and other annotations (`annotation/*.rs`) | `style` and `text` (`serde(default)`), `text` skipped when none | style 0, no text | Passes for those two |
| `SectionLine` (`section_line.rs`) | `arrows_stored`, `flip`, `depth`, `reference` | to check | Unverified |
| `Layer`, `Level` (`layers.rs`, `levels.rs`) | to check | to check | Unverified |
| 3dm records (`curva-3dm`) | not read in this pass | | Not checked |

## What must change (not done in this pass)

1. **Unknown fields:** either keep them in each record (a `flatten` map that Save writes back) or refuse Save and say which field. Keeping them is the larger change; it needs a decision from the owner.
2. **One damaged record:** read objects one at a time, and skip a record that does not read, naming it in the message. That changes `Document::open`.
3. **Ids pointing nowhere:** a test for a deleted layer, style, view or level. Not written.
4. **Samples:** a text sample of each record with its newest fields missing, one with an unknown field and one damaged. Not written.

## Rule for anyone who adds a field

- Give the field `#[serde(default)]` (or `default = "..."`) and, if it is skipped when empty, `skip_serializing_if`.
- Do not change the meaning of an existing field. Add a new one.
- Add a version step in `migrate.rs` only when the old file needs a value that a default cannot give.
- Add a test with a sample that lacks the field, and one that has it.

## Reading pass, second half

### Ids that point nowhere (by reading)
- `crates/curva-document/src/layers.rs:362` indexes `layers[at]` by position, and only after a search that the layer exists; a deleted layer's objects are reassigned to layer 0 by the document (not confirmed by a test).
- Styles, views and levels are looked up by id with `find` and `Option`, and a missing one falls back to the first entry (`shape.rs`, the annotation style lookup `styles.iter().find(...).or_else(|| styles.first())`). That is a default, not a failure.
- Lookups of sheets and details (`layouts.rs`) return `Option`, so a missing sheet is skipped.
- About 340 `unwrap`/`expect` calls sit in `curva-document/src` outside tests. Those are the places a missing id could panic, and each needs a read to say whether it can be reached from a file. **Not checked one by one.**

### .3dm records
- `curva-3dm` reads and writes binary chunks; it does not derive `Deserialize`, so the serde reasoning above does not apply. A missing chunk or an unknown one is handled by that reader's own code, which was not read in this pass.

### Defaults not yet confirmed
- Per-field defaults for `State`, `Layer`, `Level`, `SectionLine` and the 3dm records are unverified (see the table above).

### Samples
- Not written as files. A sample of a real saved file needs a build to produce it, and a hand-written one could be wrong about the format, so it would test nothing. The sample cases to write are: a record without its newest fields, one with an unknown field, and one damaged record; each should be an ignored test with its reason until the reader change lands.
