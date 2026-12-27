# Section

A section cuts through your building so you can draw it. There are two steps: draw a **section line**, then cut a section from it.

## Draw the section line

Type **SectionLine** at the command line.

1. **Start of section line**: click the first point.
2. **Next point of the section line**: click each following point. Press Enter to end the line. Two points are enough.
3. **Click the side to look towards**: click the side the section looks at.
4. **Depth of the section (Enter for the default)**: type how far the section sees, or press Enter for 10000 mm (10 m).
5. **Reference text (Enter for the next free one)**: type a reference, such as S1, or press Enter for the next free one.

When the line is made, the message is **Section line made, with N points.** The line goes on the **Sections** layer. It has an arrow at each end that shows which way the section looks.

## Cut the section

Type **SectionDraw** at the command line.

1. **Select a section line**: pick the section line.

The cut outlines and the edges beyond them are drawn on the **Sections::Drawing** layer, in one undo step. The message says how many cut outlines and edges beyond were drawn.

## The Section command

Type **Section** at the command line to cut solids into curves with a line you draw. This is a general tool, not a drawing tool.

1. **Select surfaces or solids to section, then press Enter**: pick the solids, then press Enter.
2. **Start of the section line**: click the first point.
3. **End of the section line**: click the second point.

The message says how many section curves were made.

