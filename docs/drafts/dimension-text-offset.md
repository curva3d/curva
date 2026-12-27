# Dimension text offset and .3dm

- Curva keeps a moved dimension text as `text_offset` (in the dimension's plane, X and Y), missing when the text sits where it is measured.
- .3dm: openNURBS dimensions hold a user-placed text point with a flag saying whether to use it (ON_Dimension, UseDefaultTextPoint). The .3dm export should write that point and flag; Curva's own record on the object is the fallback. Not done in this branch: the cloud thread takes the .3dm change, with a round-trip test.
