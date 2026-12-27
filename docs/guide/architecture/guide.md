# Guide

A guide is a labelled reference line. Guides go on the **Guides** layer.

## Draw one guide

Type **Guide** at the command line.

1. **Start of guide**: click the first point.
2. **End of guide**: click the second point. The guide is made, and the command asks for the next one.

Press Enter to end. The label counts on from the last guide in the model: 1, 2, 3, or A, B, C.

## Options and defaults

- **Label**: **1**. The label of the next guide. Type a label to start from it, such as A.
- **Grid**: makes evenly spaced rows and columns between two corners. See below.
- **FromCurves**: makes a guide from each flat curve you pick, keeping its shape. Press Enter to end.

## Grid

Choose **Grid** at the command line.

1. **First corner of the grid**: click the first corner.
2. **Other corner of the grid**: click the other corner.
3. **Rows and columns of the grid, as two numbers**: type the rows and columns, such as `4 6`. The most is 100 of each.
4. **First label of the columns**: type the first label for the columns, default 1.
5. **First label of the rows**: type the first label for the rows, default 1.

**SkipIO** leaves out the letters I and O, so a grid never shows a label that could be taken for a figure. It is on by default.

## FromCurves

Choose **FromCurves** at the command line, then pick the curves and press Enter.

- Only flat curves make guides. Any curve that is not flat is left out.
- The message says how many guides were added, and how many curves were left out.

## GuideGrid

Type **GuideGrid** at the command line. It makes a grid from one base point, and it can be turned by an angle.

1. **Base point of the grid**: click the base point.
2. **Angle of the grid in degrees, Enter for none**: type an angle, or press Enter for none.
3. **Rows: a count and a spacing, or gaps and a list of gaps**: type, for example, `5 6000` for five rows 6000 apart, or `gaps 6000, 7200, 6000`.
4. **Columns: a count and a spacing, or gaps and a list of gaps**: the same, for the columns.

The labels count on as a guide's labels do, and skip I and O. The message says how many guides were added.

