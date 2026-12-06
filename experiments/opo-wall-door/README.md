# OPO wall and door test (#973)

A throwaway test, **not part of Curva's build and not production code** (it has its own
`[workspace]`). It loads OPO's library wall and single swing door with `opo-engine`, places the door
in a wall, turns OPO's exact geometry into Curva solids, curves and hatches through `curva-kernel`,
saves `.curva` files, and times a house-sized scene. Results: `docs/specs/opo-walls-and-doors.md`.

To run it again (Git Bash):

1. Build the OPO objects: clone `opo-format/opo-rs` and `opo-format/library`, build the `opo`
   command (`cargo build -p opo-cli`), then in the library folder fetch the IFC data as its
   `justfile` does (without `--filter=blob:none` on Windows), run `opo ifc <schemas> -o built/ifc`,
   `opo generate --library . --ifc built/ifc -o <built> IfcWall` and
   `opo build objects/door-single-swing --library . -o <built>`.
2. `cargo run -- <built> <out>` here.
3. Pictures: `curva --picture 3d.png --run "Import;<out>\corner-high.curva"`, and for a plan add
   `--style architectural --view top`.
