//! The style picker of the wall insert dialog, with no drawing: the names of the wall styles to
//! offer, and the style a name picks. The styles are the shared ones in `style.rs`: a wall style
//! holds layers, and only wall styles are offered.

use crate::style::{Kind, Style, Styles};

/// The names of the wall styles to offer, in the order the styles hold them.
#[must_use]
pub fn style_names(styles: &Styles) -> Vec<String> {
    styles.of_kind(Kind::Wall).map(|s| s.name.clone()).collect()
}

/// The wall style with this name, or `None` when there is none with it.
#[must_use]
pub fn pick<'a>(styles: &'a Styles, name: &str) -> Option<&'a Style> {
    styles.get(Kind::Wall, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Content, Size, StyleLayer};
    use crate::wall_types::WallLayer;

    fn layer(id: u32, thickness: f64, core: bool) -> StyleLayer {
        StyleLayer {
            id,
            layer: WallLayer {
                thickness,
                function: "structure".to_owned(),
                core,
            },
            material: None,
        }
    }

    fn styles() -> Styles {
        let mut styles = Styles::new();
        styles
            .create(
                Kind::Wall,
                "Basic",
                Content::Layers(vec![layer(1, 0.2, true)]),
            )
            .expect("a wall style");
        styles
            .create(
                Kind::Wall,
                "Cavity",
                Content::Layers(vec![layer(1, 0.1, false), layer(2, 0.1, true)]),
            )
            .expect("a second wall style");
        styles
            .create(
                Kind::Column,
                "300 x 300",
                Content::Sizes(vec![Size {
                    name: "300 x 300".to_owned(),
                    width: 300.0,
                    height: 300.0,
                }]),
            )
            .expect("a column style");
        styles
    }

    #[test]
    fn only_wall_styles_are_offered() {
        let names = style_names(&styles());
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.contains(&"Basic".to_owned()) && names.contains(&"Cavity".to_owned()));
        assert!(!names.iter().any(|n| n == "300 x 300"));
    }

    #[test]
    fn names_are_unique() {
        let names = style_names(&styles());
        let mut seen = std::collections::HashSet::new();
        assert!(names.iter().all(|n| seen.insert(n.as_str())), "{names:?}");
    }

    #[test]
    fn picking_a_name_gives_that_wall_style_and_an_unknown_name_gives_none() {
        let styles = styles();
        let picked = pick(&styles, "Cavity").expect("Cavity is a wall style");
        assert_eq!(picked.kind, Kind::Wall);
        assert!(matches!(&picked.content, Content::Layers(l) if l.len() == 2));
        assert!(pick(&styles, "no such wall style").is_none());
        assert!(
            pick(&styles, "300 x 300").is_none(),
            "a column style is not a wall style"
        );
    }
}
