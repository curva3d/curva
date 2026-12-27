# Set a wall's path

This makes an existing wall follow a line or polyline you pick. The wall is rebuilt along that line.

## Start

Press **WallSetPath** on the **Architecture** tab, or type **WallSetPath** at the command line.

## Prompts, in order

1. **Select the wall to set the path of**: pick the wall.
2. **Select the line or polyline the wall follows**: pick the line or polyline.

## Options

There are no options.

## What you see

- The wall takes the path of the line. Its corners move to match.
- Any door in the wall that does not fit the new path is removed. The message says how many were removed.

## Messages

- **Pick a wall: this is not one.** You picked something that is not a wall.
- **A wall follows only a line or polyline; curved walls wait for OPO.** The line you picked is curved. Pick a straight line or a polyline.
- **The line is too short to be a wall's path.** The line has no length to follow.

## Change it afterwards

Change the wall's corners, length or height the way you change any wall.

## Not done yet

- A curved path. The wall follows only a straight line or polyline.
