//! How a recipe is made from its inputs, how it follows a change, and how a copy keeps it
//! (spec `object-memory.md`). The methods of [`Recipe`] are in this file.

use super::*;

impl Recipe {
    /// A mirror image of the curve `source`, in the plane through `origin` facing along `normal`.
    #[must_use]
    pub fn mirror(source: u64, origin: Point, normal: Point) -> Self {
        let options = MirrorOptions {
            change: Similarity::mirror(origin, normal),
            plane: Some([origin, normal]),
        };
        Self::new(MIRROR, &options, vec![LoftInput::Linked(source)])
    }

    /// An offset of the curve `source`.
    #[must_use]
    pub fn offset(source: u64, options: &OffsetOptions) -> Self {
        Self::new(OFFSET, options, vec![LoftInput::Linked(source)])
    }

    /// A mesh of the surface or solid `source`.
    #[must_use]
    pub fn mesh_of(source: u64, density: f64) -> Self {
        Self::new(
            MESH_OF,
            &MeshOptions { density },
            vec![LoftInput::Linked(source)],
        )
    }

    /// A surface or solid spun from the curve `source` about an axis.
    #[must_use]
    pub fn revolve(source: u64, options: &RevolveOptions) -> Self {
        Self::new(REVOLVE, options, vec![LoftInput::Linked(source)])
    }

    /// A surface swept along the rail `inputs[0]` through the cross sections `inputs[1..]`.
    #[must_use]
    pub fn sweep1(inputs: &[u64], options: &SweepOptions) -> Self {
        Self::new(SWEEP1, options, linked(inputs))
    }

    /// A loft through `inputs`, in order.
    #[must_use]
    pub fn loft(inputs: Vec<LoftInput>) -> Self {
        Self::new(LOFT, &serde_json::Value::Null, inputs)
    }

    pub(crate) fn new<T: Serialize>(maker: &str, options: &T, inputs: Vec<LoftInput>) -> Self {
        Self {
            maker: maker.to_string(),
            version: VERSION,
            options: serde_json::to_value(options).unwrap_or_default(),
            inputs,
            placements: Vec::new(),
        }
    }

    /// The maker's name.
    #[must_use]
    pub fn maker(&self) -> &str {
        &self.maker
    }

    /// The version of the record.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The objects it is made from, in order.
    #[must_use]
    pub fn inputs(&self) -> &[LoftInput] {
        &self.inputs
    }

    /// Whether it is a loft.
    #[must_use]
    pub fn is_loft(&self) -> bool {
        self.maker == LOFT
    }

    /// Whether this build knows its maker and can read its version, so it can be made and
    /// followed. Any other record is kept as it is.
    #[must_use]
    pub fn is_known(&self) -> bool {
        matches!(
            self.maker.as_str(),
            MIRROR
                | OFFSET
                | MESH_OF
                | LOFT
                | REVOLVE
                | SWEEP1
                | EXTRUDE
                | SWEEP2
                | PLANAR
                | NETWORK
                | PATCH
                | HATCH
        ) && self.version <= VERSION
    }

