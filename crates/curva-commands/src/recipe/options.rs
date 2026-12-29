//! Options of a recipe: what each holds, as Rhino offers them.

#[allow(clippy::wildcard_imports)]
use super::*;

/// What an option holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OptionKind {
    /// Yes or no, flipped by choosing it; remembered between runs.
    Toggle(bool),
    /// Yes or no for this run only, flipped by choosing it: each run starts at the default, as
    /// Rhino's Fillet goes back to `Dynamic=No` (#845). Read with
    /// [`Context::toggle`](super::Context::toggle).
    ThisRun(bool),
    /// A number, typed after choosing it; remembered between runs.
    Number(f64),
    /// An area, typed after choosing it in the model's unit squared; remembered between runs in
    /// square millimetres, as a length is kept in millimetres (see `Document::remember_area`).
    Area(f64),
    /// A whole number from `low` to `high`, typed after choosing it, such as a curve's degree;
    /// remembered between runs.
    Whole {
        /// Its value until another is typed.
        default: u32,
        /// The least it may be.
        low: u32,
        /// The most it may be.
        high: u32,
    },
    /// A length, typed after choosing it: more than zero, or zero too when `zero` is set;
    /// remembered between runs.
    Distance {
        /// Its value until another is typed. In millimetres when `millimetres` is set, else in the model's unit.
        default: f64,
        /// Whether zero is allowed, as for a fillet's radius.
        zero: bool,
        /// Whether `default` is a real size in millimetres, which the recipe converts to the model's
        /// unit (a metre model starts at 3 m, not 3000 m); what is typed is kept in millimetres too.
        millimetres: bool,
    },
    /// A length of either sign, typed after choosing it: a positive one is to the left of the
    /// drawn line and a negative one to its right, zero is the line itself; remembered between
    /// runs. Read like [`OptionKind::Distance`] but with no sign check.
    SignedDistance {
        /// Its value until another is typed.
        default: f64,
    },
    /// Two lengths, both more than zero, typed one after the other when it is chosen, such as
    /// Chamfer's `Distances=1,2`; remembered between runs. The second is
    /// [`Context::second_number`].
    Distances(f64),
    /// A length, zero or more, that is the model's absolute tolerance until another is typed,
    /// as Rhino's SelChain starts its `GapTolerance`; remembered between runs.
    Tolerance,
    /// A way of making the result, such as Arc's `StartPoint`: choosing it switches to it for this
    /// run, and the steps can change with it.
    Mode,
    /// Finishes the command at once in this way, such as `Close` on a polyline; the recipe sees
    /// it as the mode.
    Finish,
    /// Takes back the last answer, as Rhino's `Undo` option does while drawing.
    Undo,
    /// Does something in the middle of the run, such as CrvSeam's `Flip`: choosing it is an answer
    /// of its own, [`Value::Word`], which the recipe finds among the others in its place.
    Act,
    /// The point that answered its step when the command last finished, as Rhino's Rotate offers
    /// `UseLastCenter`: offered only by a step that lists it ([`StepDef::offering`]), once there
    /// is such a point, and choosing it answers that step with the point.
    Last,
    /// The line that its two steps were answered with when the command last finished, as
    /// Rhino's Rotate3D offers `UseLastAxis`: offered only by the first of the two steps
    /// ([`StepDef::offering`]), once there is such a line, and choosing it answers both steps
    /// with its ends, as [`OptionKind::Last`] answers one.
    LastLine,
    /// A name, typed after choosing it, such as a hatch pattern's; one of the recipe's
    /// [`Recipe::choices`](super::Recipe::choices) when it gives them. Remembered between runs.
    Name(&'static str),
    /// Takes a point after it is chosen, as a tangent's direction does: the point is asked
    /// (`prompt`) and read back with [`Context::aim`](super::Context::aim). Undo takes it back.
    Aim {
        /// The prompt that asks for the point.
        prompt: &'static str,
    },
    /// A pick on a mesh, a face or an edge, that fills the number option `fills`: chosen, it asks
    /// for the pick (`prompt`), then the value the recipe gives the pick
    /// ([`Recipe::value_of_pick`](super::Recipe::value_of_pick)) goes into `fills`, and the options
    /// come back. Enter, or Escape at the pick, goes back to the options with nothing changed, and
    /// a pick that gives no value asks again. Rhino's window buttons, such as "Select smallest
    /// face", are this.
    Pick {
        /// The number options the pick fills, each with the same value.
        fills: &'static [&'static str],
        /// The prompt that asks for the pick.
        prompt: &'static str,
    },
    /// One of two names, flipped by choosing it, as Rhino's `ExtendArcsBy` flips between `Arc`
    /// and `Line` (#845): the first until the other is chosen. Read with
    /// [`Context::name`](super::Context::name); remembered between runs.
    Flip(&'static str, &'static str),
}

