# A railing day: a reading of the code

Written on `check/railing-daily` (tip 56b248a6c). Read, not run: the cloud lane compiles and tests. "Works" means the code
path was read and fits what an architect expects. "Gap" means the feature is not there.

## Group 1: straight, and along a stair

- Straight run: a railing follows its path (`railings::solids`, `PATH` in the model's unit with a height per point). Test
  `a_railing_follows_its_path_and_stands_a_metre_high` covers it. Works.
- Along a stair: a stair's railing is a path the user gives, point by point, with the height of each point. The code has no
  link to the stair object, so the railing does not follow the stair by itself. Gap: a railing that follows a stair's
  nosing line is not offered. Recorded for the owner; not built here.
- Sloping run: the path's height at each point is kept (`evaluate` takes the path's z), so a sloping railing follows its
  points. No dedicated test for a slope was found. Open: a hand-worked slope test.
