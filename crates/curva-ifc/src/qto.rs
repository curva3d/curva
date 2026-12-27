//! Base quantities for walls, slabs, doors and windows, as IFC quantity sets (IfcElementQuantity,
//! named `Qto_...BaseQuantities`, the standard's own names). The file's units are millimetres,
//! square millimetres and cubic millimetres. A quantity Curva does not know is left out rather than
//! written as zero.

use crate::Ids;
use crate::step::{Arg, Writer};

/// One base quantity: a length, an area or a volume, with its standard name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Quantity {
    Length(&'static str, f64),
    Area(&'static str, f64),
    Volume(&'static str, f64),
}

/// Writes a quantity set with its quantities, and the relation that gives it to the objects.
pub(crate) fn quantity_set(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    quantities: &[Quantity],
    objects: &[u32],
) {
    let values: Vec<Arg> = quantities
        .iter()
        .map(|quantity| Arg::Ref(write_quantity(w, quantity)))
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCELEMENTQUANTITY",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::List(values),
        ],
    );
    let g = ids.next();
    let objects: Vec<Arg> = objects.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects),
            Arg::Ref(set),
        ],
    );
}

/// One quantity as its IFC entity: name, no description, the file's own unit, and the value.
fn write_quantity(w: &mut Writer, quantity: &Quantity) -> u32 {
    // Lengths stay in millimetres, as the file declares them; areas and volumes are written in square
    // and cubic metres, which the file declares too, so they are divided down from mm2 and mm3.
    let (entity, name, value) = match quantity {
        Quantity::Length(name, value) => ("IFCQUANTITYLENGTH", name, *value),
        Quantity::Area(name, value) => ("IFCQUANTITYAREA", name, *value / 1.0e6),
        Quantity::Volume(name, value) => ("IFCQUANTITYVOLUME", name, *value / 1.0e9),
    };
    w.add(
        entity,
        &[
            Arg::Text((*name).to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::Real(value),
            Arg::Nil,
        ],
    )
}

/// The area of a closed polygon in plan, in the square of its unit (shoelace formula).
pub(crate) fn polygon_area(corners: &[[f64; 2]]) -> f64 {
    let count = corners.len();
    let twice: f64 = (0..count)
        .map(|at| {
            let (a, b) = (corners[at], corners[(at + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// A wall's quantities, from its length along the line, its height, its thickness and the size of
/// each opening in it: side areas (gross, and net of the openings) and the volumes they make.
pub(crate) fn wall_set(
    length: f64,
    height: f64,
    thickness: f64,
    openings: &[(f64, f64)],
) -> Vec<Quantity> {
    let gross = length * height;
    let cut: f64 = openings.iter().map(|(width, height)| width * height).sum();
    let net = (gross - cut).max(0.0);
    vec![
        Quantity::Length("Length", length),
        Quantity::Length("Width", thickness),
        Quantity::Length("Height", height),
        Quantity::Area("GrossSideArea", gross),
        Quantity::Area("NetSideArea", net),
        Quantity::Volume("GrossVolume", gross * thickness),
        Quantity::Volume("NetVolume", net * thickness),
    ]
}

/// A slab's quantities: its outline's area, less its holes for the net, and, when its layers give
/// it a depth, that depth and the volumes.
pub(crate) fn slab_set(
    outline: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    depth: Option<f64>,
) -> Vec<Quantity> {
    let gross = polygon_area(outline);
    let cut: f64 = holes.iter().map(|hole| polygon_area(hole)).sum();
    let net = (gross - cut).max(0.0);
    let mut quantities = vec![
        Quantity::Area("GrossArea", gross),
        Quantity::Area("NetArea", net),
    ];
    if let Some(depth) = depth {
        quantities.push(Quantity::Length("Depth", depth));
        quantities.push(Quantity::Volume("GrossVolume", gross * depth));
        quantities.push(Quantity::Volume("NetVolume", net * depth));
    }
    quantities
}

/// A door's or a window's quantities: its height, its width and its area, the opening's own size.
pub(crate) fn opening_set(width: f64, height: f64) -> Vec<Quantity> {
    vec![
        Quantity::Length("Height", height),
        Quantity::Length("Width", width),
        Quantity::Area("Area", width * height),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of the field after the name, of the line that holds the name.
    fn value_of(text: &str, name: &str) -> f64 {
        let line = text
            .lines()
            .find(|line| line.contains(&format!("'{name}'")))
            .unwrap_or_else(|| panic!("no {name} in\n{text}"));
        line.split(',')
            .nth(3)
            .and_then(|field| field.parse().ok())
            .unwrap_or_else(|| panic!("no value in {line}"))
    }

    #[test]
    fn a_wall_five_metres_by_three_with_no_openings_has_fifteen_square_metres_of_side() {
        // 5000 mm by 3000 mm by 200 mm: 15 m2 of side, and 3 m3 (written in m2 and m3).
        let set = wall_set(5000.0, 3000.0, 200.0, &[]);
        let mut w = Writer::default();
        let mut ids = Ids { next: 0 };
        let wall = w.add("IFCWALL", &[Arg::Nil]);
        quantity_set(&mut w, &mut ids, "Qto_WallBaseQuantities", &set, &[wall]);
        let text = w.file(&crate::header("2026-12-27T00:00:00"));
        assert_eq!(value_of(&text, "GrossSideArea"), 15.0);
        assert_eq!(value_of(&text, "NetSideArea"), 15.0);
        assert_eq!(value_of(&text, "NetVolume"), 3.0);
        assert_eq!(text.matches("=IFCELEMENTQUANTITY(").count(), 1);
        assert!(text.contains("'Qto_WallBaseQuantities'"));
    }

    #[test]
    fn a_wall_net_of_a_door_and_a_window_takes_their_areas_off() {
        // 15 m2 less a 0.9 m by 2.1 m door (1.89 m2) and a 1.2 m by 1.0 m window (1.2 m2).
        let set = wall_set(5000.0, 3000.0, 200.0, &[(900.0, 2100.0), (1200.0, 1000.0)]);
        assert!(set.contains(&Quantity::Area("NetSideArea", 11_910_000.0)));
    }

    #[test]
    fn a_slab_takes_its_holes_off_its_area_and_gives_no_depth_it_does_not_know() {
        let outline = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
        let hole = [
            [1000.0, 1000.0],
            [2000.0, 1000.0],
            [2000.0, 2000.0],
            [1000.0, 2000.0],
        ];
        let known = slab_set(&outline, &[hole.to_vec()], Some(200.0));
        assert!(known.contains(&Quantity::Area("NetArea", 11_000_000.0)));
        assert!(known.contains(&Quantity::Volume("NetVolume", 2_200_000_000.0)));
        let unknown = slab_set(&outline, &[], None);
        assert!(!unknown.iter().any(|q| matches!(q, Quantity::Volume(..))));
    }
}
