# Words in the app: one word per thing

Used in the English text (`crates/curva-commands/locales/en.txt`) and on the screen. American spelling. Sentence case in labels, as now.

| Thing | The word | Not |
|---|---|---|
| Unit of length, metric | Millimeters, Meters | Millimetres, Metres |
| Center of a circle or arc | Center | Centre |
| Color | Color | Colour |
| Greyed out | Grayed out | Greyed |
| Sheet of paper | Sheet (the Layouts panel lists sheets) | Layout, in a label a designer reads |
| A window on a sheet that shows the model | Detail | Viewport |
| A line on the plan that makes a section | Section line | Section |
| A dimension | Dimension | Measure, Length note |
| A floor from its outline | Slab | Floor |
| Undo the last command | Undo | Back |
| Save to the file you opened | Save | Store |

Rhino's own terms stay where a Rhino user expects them (Dim, Make2D, Layout, Section, Export, Import). Rhino's file unit names in `curva-3dm` are Rhino's and are not changed.

## Rule for new text

- One word for one thing, from this table. Add a row before you use a new word.
- American spelling.
- Plural only as needed; a count of one uses the singular form ("1 detail", "3 details"), where the code already picks the form.
- A refusal says what is wrong and what to do next.
- No code words, file names or settings that do not exist.
