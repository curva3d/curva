//! Steps of a recipe: what each asks for.

#[allow(clippy::wildcard_imports)]
use super::*;

/// One step of a recipe: what it asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct StepDef {
    /// The prompt's key in the translation file.
    pub prompt: &'static str,
    /// The sort of answer.
    pub kind: Kind,
    /// Where it measures from: typed distances and angles, and the cursor tag, start here.
    pub from: Option<Point>,
    /// For a size along a direction: where it starts and the direction, of length 1.
    pub along: Option<(Point, Point)>,
    /// Whether Enter with nothing typed answers it.
    pub optional: bool,
    /// Which of the recipe's options this step offers: all of them unless a list is given.
    pub options: Option<Vec<&'static str>>,
    /// The number option a number typed at this step sets, as Rhino's Offset takes a distance at
    /// its side prompt; the step is then asked again.
    pub sets: Option<&'static str>,
    /// A number step whose answer is remembered under this name: Enter then gives the last one
    /// (or the starting value), shown in the prompt, as Rhino offers its defaults.
    pub remembered: Option<(&'static str, f64)>,
    /// Whether the remembered number is a length, kept in millimetres (see
    /// [`Document::remembered_length`](curva_document::Document::remembered_length)).
    pub remembered_is_length: bool,
    /// Whether it picks a rectangle's far corner, so the tag shows width × depth.
    pub corner: bool,
    /// Whether a click on a wall's path line answers it too, at the nearest point on that line.
    /// Off for steps that take only curves, which then refuse a click on a wall.
    pub walls: bool,
    /// For objects: which sort it takes.
    pub only: Only,
    /// For objects and parts of meshes: how many it needs; with fewer it asks again.
    pub least: usize,
    /// For objects and parts of meshes: how many it takes at most; with more it asks again.
    pub most: usize,
    /// For objects: whether objects chosen at an earlier step are left out.
    pub apart: bool,
    /// A panel the interface shows for this step, such as the mesh settings (issue #387).
    pub panel: Option<crate::Panel>,
    /// For a choice of words: the name option it sets and the words it offers, as Rhino asks
    /// Fill's "Patch style" at a prompt of its own.
    pub choice: Option<(&'static str, &'static [&'static str])>,
    /// For objects: whether parts picked with Ctrl+Shift (and control points) answer it when no
    /// object is selected, so the command changes those parts, as Rhino transforms sub-objects.
    pub parts: bool,
    /// For mesh parts: whether only faces are taken, as Rhino's "Select mesh faces" (#819).
    pub faces_only: bool,
    /// For mesh parts: the one kind taken, if only one (see [`crate::PartOnly`]).
    pub parts_only: Option<crate::PartOnly>,
    /// For objects: whether typed words answer it too, given as [`crate::recipe::Value::Text`].
    pub words: bool,
    /// For objects: whether a pick takes one member of a group, not the whole group.
    pub members: bool,
    /// For the first objects step: whether a selection made beforehand is set aside rather than
    /// answering it ([`Self::setting_selection_aside`]).
    pub aside: bool,
    /// For a point: a box dragged in a viewport answers it with the objects it takes, in this
    /// mode ([`Self::selecting_in_box`]).
    pub in_box: Option<crate::BoxMode>,
}

/// Which sort of objects a step takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    /// Any object.
    #[default]
    Any,
    /// Curves.
    Curves,
    /// Surfaces and solids.
    Bodies,
    /// What can be meshed: surfaces, solids and SubDs.
    Meshable,
    /// What can be measured: surfaces, solids and meshes.
    Measurable,
    /// Objects in a group.
    Grouped,
    /// Hidden objects that can be shown: not on a layer that is off or locked, and not kept
    /// hidden by a live boolean. While such a step asks, the interface draws them alone.
    Hidden,
    /// Closed curves, as Rhino's SelBoundary takes: not a clipping plane's rectangle.
    ClosedCurves,
}

impl StepDef {
    fn new(prompt: &'static str, kind: Kind) -> Self {
        Self {
            prompt,
            kind,
            from: None,
            along: None,
            optional: false,
            options: None,
            sets: None,
            remembered: None,
            remembered_is_length: false,
            corner: false,
            walls: false,
            only: Only::Any,
            least: 1,
            most: usize::MAX,
            apart: false,
            panel: None,
            choice: None,
            parts: false,
            faces_only: false,
            parts_only: None,
            words: false,
            members: false,
            aside: false,
            in_box: None,
        }
    }

    /// Lets parts picked with Ctrl+Shift, and control points, answer this objects step when no
    /// object is selected: the command then changes those parts rather than whole objects.
    #[must_use]
    pub fn taking_parts(mut self) -> Self {
        self.parts = true;
        self
    }

    /// Asks for one of `words`, which then becomes the name `option`'s value; Enter keeps the
    /// value shown, as Rhino asks "Patch style <Automatic> ( Automatic  SingleFace ... )". The
    /// prompt gets the value as `{0}`.
    #[must_use]
    pub fn choice(
        prompt: &'static str,
        option: &'static str,
        words: &'static [&'static str],
    ) -> Self {
        Self {
            optional: true,
            choice: Some((option, words)),
            ..Self::new(prompt, Kind::Choice)
        }
    }

    /// Asks for changes to the recipe's options, each typed by its name, or Enter to accept them
    /// and run the command: the options show with their values, as Rhino asks "Change option or
    /// press Enter to accept" after the objects.
    #[must_use]
    pub fn accepting_options(prompt: &'static str) -> Self {
        Self {
            optional: true,
            ..Self::new(prompt, Kind::Choice)
        }
    }

    /// Asks for a spot on a curve, clicked; the answer is the exact point on it.
    #[must_use]
    pub fn pick(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::PickPart)
    }

    /// Asks for a spot on a curve or a wall, clicked: a wall answers at the nearest point on its
    /// path line.
    #[must_use]
    pub fn pick_curve_or_wall(prompt: &'static str) -> Self {
        Self {
            walls: true,
            ..Self::new(prompt, Kind::PickPart)
        }
    }

    /// Asks for a position.
    #[must_use]
    pub fn point(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Point)
    }

    /// Asks for a position, or a typed number instead, such as Arc's end point or angle.
    #[must_use]
    pub fn point_or_number(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::PointOrNumber)
    }

    /// Asks for a number, or a click whose distance from [`Self::from`] gives it.
    #[must_use]
    pub fn number(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Number)
    }

    /// Asks for a size along `direction` from `origin`, following the snapped mouse.
    #[must_use]
    pub fn along(prompt: &'static str, origin: Point, direction: Point) -> Self {
        Self {
            from: Some(origin),
            along: curva_kernel::unit(direction).map(|d| (origin, d)),
            ..Self::new(prompt, Kind::Number)
        }
    }

    /// Asks for edges of surfaces and solids, picked in the viewport.
    #[must_use]
    pub fn edges(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Edges)
    }

    /// Asks for faces of surfaces and solids, picked in the viewport.
    #[must_use]
    pub fn faces(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Faces)
    }

    /// Asks for points, edges and faces of meshes and SubDs, picked in the viewport; parts
    /// picked beforehand answer it (#333).
    #[must_use]
    pub fn mesh_parts(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::MeshParts)
    }

    /// Asks for edges of meshes and SubDs only: a click takes the edge nearest the pointer, even
    /// where a vertex is as near, and a window the edges inside it.
    #[must_use]
    pub fn mesh_edges(prompt: &'static str) -> Self {
        Self {
            parts_only: Some(crate::PartOnly::Edges),
            ..Self::new(prompt, Kind::MeshParts)
        }
    }

    /// Asks for vertices of meshes and SubDs only: a click takes the vertex nearest the pointer,
    /// and no edge or face.
    #[must_use]
    pub fn mesh_points(prompt: &'static str) -> Self {
        Self {
            parts_only: Some(crate::PartOnly::Points),
            ..Self::new(prompt, Kind::MeshParts)
        }
    }

    /// Asks for faces of meshes and SubDs only: a click takes the face under the pointer and a
    /// window the faces inside it, as Rhino's "Select mesh faces" (#819).
    #[must_use]
    pub fn mesh_faces(prompt: &'static str) -> Self {
        Self {
            faces_only: true,
            ..Self::new(prompt, Kind::MeshParts)
        }
    }

    /// Asks for typed words, such as a name or an id, as Rhino's SelID asks "Object ID to
    /// select" (#851); the answer is [`Value::Text`].
    #[must_use]
    pub fn text(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Path)
    }

    /// Asks for objects; a selection made beforehand answers it.
    #[must_use]
    pub fn objects(prompt: &'static str) -> Self {
        Self::new(prompt, Kind::Objects)
    }

    /// Measures from `base`.
    #[must_use]
    pub fn from(mut self, base: Point) -> Self {
        self.from = Some(base);
        self
    }

    /// Enter with nothing typed answers it.
    #[must_use]
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Offers only these of the recipe's options at this step.
    #[must_use]
    pub fn offering(mut self, options: &[&'static str]) -> Self {
        self.options = Some(options.to_vec());
        self
    }

    /// Remembers the number given under `name`; Enter gives it again, `starting` at first.
    #[must_use]
    pub fn remembered(mut self, name: &'static str, starting: f64) -> Self {
        self.remembered = Some((name, starting));
        self.optional = true;
        self
    }

    /// Remembers the length given under `name`, kept in millimetres so that it reads back as the
    /// same size in another unit; Enter gives it again, `starting` at first.
    #[must_use]
    pub fn remembered_length(mut self, name: &'static str, starting: f64) -> Self {
        self.remembered_is_length = true;
        self.remembered(name, starting)
    }

    /// Picks a rectangle's far corner: the pointer's tag shows width × depth.
    #[must_use]
    pub fn corner(mut self) -> Self {
        self.corner = true;
        self
    }

    /// Takes only curves.
    #[must_use]
    pub fn curves(mut self) -> Self {
        self.only = Only::Curves;
        self
    }

    /// Takes only surfaces and solids.
    #[must_use]
    pub fn bodies(mut self) -> Self {
        self.only = Only::Bodies;
        self
    }

    /// Needs at least `count` objects.
    #[must_use]
    pub fn at_least(mut self, count: usize) -> Self {
        self.least = count;
        self
    }

    /// Takes exactly one object, as Sweep1's rail, or one part of a mesh, as Rhino's
    /// SwapMeshEdge takes one edge (#936): one part picked beforehand answers it at once, and two
    /// or more are let go of, as in Rhino.
    #[must_use]
    pub fn one(mut self) -> Self {
        self.least = 1;
        self.most = 1;
        self
    }

    /// Leaves out objects chosen at an earlier step, as Rhino's Boolean commands do.
    #[must_use]
    pub fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    /// Takes only surfaces, solids and meshes, as Rhino's Volume and centroids do (#925).
    #[must_use]
    pub fn measurable(mut self) -> Self {
        self.only = Only::Measurable;
        self
    }

    /// Takes only what can be meshed: surfaces, solids and SubDs.
    #[must_use]
    pub fn meshable(mut self) -> Self {
        self.only = Only::Meshable;
        self
    }

    /// Takes only objects in a group, as Rhino's group commands ask for groups.
    #[must_use]
    pub fn grouped(mut self) -> Self {
        self.only = Only::Grouped;
        self
    }

    /// Takes only hidden objects, which the interface draws alone while the step asks
    /// ([`crate::Request::hidden_only`]), as Rhino's ShowSelected shows the hidden objects to
    /// pick from.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.only = Only::Hidden;
        self
    }

    /// Takes only closed curves, as Rhino's SelBoundary asks.
    #[must_use]
    pub fn closed_curves(mut self) -> Self {
        self.only = Only::ClosedCurves;
        self
    }

    /// Lets typed words answer this objects step too, as Rhino's AddToGroup takes a group's name
    /// where it asks for a group.
    #[must_use]
    pub fn or_words(mut self) -> Self {
        self.words = true;
        self
    }

    /// Makes a pick take one member of a group rather than the whole group, as Rhino's
    /// RemoveFromGroup picks.
    #[must_use]
    pub fn members(mut self) -> Self {
        self.members = true;
        self
    }

    /// Lets a box dragged in a viewport answer this point step at once with the objects it takes,
    /// in `mode` whichever way it is dragged, as Rhino's SelWindow asks; a click or a typed point
    /// is a corner, as usual ([`crate::Request::in_box`]).
    #[must_use]
    pub fn selecting_in_box(mut self, mode: crate::BoxMode) -> Self {
        self.in_box = Some(mode);
        self
    }

    /// Sets a selection made beforehand aside instead of letting it answer this first objects
    /// step, as Rhino's SelChain asks for a curve all the same and keeps that selection: the
    /// recipe finds it in [`Context::set_aside`], and Escape gives it back.
    #[must_use]
    pub fn setting_selection_aside(mut self) -> Self {
        self.aside = true;
        self
    }

    /// Shows `panel` in the interface while the step is asked; typing still answers it.
    #[must_use]
    pub fn panel(mut self, panel: crate::Panel) -> Self {
        self.panel = Some(panel);
        self
    }

    /// A number typed at this step sets the number option `option`, and the step is asked again.
    #[must_use]
    pub fn number_sets(mut self, option: &'static str) -> Self {
        self.sets = Some(option);
        self
    }
}
