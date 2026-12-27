//! Cutting a wall's path into pieces, and giving each opening (a door or a window) to the piece its
//! centre lies on. Pure geometry: the commands make the walls from the pieces, each keeping the
//! cut wall's style, height and level.

use curva_kernel::Point;

/// One piece of a cut path: its points, and where along the whole path it starts and ends, in the
/// path's own unit (arc length from its first point).
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The piece's points, from its start to its end, including the cut points at both ends.
    pub path: Vec<Point>,
    /// Arc length from the whole path's first point to this piece's start.
    pub from: f64,
    /// Arc length from the whole path's first point to this piece's end.
    pub to: f64,
}

/// The total arc length of a path.
#[must_use]
pub fn length_of(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The point at arc length `s` along `path`, clamped to its ends.
#[must_use]
pub fn point_at(path: &[Point], s: f64) -> Point {
    let mut walked = 0.0;
    let mut last = path.first().copied().unwrap_or([0.0; 3]);
    for w in path.windows(2) {
        let seg = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if s <= walked + seg {
            let t = if seg > 0.0 {
                ((s - walked) / seg).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return [
                w[0][0] + t * (w[1][0] - w[0][0]),
                w[0][1] + t * (w[1][1] - w[0][1]),
                w[0][2] + t * (w[1][2] - w[0][2]),
            ];
        }
        walked += seg;
        last = w[1];
    }
    last
}

/// Cuts `path` at the arc lengths `cuts`, in the path's unit. Cuts at or beyond either end, or at
/// the same place, make no piece of their own. The pieces come in order from the first point.
#[must_use]
pub fn cut_path(path: &[Point], cuts: &[f64]) -> Vec<Piece> {
    let total = length_of(path);
    if path.len() < 2 || total <= 0.0 {
        return Vec::new();
    }
    let mut marks: Vec<f64> = vec![0.0];
    let mut inside: Vec<f64> = cuts
        .iter()
        .copied()
        .filter(|s| *s > 0.0 && *s < total)
        .collect();
    inside.sort_by(f64::total_cmp);
    inside.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    marks.extend(inside);
    marks.push(total);
    marks
        .windows(2)
        .map(|pair| {
            let (from, to) = (pair[0], pair[1]);
            let mut points = vec![point_at(path, from)];
            let mut walked = 0.0;
            for (i, w) in path.windows(2).enumerate() {
                walked += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                // The vertex at the end of segment i lies at arc length `walked`.
                if walked > from && walked < to {
                    points.push(path[i + 1]);
                }
            }
            points.push(point_at(path, to));
            Piece {
                path: points,
                from,
                to,
            }
        })
        .collect()
}

/// Gives each opening, by id, its distance along the whole path and its half width, to the piece
/// holding its centre. A piece holds distances from its start up to, not including, its end; the
/// last piece also holds its own end, so an opening at the far end is kept. The new distance is
/// measured from the start of that piece. An opening whose width would run past either end of its
/// piece slides fully into it, so that it lies inside the piece; a piece too short to take its
/// width keeps the centre where it was. An opening outside every piece is left out.
#[must_use]
pub fn place_openings(pieces: &[Piece], openings: &[(u64, f64, f64)]) -> Vec<(usize, u64, f64)> {
    let last = pieces.len().saturating_sub(1);
    openings
        .iter()
        .filter_map(|&(id, distance, half)| {
            pieces.iter().enumerate().find_map(|(i, piece)| {
                let holds = distance >= piece.from
                    && (distance < piece.to || (i == last && distance <= piece.to));
                holds.then(|| {
                    let local = distance - piece.from;
                    let length = piece.to - piece.from;
                    let fitted = if length >= 2.0 * half {
                        local.clamp(half, length - half)
                    } else {
                        local
                    };
                    (i, id, fitted)
                })
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    #[test]
    fn a_6000_wall_cut_at_2000_and_3500_gives_three_pieces_of_2000_1500_and_2500() {
        let pieces = cut_path(&line(6000.0), &[2000.0, 3500.0]);
        let lengths: Vec<f64> = pieces.iter().map(|p| p.to - p.from).collect();
        assert_eq!(lengths, vec![2000.0, 1500.0, 2500.0]);
        assert_eq!(pieces[1].path, vec![[2000.0, 0.0, 0.0], [3500.0, 0.0, 0.0]]);
    }

    #[test]
    fn doors_centred_at_1000_and_5000_go_to_the_first_and_last_piece_at_their_own_distances() {
        let pieces = cut_path(&line(6000.0), &[2000.0, 3500.0]);
        let placed = place_openings(&pieces, &[(10, 1000.0, 0.0), (11, 5000.0, 0.0)]);
        assert_eq!(placed, vec![(0, 10, 1000.0), (2, 11, 1500.0)]);
    }

    #[test]
    fn a_cut_on_a_bent_path_keeps_its_corner_and_measures_along_it() {
        // 3000 along x, then 4000 along y: 7000 in all. Cut at 5000: 2000 past the corner.
        let bent = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]];
        let pieces = cut_path(&bent, &[5000.0]);
        assert_eq!(pieces.len(), 2);
        assert_eq!(
            pieces[0].path,
            vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 2000.0, 0.0]]
        );
        assert_eq!(
            pieces[1].path,
            vec![[3000.0, 2000.0, 0.0], [3000.0, 4000.0, 0.0]]
        );
    }

    #[test]
    fn cuts_at_or_beyond_the_ends_make_no_piece() {
        let pieces = cut_path(&line(6000.0), &[0.0, 6000.0, 9000.0]);
        assert_eq!(pieces.len(), 1);
    }

    #[test]
    fn an_opening_at_the_cut_belongs_to_the_piece_it_starts() {
        let pieces = cut_path(&line(6000.0), &[2000.0]);
        let placed = place_openings(&pieces, &[(7, 2000.0, 0.0)]);
        assert_eq!(placed, vec![(1, 7, 0.0)]);
    }

    #[test]
    fn a_door_that_would_overhang_the_cut_slides_fully_into_its_piece() {
        // Pieces 2000..3500 and 3500..6000. A 900 wide door (half 450) centred at 3450 would run
        // to 3900, past the cut at 3500: it slides to end at the cut, centred at 1050 in its piece.
        let pieces = cut_path(&line(6000.0), &[2000.0, 3500.0]);
        let placed = place_openings(&pieces, &[(9, 3450.0, 450.0)]);
        assert_eq!(placed, vec![(1, 9, 1050.0)]);
        // The same door near the start of the same piece slides the other way, to 450.
        let placed = place_openings(&pieces, &[(9, 2050.0, 450.0)]);
        assert_eq!(placed, vec![(1, 9, 450.0)]);
    }
}
