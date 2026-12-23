# Print a drawing at scale

This takes a finished model to a PDF of its sheets. Each detail prints at the scale it was made with, and each sheet prints at its paper size. The words in quotes are the ones on the screen.

## 1. Check the scale of each detail

Click a detail on its sheet. In **Properties**, the **Scale** list shows its scale, such as 1:50 or 1:100. Change it there.

When you make a detail with the **Detail** command, the prompt asks for its scale: "Scale (1:50, 2:1, 1/4" = 1'-0" or 1" = 20')". Type it there, or change it later in **Properties**.

To check a scale on the sheet, place a scale bar on it. The scale bar follows the detail's scale.

## 2. Name the project

Open **Settings**. Under the project part, type **Project name**, **Project number**, **Author** and **Subject**. The PDF takes the project name as its title, or the file's name when there is no project name. The author and the subject go into the PDF's properties when they are typed.

## 3. Make the sheets

Press **New layout** in the **Layouts** panel. A small window opens with:

- **Paper**: the paper size, such as A3 or ANSI B.
- **Portrait** or **Landscape**.
- **Details**: how many details to place on the sheet, from 0 to 4.

Press **Create**, or press Enter. The window keeps your last choices for the next sheet. The typed **Layout** command still works as before.

Check that every sheet you want printed has its paper size and its details, before you print.

## 4. Choose the sheets to print

Either:

- On a sheet's row in the **Layouts** panel, open its menu and press **Print…**. The **Print** panel opens with that sheet ticked.
- Or open the **Print** panel and tick the sheets yourself.

In the **Print** panel, under **Layouts to print**, every sheet is ticked when no sheet is open. Press **All** to tick every sheet, or **None** to clear them, then tick the ones you want. The sheets print in the order they appear in the **Layouts** panel.

## 5. Choose the colours and the destination

- **Display colours** keeps the colours of the screen. **Black** prints everything in black.
- **PDF file** writes a PDF. **Printer** sends the sheets to a printer.
- When the destination is **PDF file**, choose **One PDF** for one file of every sheet, or **One file per sheet** for one file for each sheet.

If some details print differently from the screen, the **Print** panel says so: the print draws their visible edges, without the screen's shading.

## 6. Print

Press **Print…**.

- **One PDF**: the save window opens with the name of the first ticked sheet, followed by **.pdf**. The next time you print the same model to a PDF, the window opens in the same folder with the same name, so you only answer the usual overwrite question. Press Save.
- **One file per sheet**: the window asks for a folder. Each sheet becomes its own PDF in that folder, named by its number and its name. A name that is already used in the folder gets a number after it. If any file would be replaced, you are asked once, with **Yes** or **No**. No prints nothing.

The PDF has one page for each ticked sheet, in the order of the **Layouts** panel. Text annotations can be searched and copied in the PDF.

## Not yet checked in the app

- Whether a detail's scale in **Properties** changes every sheet that shows it, or only the one open.
- Whether the scale bar's label matches the printed scale on a sheet with two details at different scales.
- Whether the PDF's properties show the author and subject in another reader.
- Whether a PDF opened in another reader shows the sheets at their paper size.
- The save window's folder memory is kept for the open model only, for as long as the program runs.
