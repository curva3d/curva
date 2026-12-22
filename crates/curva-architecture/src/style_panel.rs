//! The Styles panel's rules for its list and for copying, renaming and deleting a style (spec
//! `docs/specs/styles-panel.md`, steps 1 to 3). Only logic: the panel draws it, and no drawing is
//! here. The built-in `Default` style of every kind can be edited, but never renamed or deleted.

use crate::style::{Error, Kind, Styles};

/// The built-in style of every kind. It can be edited, but not renamed or deleted.
pub const DEFAULT: &str = "Default";

/// One row of the panel's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The style's name.
    pub name: String,
    /// How many objects use the style.
    pub users: usize,
    /// Whether this is the built-in style, which cannot be renamed or deleted.
    pub built_in: bool,
}

/// Why the panel refused a change to a style.
#[derive(Debug, PartialEq, Eq)]
pub enum PanelError {
    /// The built-in style cannot be renamed or deleted. Carries its name.
    BuiltIn(String),
    /// The style is in use by this many objects, so it cannot be deleted.
    InUse {
        /// The style's name.
        name: String,
        /// How many objects use it.
        users: usize,
    },
    /// The change is not allowed by the styles themselves.
    Styles(Error),
}

impl From<Error> for PanelError {
    fn from(error: Error) -> Self {
        Self::Styles(error)
    }
}

impl std::fmt::Display for PanelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BuiltIn(name) => write!(f, "{name} keeps its name and can't be deleted"),
            Self::InUse { name, users } => write!(f, "{name} is used by {users}"),
            Self::Styles(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PanelError {}

/// The styles of `kind`, in the order they were made, with how many objects use each. `users`
/// gives the number of objects that use a style, by its name.
pub fn list(styles: &Styles, kind: Kind, users: impl Fn(&str) -> usize) -> Vec<Row> {
    styles
        .of_kind(kind)
        .map(|style| Row {
            name: style.name.clone(),
            users: users(&style.name),
            built_in: style.name == DEFAULT,
        })
        .collect()
}

/// A name for a copy of `from` that no style of `kind` has: `From (2)`, then `From (3)`, and so on.
#[must_use]
pub fn copy_name(styles: &Styles, kind: Kind, from: &str) -> String {
    (2..)
        .map(|n| format!("{from} ({n})"))
        .find(|name| styles.get(kind, name).is_none())
        .unwrap_or_default()
}

/// Copies style `from` under a free name, and returns that name.
///
/// # Errors
///
/// When `from` does not exist.
pub fn duplicate(styles: &mut Styles, kind: Kind, from: &str) -> Result<String, PanelError> {
    let to = copy_name(styles, kind, from);
    styles.duplicate(kind, from, &to)?;
    Ok(to)
}

/// Renames style `from` to `to`. The built-in style cannot be renamed, and the name must be free.
///
/// # Errors
///
/// When `from` is the built-in style, or `to` is taken, or `from` does not exist.
pub fn rename(styles: &mut Styles, kind: Kind, from: &str, to: &str) -> Result<(), PanelError> {
    if from == DEFAULT {
        return Err(PanelError::BuiltIn(from.to_owned()));
    }
    styles.rename(kind, from, to)?;
    Ok(())
}

/// Deletes style `name`, which `users` objects use. The built-in style cannot be deleted, and a
/// style in use cannot be deleted; the error gives the count, and nothing changes.
///
/// # Errors
///
/// When `name` is the built-in style, or it is in use, or it does not exist.
pub fn delete(styles: &mut Styles, kind: Kind, name: &str, users: usize) -> Result<(), PanelError> {
    if name == DEFAULT {
        return Err(PanelError::BuiltIn(name.to_owned()));
    }
    if users > 0 {
        return Err(PanelError::InUse {
            name: name.to_owned(),
            users,
        });
    }
    styles.delete(kind, name, 0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Content, Size, StyleLayer};
    use crate::wall_types::WallLayer;

    fn layers() -> Content {
        Content::Layers(vec![StyleLayer {
            id: 1,
            layer: WallLayer {
                thickness: 0.2,
                function: "structure".into(),
                core: true,
            },
            material: None,
        }])
    }

    fn sizes() -> Content {
        Content::Sizes(vec![Size {
            name: "300 x 300".into(),
            width: 300.0,
            height: 300.0,
        }])
    }

    fn styles() -> Styles {
        let mut styles = Styles::new();
        styles
            .create(Kind::Wall, DEFAULT, layers())
            .expect("a style");
        styles
            .create(Kind::Wall, "Brick", layers())
            .expect("a style");
        styles.create(Kind::Slab, "Oak", layers()).expect("a style");
        styles
            .create(Kind::Column, "Steel", sizes())
            .expect("a style");
        styles
    }

    #[test]
    fn the_list_shows_only_the_kind_with_its_users_and_marks_the_built_in_style() {
        let styles = styles();
        let rows = list(
            &styles,
            Kind::Wall,
            |name| if name == "Brick" { 2 } else { 0 },
        );
        assert_eq!(
            rows,
            vec![
                Row {
                    name: DEFAULT.into(),
                    users: 0,
                    built_in: true,
                },
                Row {
                    name: "Brick".into(),
                    users: 2,
                    built_in: false,
                },
            ]
        );
    }

    #[test]
    fn a_duplicate_gets_a_free_name_and_the_next_one_after_it() {
        let mut styles = styles();
        assert_eq!(
            duplicate(&mut styles, Kind::Wall, "Brick"),
            Ok("Brick (2)".into())
        );
        assert_eq!(
            duplicate(&mut styles, Kind::Wall, "Brick"),
            Ok("Brick (3)".into())
        );
        assert!(styles.get(Kind::Wall, "Brick (3)").is_some());
    }

    #[test]
    fn a_style_can_be_renamed_to_a_free_name_but_not_to_a_taken_one() {
        let mut styles = styles();
        assert_eq!(rename(&mut styles, Kind::Wall, "Brick", "Clay"), Ok(()));
        assert!(styles.get(Kind::Wall, "Clay").is_some());
        assert!(matches!(
            rename(&mut styles, Kind::Wall, "Clay", DEFAULT),
            Err(PanelError::Styles(_))
        ));
    }

    #[test]
    fn the_built_in_style_cannot_be_renamed_or_deleted() {
        let mut styles = styles();
        assert_eq!(
            rename(&mut styles, Kind::Wall, DEFAULT, "Plain"),
            Err(PanelError::BuiltIn(DEFAULT.into()))
        );
        assert_eq!(
            delete(&mut styles, Kind::Wall, DEFAULT, 0),
            Err(PanelError::BuiltIn(DEFAULT.into()))
        );
        assert!(styles.get(Kind::Wall, DEFAULT).is_some());
    }

    #[test]
    fn a_style_in_use_is_not_deleted_and_the_error_gives_the_count() {
        let mut styles = styles();
        assert_eq!(
            delete(&mut styles, Kind::Wall, "Brick", 3),
            Err(PanelError::InUse {
                name: "Brick".into(),
                users: 3,
            })
        );
        assert!(styles.get(Kind::Wall, "Brick").is_some());
    }

    #[test]
    fn an_unused_style_is_deleted() {
        let mut styles = styles();
        assert_eq!(delete(&mut styles, Kind::Wall, "Brick", 0), Ok(()));
        assert!(styles.get(Kind::Wall, "Brick").is_none());
    }
}
