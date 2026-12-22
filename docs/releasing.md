# Releasing Curva

Before a release is tagged, the automatic checks must pass on every system, and these are tried by hand
in the running app (the owner asked for this after 0.3.0 shipped with curve snapping broken):

1. **Snapping:** draw a line, a polyline and an arc; start Line and snap to their ends, middles and
   centres in Wireframe, Shaded and Ghosted. Snap to a box's corners too.
2. **Options:** start Circle and choose `2Point` by clicking it and by typing it; the same for one
   option of a command with several steps (Rectangle, Offset).
3. **Typing after clicking in a viewport:** click in a viewport, then type a command; it reaches the
   command line.
4. **Previews:** start Box, orbit the view while the height previews; it holds. FilletEdge shows the
   rounded solid.
5. **Escape:** Copy one copy, press Escape; the copy stays. Escape with nothing running clears the
   selection.
6. **Panels:** move, merge, split, hide, close and restore one panel; resize one from an edge.
7. **Gumball:** move along an arrow with a snap; extrude a curve with the circle.
8. **Clipboard:** Ctrl+C, Ctrl+V on a selected object.

And, before every release (the owner's rule, decision 0019): **check the custom kernel operations
against the latest solidcore.** Move solidcore to its latest revision on a branch, run the tests, and
for each row of `docs/kernel/custom-operations.md` see whether solidcore now covers the operation
fully. Switch those to solidcore's, delete Curva's code and the row, note it in the release notes, and
update "Checked at" on the rest.

Also before every release, and at every Bevy upgrade (the owner's rule, decision 0030): **check the
custom Bevy parts** in `docs/bevy/custom-parts.md` the same way. Where Bevy now ships a part and it
works at least as well, switch to it, delete Curva's code and the row, and note it in the release
notes.

Then: bump the version in `Cargo.toml`, write `docs/releases/vX.Y.Z.md`, merge, tag `vX.Y.Z` and push the
tag; the release workflow builds the Windows installer, the Linux AppImage and the macOS disk image.

## Production-ready bar (checked before any release that calls itself production ready)

A release is "production ready" only when every line below holds. The last column says where
0.2.0 stood on 22 December 2026; a line that says "not met" is an open item, not a reason to stop
a preview release.

| # | Line | 22 December 2026 |
|---|---|---|
| 1 | No known crash or data loss. Open crash and loss issues: none. | Not met: #914 (a `.curva` curve can crash Curva), #457 (a valid `.3dm` sliver is refused), #1049, #1051 (DXF/DWG loss) |
| 2 | No open serious bug (`bug` label, serious ones) | Not met: 21 open `bug` issues |
| 3 | Files survive save and reopen for `.curva`, `.3dm`, DXF, DWG | Not met for DXF and DWG; `.3dm` and `.curva` checked by the testing stream, not on every release |
| 4 | Speed on a large model: the house model opens and selects without a freeze (#475); FilletEdge within 2× of Rhino 8 (#1039) | Not met |
| 5 | All three systems tested by CI (Linux, Windows, macOS) | Met on `main`, every check green |
| 6 | The hand checks below done on all three systems | Partly: Windows only, for 0.1.8 |
| 7 | Installers: Windows, macOS disk image, Linux AppImage, each launched by CI | Met |
| 8 | Signed installers: Windows (Authenticode), macOS (Developer ID and notarised), Linux (signed checksums) | Not met: see "Signing" below |
| 9 | Updates checked by hand on each system (download, checksum, install, reopen) | Partly: checksum and version logic tested; install not checked by hand |
| 10 | Crash log stays on the computer: panic message and stack go to `curva.log`, nothing is sent | Met by this change (a panic hook writes to `curva.log`) |
| 11 | First start: welcome line, Settings reachable, no sign-in or network needed | Partly: welcome line exists; no first-run guide |
| 12 | File associations: `.curva` opens in Curva on Windows and Linux by double-click, and on macOS by Finder. | Partly: Windows and Linux pass the file on the command line (done). macOS hands the file over as an Apple event, which Curva does not handle yet, so a double-click on macOS only starts Curva. `.3dm`, `.dwg`, `.dxf` are in #1463 |
| 13 | Licences: every dependency allowed by `deny.toml`; the licence list ships in each package | Met (`cargo deny check` in CI) |
| 14 | No known vulnerable or yanked dependency (`cargo deny` advisories) | Met while `main` is green |
| 15 | Documentation matches the app: README, release notes, this checklist | Partly: README says "early and unpolished" |
| 16 | A macOS checks job takes under 10 minutes | Not met: about 19 minutes (see Pipeline notes below) |

### Hand checks (run on each of Windows, macOS and Linux before tagging)

1. Snapping: draw a line, a polyline and an arc; start Line and snap to their ends, middles and
   centres in Wireframe, Shaded and Ghosted. Snap to a box's corners too.
2. Options: start Circle and choose `2Point` by clicking it and by typing it; the same for one
   option of a command with several steps (Rectangle, Offset).
3. Typing after clicking in a viewport: click in a viewport, then type a command; it reaches the
   command line.
4. Previews: start Box, orbit the view while the height previews; it holds. FilletEdge shows the
   rounded solid.
5. Escape: Copy one copy, press Escape; the copy stays. Escape with nothing running clears the
   selection.
6. Panels: move, merge, split, hide, close and restore one panel; resize one from an edge.
7. Gumball: move along an arrow with a snap; extrude a curve with the circle.
8. Clipboard: Ctrl+C, Ctrl+V on a selected object.
9. Double-click a saved `.curva` file: Curva opens it.
10. Crash log: the file `curva.log` in Curva's folder exists after a crash, and may hold the user's folder names in
    file paths, and it stays on the computer.

### Signing (what it needs, and what it costs; nothing is bought without the owner's yes)

- **Windows:** an Authenticode code-signing certificate. Either an OV certificate from a
  certificate authority (about 100 to 400 USD a year) or Azure Trusted Signing (about 10 USD a
  month). Without it, Windows shows a "Windows protected your PC" warning on the installer.
- **macOS:** an Apple Developer Program membership (99 USD a year) for a Developer ID
  certificate and notarisation. Without it, Gatekeeper blocks the app until the user chooses Open.
- **Linux:** no paid certificate is needed. The release can publish a checksum file signed with a
  GPG key.

### Pipeline notes

- The macOS checks job spends about 10 minutes in `cargo nextest` (3,364 tests, two of them over a
  minute: `curva-architecture` walls and `curva-mesh` `faces_pack_as_rhinos_pack_faces`) and about 6
  minutes building the test programs. Both run unoptimised, which is why the solid tests are slow.