    pub(crate) fn options_as<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_value(self.options.clone()).ok()
    }

    /// The same recipe with other inputs, for a loft; other recipes are unchanged.
    pub(crate) fn with_inputs(&self, inputs: Vec<LoftInput>) -> Self {
        if self.is_loft() {
            Self {
                inputs,
                ..self.clone()
            }
        } else {
            self.clone()
        }
    }

    /// Whether it can be made from `source`'s kind of shape: a curve for a mirror, offset or
    /// loft, a surface or solid for a mesh.
    pub(crate) fn takes(&self, source: &Shape) -> bool {
        if !self.is_known() {
            return false;
        }
        match self.maker.as_str() {
            MIRROR | OFFSET => source.curve().is_some(),
            REVOLVE => source
                .curve()
                .is_some_and(|c| !matches!(c, Curve::Point { .. })),
            LOFT | SWEEP1 | EXTRUDE | SWEEP2 | PLANAR | NETWORK | PATCH | HATCH => source
                .curve()
                .is_some_and(|c| !matches!(c, Curve::Point { .. })),
            _ => source.body().is_some(),
        }
    }

    /// The object made from its sources, in order, if it can be made.
    pub(crate) fn make(&self, inputs: &[&Shape]) -> Option<Shape> {
        let made = self.make_unplaced(inputs)?;
        Some(
            self.placements
                .iter()
                .fold(made, |shape, placement| placement.apply(&shape)),
        )
    }

    /// The recipe of an object changed by `how` on its own, or together with the objects `moved`.
    /// Copied curves change with it when every linked input moves too; otherwise the object keeps
    /// its linked inputs where they are, and the change is its own placement, so a remake keeps it
    /// moved (spec §7).
    /// The placements of this recipe after the same change `how` is applied to it and to its
    /// inputs together: the change conjugated, `how⁻¹`, then the old placements, then `how`, so
    /// that the remake of the moved inputs gives the moved result exactly once.
    pub(crate) fn conjugated(&self, how: &Placement) -> Vec<Placement> {
        if self.placements.is_empty() {
            return Vec::new();
        }
        let mut placements = vec![how.inverse()];
        placements.extend(self.placements.iter().cloned());
        placements.push(how.clone());
        placements
    }

    /// The options of this recipe after the change `how` is applied to it and its inputs together:
    /// each maker moves the geometry its options hold (a mirror's plane, a revolve's axis, an
    /// offset's normal and side, an extrude's direction). `None` where a maker cannot follow, so the
    /// object forgets how it was made. A maker whose options hold no geometry keeps them.
    pub(crate) fn options_after(&self, how: &Placement) -> Option<serde_json::Value> {
        if !self.is_known() {
            return None;
        }
        match maker_of(&self.maker)? {
            Maker::Mirror => {
                let mut o: MirrorOptions = self.options_as()?;
                let [origin, normal] = o.plane?;
                let origin = how.at(origin);
                let normal = unit(how.direction(normal))?;
                o.change = Similarity::mirror(origin, normal);
                o.plane = Some([origin, normal]);
                serde_json::to_value(o).ok()
            }
            Maker::Offset => {
                let mut o: OffsetOptions = self.options_as()?;
                o.normal = unit(how.direction(o.normal))?;
                o.distance *= how.factor();
                if how.reflects() {
                    o.side = -o.side;
                }
                serde_json::to_value(o).ok()
            }
            Maker::Revolve => {
                let mut o: RevolveOptions = self.options_as()?;
                o.start = how.at(o.start);
                o.end = how.at(o.end);
                if how.reflects() {
                    o.start_angle = -o.start_angle;
                }
                serde_json::to_value(o).ok()
            }
            Maker::Extrude => {
                let mut o: ExtrudeOptions = self.options_as()?;
                o.direction = unit(how.direction(o.direction))?;
                o.distance *= how.factor();
                serde_json::to_value(o).ok()
            }
            // No geometry in their options: a mesh's density, a sweep's flags, a patch's spans,
            // a hatch's pattern (which is in the plane of its curves, and moves with them).
            Maker::MeshOf
            | Maker::Loft
            | Maker::Sweep1
            | Maker::Sweep2
            | Maker::Patch
            | Maker::Network
            | Maker::Planar
            | Maker::Hatch => Some(self.options.clone()),
        }
    }

    /// The recipe of an object changed by `how` on its own, or together with the objects `moved`.
    /// Moved together with all its linked inputs it keeps them, its options move
    /// (see [`Self::options_after`]) and its placements are conjugated (see [`Self::conjugated`]).
    /// Otherwise the change is its own placement, after the maker, so a remake keeps it.
    pub(crate) fn followed(&self, moved: &dyn Fn(u64) -> bool, how: &Placement) -> Option<Recipe> {
        let linked: Vec<u64> = self
            .inputs
            .iter()
            .filter_map(|input| match input {
                LoftInput::Linked(id) => Some(*id),
                LoftInput::Copied(_) => None,
            })
            .collect();
        let with_inputs = !linked.is_empty() && linked.iter().all(|id| moved(*id));
        if with_inputs {
            let options = self.options_after(how)?;
            let inputs = self
                .inputs
                .iter()
                .map(|input| match input {
                    LoftInput::Copied(curve) => {
                        LoftInput::Copied(how.curve(curve).unwrap_or_else(|| curve.clone()))
                    }
                    linked => linked.clone(),
                })
                .collect();
            return Some(Self {
                inputs,
                options,
                placements: self.conjugated(how),
                ..self.clone()
            });
        }
        // Moved on its own, or with no linked input to move with: the change is its own placement.
        let mut placements = self.placements.clone();
        placements.push(how.clone());
        Some(Self {
            placements,
            ..self.clone()
        })
    }

    /// The recipe of a copy made together with its inputs: linked to the copies, and its own
    /// curves changed as the copy is. Its placements are kept as they were.
    pub(crate) fn copied_together(
        &self,
        originals: &[u64],
        copies: &[u64],
        how: &Placement,
    ) -> Option<Self> {
        let options = self.options_after(how)?;
        let inputs = self
            .inputs
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => originals
                    .iter()
                    .position(|o| o == id)
                    .map_or_else(|| input.clone(), |k| LoftInput::Linked(copies[k])),
                LoftInput::Copied(curve) => {
                    LoftInput::Copied(how.curve(curve).unwrap_or_else(|| curve.clone()))
                }
            })
            .collect();
        Some(Self {
            inputs,
            options,
            placements: self.conjugated(how),
            ..self.clone()
        })
    }

    /// The recipe of a copy made alone: its linked inputs become its own copies of their curves,
    /// unchanged, and the change it took is its last placement, so it is independent of the
    /// original. `None` if a linked input has no curve.
    pub(crate) fn copied_alone(
        &self,
        curve_of: &dyn Fn(u64) -> Option<Curve>,
        how: &Placement,
    ) -> Option<Self> {
        let inputs = self
            .inputs
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => curve_of(*id).map(LoftInput::Copied),
                LoftInput::Copied(curve) => Some(LoftInput::Copied(curve.clone())),
            })
            .collect::<Option<Vec<_>>>()?;
        let mut placements = self.placements.clone();
        placements.push(how.clone());
        Some(Self {
            inputs,
            placements,
            ..self.clone()
        })
    }

    pub(crate) fn make_unplaced(&self, inputs: &[&Shape]) -> Option<Shape> {
        if !self.is_known() {
            return None;
        }
        if matches!(
            self.maker.as_str(),
            LOFT | SWEEP1 | EXTRUDE | REVOLVE | SWEEP2 | PLANAR | NETWORK | HATCH
        ) {
            return self.make_from_curves(inputs);
        }
        if self.maker == PATCH {
            return self.make_patch_from(inputs);
        }
        let source = inputs.first()?;
        match self.maker.as_str() {
            MIRROR => {
                let options: MirrorOptions = self.options_as()?;
                Some(Shape::Curve(source.curve()?.mapped(&options.change)))
            }
            OFFSET => {
                let o: OffsetOptions = self.options_as()?;
                let curve = source.curve()?;
                if o.loose {
                    return curve
                        .offset_loose(o.normal, o.distance, o.side)
                        .ok()
                        .map(Shape::Curve);
                }
                let copy = curve
                    .offset_pieces(o.normal, o.distance, o.side, o.corner)
                    .ok()?
                    .into_iter()
                    .nth(o.piece)?;
                let copy = if o.trim {
                    copy.without_loops().ok()?
                } else {
                    copy
                };
                Some(Shape::Curve(copy))
            }
            MESH_OF => {
                let options: MeshOptions = self.options_as()?;
                let body = source.body()?;
                let (low, high) = body.bounds().ok()?;
                let size = (0..3)
                    .map(|k| (high[k] - low[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let (chord, angle) = curva_mesh::density_tolerances(options.density, size);
                let made = body.mesh_with(chord, Some(angle)).ok()?;
                Some(Shape::Mesh(curva_mesh::Mesh::from_body_mesh(&made)))
            }
            _ => None,
        }
    }
    /// The surface or solid made from curves: a loft, a sweep, an extrusion or a revolve.
    pub(crate) fn make_from_curves(&self, inputs: &[&Shape]) -> Option<Shape> {
        let source = inputs.first()?;
        match self.maker.as_str() {
            LOFT => {
                let curves = curves_in(inputs)?;
                let body = curva_kernel::Body::lofted(&curves, false).ok()?;
                Some(Shape::Body(body))
            }
            EXTRUDE => {
                let o: ExtrudeOptions = self.options_as()?;
                let curves = curves_in(inputs)?;
                Some(Shape::Body(o.body(&curves).ok()?))
            }
            NETWORK => {
                let curves = curves_in(inputs)?;
                let (us, vs) = network_families(&curves)?;
                Some(Shape::Body(Body::from_network(&us, &vs).ok()?.0))
            }
            PLANAR => {
                let curves = curves_in(inputs)?;
                Some(Shape::Body(Body::planar(&curves).ok()?))
            }
            HATCH => Some(hatch::made(curves_in(inputs)?, &self.options_as()?)),
            SWEEP2 => {
                let curves = curves_in(inputs)?;
                let (rail_a, rest) = curves.split_first()?;
                let (rail_b, sections) = rest.split_first()?;
                Some(Shape::Body(
                    Body::swept_along_rails(rail_a, rail_b, sections).ok()?,
                ))
            }
            SWEEP1 => {
                let o: SweepOptions = self.options_as()?;
                let curves = curves_in(inputs)?;
                let (rail, sections) = curves.split_first()?;
                let body =
                    Body::swept_along_options(sections, rail, o.closed, o.global_shape_blending);
                Some(Shape::Body(body.ok()?))
            }
            REVOLVE => {
                let o: RevolveOptions = self.options_as()?;
                let curve = source.curve()?;
                if matches!(curve, Curve::Point { .. }) {
                    return None;
                }
                let axis = sub(o.end, o.start);
                let turned = match unit(axis) {
                    Some(a) if o.start_angle != 0.0 => curve.mapped(&Similarity::rotation(
                        o.start,
                        a,
                        o.start_angle.to_radians(),
                    )),
                    _ => curve.clone(),
                };
                let cap = o.degrees < FULL_TURN_DEGREES && curve.is_closed().unwrap_or(false);
                let body =
                    Body::revolved(&[turned], o.start, axis, o.degrees.to_radians(), cap).ok()?;
                Some(Shape::Body(body))
            }
            _ => None,
        }
    }
}
