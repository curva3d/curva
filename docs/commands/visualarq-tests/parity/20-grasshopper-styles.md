# Grasshopper styles: everything VisualARQ does

Read from `docs/behaviour/42-grasshopper-styles.md` (written from VisualARQ's public help). Nothing was tried by hand in VisualARQ yet.
Status: **done** (command and test), **differs**, **missing**, **waits on OPO**. Core: `grasshopper.rs`. Rhino: `rhino/CurvaLite/Grasshopper/`.
Tests: `tests/grasshopper.rs` and `GrasshopperStyleTests.cs`.

## Column style, first version


| Line | Status | Curva Lite |
|---|---|---|
| Command `GrasshopperStyle` opens the wizard; no other Rhino command has the name | **done** | `TheHyphenatedCommandMakesTheStyleWithoutWindows` runs it |
| Hyphenated `-GrasshopperStyle`: file, name, who changes each input, where each piece shows | **done** | `TheHyphenatedCommandMakesTheStyleWithoutWindows` |
| Button and menu entry (Column menu, Objects tab) | **done in Curva Lite** (its test is not in this repo; in Curva: see the table by function) | `ToolbarTests.EveryCommandHasAButtonAndAMenuEntryOrAReasonWhyNot` |
| Style list: New has Object style and Grasshopper style | **done** | `TheStyleListShowsTheTwoWaysToMakeAStyleAndEditsOne` |
| Right click on the list folder: New > Grasshopper Style | **differs** | The list has no folders: the right click on the list gives New > Object style, Grasshopper style. `TheStyleWindowSetsTheInputsOfTheStyleAndTheListHasARightClickMenu` |
| Wizard step 1: Browse, recent list, preview when the file is read, Next off until read | **done** | `TheWizardGoesThroughItsFourStepsAndRefusesWhatIsMissing` |
| Step 2: name, document unit, insert point None | **differs** | Unit and insert point are shown and fixed. `TheWizardGoesThroughItsFourStepsAndRefusesWhatIsMissing` |
| Insert point taken from a point input | **missing** | Later version |
| Step 3: Model, Plan and Preview for each piece; one for Preview needed | **differs** | Plan is shown and off. `TheWizardGoesThroughItsFourStepsAndRefusesWhatIsMissing` |
| Step 4: Editable by (Definition, Object, Style), default, type; Visibility of outputs | **done** | `TheWizardGoesThroughItsFourStepsAndRefusesWhatIsMissing`, `TheStyleValueChangesAllColumnsAndTheObjectValueOnlyItsOwn` |
| Filter parameters by group; several rows at once | **missing** | No groups in this version |
| Parameters of objects in the file that are not in the model (red rows, pick in Rhino) | **missing** | Geometry inputs are later |
| Refusals: unreadable file, no input or output, no Grasshopper | **done** | `AFileWithoutInputsOrOutputsAndAFileThatIsNotOneAreRefused` |
| Edit a style: wizard with the saved values; new file keeps what still fits | **done** | `TheStyleListShowsTheTwoWaysToMakeAStyleAndEditsOne` (button Edit, not a right click) |
| Delete only a style that no object uses | **done** | The existing rule of `styles.rs` |
| Object: shape from the definition, one run for equal columns | **done** | `AColumnOfTheStyleIsTheShapeThatTheDefinitionMakesAndASecondRunIsNotNeeded`, `tests/grasshopper.rs` |
| Style value changes all objects; object value changes one; one undo step | **done** | `TheStyleValueChangesAllColumnsAndTheObjectValueOnlyItsOwn` |
| Properties page: inputs by Object and read-only outputs | **done** | `ThePropertiesShowTheValuesOfTheObjectAndTheNumbersOfTheDefinition` |
| Style window: the inputs by Style | **done** | Rows in the style window, and in the wizard. `TheStyleWindowSetsTheInputsOfTheStyleAndTheListHasARightClickMenu` |
| The file travels in the style; the object keeps its shape without Grasshopper | **done** | `AFileFromSomebodyElseRunsNothingWhenItOpensAndAsksOnceBeforeTheFirstRun` |
| Scripts: nothing runs when a file opens; one question per file before the first run | **done** | `AFileFromSomebodyElseRunsNothingWhenItOpensAndAsksOnceBeforeTheFirstRun` |
| A failing, slow or stopped definition keeps the last shape and says why | **done** | `ADefinitionThatFailsOrTakesTooLongLeavesTheShapeAndTellsTheUser` (Esc and a failing component: by hand, G10) |
| Parameters in tables and tags | **missing** | Later |
| Plan geometry (cut at the level) | **missing** | Later |
| Beams | **done** | `ABeamStyleGetsTheLengthOfEachBeamAndEqualBeamsShareARun`; the input Length gets the length of each beam (our choice, to confirm in VisualARQ) |
| Walls, doors and the other kinds | **missing** | Later |
| Value lists | **done** | `AValueListIsADropDownOfItsItemsAndTheObjectChoosesOne`; the value is the item number |
| Trust by the SHA-256 of the definition; not even a preview runs before | **done** | `ATrustBelongsToTheDefinitionByItsHashAndNotToAPath` |
| Esc counts only when Rhino is in front | **done** | `EscCountsOnlyWhenRhinoIsTheProgramInFront` (the stop itself: by hand, G10) |
| Digital scrollers, geometry inputs, host reads, text and hatch outputs | **missing** | Later |
