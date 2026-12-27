# Print a drawing at scale

This takes a finished model to a PDF of its sheets. Each detail prints at its own scale, and each sheet at its paper size. The words in bold are the ones on the screen.

## 1. Name the project

Open **Settings**, then **General**. Under **Project**, type the **Project name**, **Project number**, **Author** and **Subject**. They are kept in the model's file. The standard title block shows the project name, and a PDF carries the name, author and subject as its properties.

## 2. Make the sheets

In the **Layouts** panel, press **New layout**, the first button. A small window asks for:

- **Paper**: the sheet's size, such as A3 or ANSI B.
- **Orientation**: **Portrait** or **Landscape**.
- **Details**: how many views of the model the sheet starts with, from 0 to 4.
- **Title block**: **None**, or the **Standard** border and title block.

Press **Create**, or Return. The sheet opens, and the window keeps your choices for the next one. The **Layout** command asks the same at the command line.

To rename a sheet, click its name twice slowly, or press F2 with the pointer over the panel. **Move up** and **Move down** in its menu change the order the sheets print in.

## 3. Set the scale of each detail

A new detail takes the largest standard scale at which the whole model fits. To change it, click the detail's frame on the sheet, then pick a **Scale** in **Properties**, such as 1:50 or 1:100. A perspective has no scale.

To add a detail, type **Detail** and draw its frame. The command asks for its scale.

To show the scale on the sheet, type **ScaleBar**. The bar follows the detail's scale when it changes.

## 4. Choose the sheets to print

Either:

- Open a sheet's menu in the **Layouts** panel and press **Print…**. The **Print** panel opens with that sheet ticked.
- Or type **Print**. The first time the panel opens, every sheet is ticked.

Under **Layouts to print**, **All** ticks every sheet and **None** clears them. Then tick the ones you want. A sheet made after the panel first opened starts unticked.

## 5. Choose the colours and the destination

- **Display colours** keeps the colours of the screen. **Black** prints everything in black.
- **One PDF** writes one file with a page for each sheet. **One per sheet** writes a file for each. **Printer** sends the sheets to a printer.

The preview under the choices shows each page. If some details print differently from the screen, the panel says so: the print draws their visible edges, without the screen's shading.

## 6. Print

Press **Print…**.

- **One PDF**: the save window opens with the name of the first ticked sheet. The next time you print the same model, it opens in the same folder with the same name, for as long as Curva runs.
- **One per sheet**: a window asks for a folder. Each sheet becomes a PDF named by its number and name. If two sheets have the same name, the second gets a number after it. If files in the folder have the same names, Curva asks once: **Replace** writes over them, **Cancel** prints nothing.

Lines and fills in the PDF are drawn as shapes, so they stay sharp at any size. Text you placed with the **Text** command can also be searched and copied in a PDF reader. The words of dimensions and tags cannot yet.