impl OptionKind {
    /// Whether the option's number is a length, shown and typed in the model's unit.
    #[must_use]
    pub fn is_length(&self) -> bool {
        matches!(
            self,
            Self::Distance { .. }
                | Self::SignedDistance { .. }
                | Self::Distances(_)
                | Self::Tolerance
        )
    }
}

/// One option of a command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptionDef {
    /// Its name, as typed and shown.
    pub name: &'static str,
    /// What it holds.
    pub kind: OptionKind,
    /// For a number remembered for each value of a name option, as Rhino's MeshSphere keeps
    /// one `Subdivisions` for each style: that option, and the starting value for each of its
    /// values (the kind's own default for any other).
    pub per: Option<Per>,
}

/// A number option remembered for each value of a name option (see [`OptionDef::per`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Per {
    /// The name option whose value it is remembered for.
    pub by: &'static str,
    /// The starting value for each of that option's values.
    pub starting: &'static [(&'static str, f64)],
}

impl OptionDef {
    /// An option that is an answer of its own ([`OptionKind::Act`]).
    #[must_use]
    pub const fn act(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Act,
            per: None,
        }
    }

    /// An option giving its step the point that answered it last time ([`OptionKind::Last`]).
    #[must_use]
    pub const fn last(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Last,
            per: None,
        }
    }

    /// An option giving its first step the line its two steps were answered with last time
    /// ([`OptionKind::LastLine`]).
    #[must_use]
    pub const fn last_line(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::LastLine,
            per: None,
        }
    }

    /// The same number option, remembered for each value of the name option `by`, starting at
    /// the value `starting` gives for it, as Rhino's MeshSphere keeps `Subdivisions` per style
    /// (Quad 2, Triangle 1).
    #[must_use]
    pub const fn per(self, by: &'static str, starting: &'static [(&'static str, f64)]) -> Self {
        Self {
            per: Some(Per { by, starting }),
            ..self
        }
    }

    /// A yes-or-no option.
    #[must_use]
    pub const fn toggle(name: &'static str, default: bool) -> Self {
        Self {
            name,
            kind: OptionKind::Toggle(default),
            per: None,
        }
    }

    /// A yes-or-no option for this run only, `default` as each run starts.
    #[must_use]
    pub const fn this_run(name: &'static str, default: bool) -> Self {
        Self {
            name,
            kind: OptionKind::ThisRun(default),
            per: None,
        }
    }

    /// A number option.
    #[must_use]
    pub const fn number(name: &'static str, default: f64) -> Self {
        Self {
            name,
            kind: OptionKind::Number(default),
            per: None,
        }
    }

    /// An area option, in the model's unit squared, remembered in square millimetres.
    #[must_use]
    pub const fn area(name: &'static str, default: f64) -> Self {
        Self {
            name,
            kind: OptionKind::Area(default),
            per: None,
        }
    }

    /// A length option: more than zero, or zero too when `zero` is set.
    #[must_use]
    pub const fn distance(name: &'static str, default: f64, zero: bool) -> Self {
        Self {
            name,
            kind: OptionKind::Distance {
                default,
                zero,
                millimetres: false,
            },
            per: None,
        }
    }

    /// A length option whose default is a real size in millimetres, such as a wall's Height of
    /// 3000 mm: a model in another unit starts at the same real size.
    #[must_use]
    pub const fn size(name: &'static str, default_mm: f64, zero: bool) -> Self {
        Self {
            name,
            kind: OptionKind::Distance {
                default: default_mm,
                zero,
                millimetres: true,
            },
            per: None,
        }
    }

    /// A length of either sign ([`OptionKind::SignedDistance`]): a positive one is to the left of the
    /// drawn line, a negative one to its right.
    #[must_use]
    pub const fn signed_distance(name: &'static str, default: f64) -> Self {
        Self {
            name,
            kind: OptionKind::SignedDistance { default },
            per: None,
        }
    }

    /// A length option that is the model's absolute tolerance until another is typed
    /// ([`OptionKind::Tolerance`]).
    #[must_use]
    pub const fn tolerance(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Tolerance,
            per: None,
        }
    }

    /// Two lengths asked one after the other, both `default` until others are typed.
    #[must_use]
    pub const fn distances(name: &'static str, default: f64) -> Self {
        Self {
            name,
            kind: OptionKind::Distances(default),
            per: None,
        }
    }

    /// Why `value` cannot be this option's value, if it cannot.
    pub(super) fn refuses(&self, value: f64) -> Option<Message> {
        let name = self.name.to_owned();
        match self.kind {
            OptionKind::Whole { low, high, .. }
                if value.fract() != 0.0 || value < f64::from(low) || value > f64::from(high) =>
            {
                Some(Message::with(
                    "error.option_whole",
                    vec![name, low.to_string(), high.to_string()],
                ))
            }
            OptionKind::Distance { zero: true, .. } | OptionKind::Tolerance if value < 0.0 => {
                Some(Message::with("error.option_negative", vec![name]))
            }
            OptionKind::Distance { zero: false, .. } | OptionKind::Distances(_) if value <= 0.0 => {
                Some(Message::with("error.option_positive", vec![name]))
            }
            _ if !value.is_finite() => Some(Message::with("error.bad_number", vec![name])),
            _ => None,
        }
    }

    /// A whole-number option, from `low` to `high`.
    #[must_use]
    pub const fn whole(name: &'static str, default: u32, low: u32, high: u32) -> Self {
        Self {
            name,
            kind: OptionKind::Whole { default, low, high },
            per: None,
        }
    }

    /// A way of making the result.
    #[must_use]
    pub const fn mode(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Mode,
            per: None,
        }
    }

    /// An option that finishes the command in its own way.
    #[must_use]
    pub const fn finish(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Finish,
            per: None,
        }
    }

    /// An option that takes a point after it is chosen, such as a tangent's direction (see
    /// [`OptionKind::Aim`]); the point is read with [`Context::aim`](super::Context::aim).
    #[must_use]
    pub const fn aim(name: &'static str, prompt: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Aim { prompt },
            per: None,
        }
    }

    /// A pick on a mesh that fills number option `fills` (see [`OptionKind::Pick`]).
    #[must_use]
    pub const fn pick(
        name: &'static str,
        fills: &'static [&'static str],
        prompt: &'static str,
    ) -> Self {
        Self {
            name,
            kind: OptionKind::Pick { fills, prompt },
            per: None,
        }
    }

    /// A name option, `default` until another is typed.
    #[must_use]
    pub const fn name(name: &'static str, default: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Name(default),
            per: None,
        }
    }

    /// A choice of two names that choosing flips, `first` until `second` is chosen.
    #[must_use]
    pub const fn flip(name: &'static str, first: &'static str, second: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Flip(first, second),
            per: None,
        }
    }

    /// Rhino's `Undo` while drawing: takes back the last answer.
    #[must_use]
    pub const fn undo() -> Self {
        Self {
            name: "Undo",
            kind: OptionKind::Undo,
            per: None,
        }
    }
}
