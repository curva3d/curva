//! Standard steel I sections by name. Sources, stated as data:
//! - IPE: Eurocode Applied's IPE design-properties page (`cdn.eurocodeapplied.com`), mm and mm².
//! - HEA, HEB, HEM 100 to 600: stad.fr's HE sections range page (`www.stad.fr/en/sections-products-ranges-he`),
//!   mm, with areas given in cm² there and kept here in mm².
//!
//! The root radius is kept; the drawn body does not use it yet.

/// One standard section, in millimetres (`area` in mm²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    /// The name, such as `IPE 200`.
    pub name: &'static str,
    /// Depth, in millimetres.
    pub depth: f64,
    /// Flange width, in millimetres.
    pub width: f64,
    /// Web thickness, in millimetres.
    pub web: f64,
    /// Flange thickness, in millimetres.
    pub flange: f64,
    /// Root radius, in millimetres.
    pub root: f64,
    /// Area, in mm².
    pub area: f64,
}

/// The IPE sections, IPE 80 to IPE 600.
pub const IPE: [Section; 18] = [
    Section {
        name: "IPE 80",
        depth: 80.0,
        width: 46.0,
        web: 3.8,
        flange: 5.2,
        root: 5.0,
        area: 764.0,
    },
    Section {
        name: "IPE 100",
        depth: 100.0,
        width: 55.0,
        web: 4.1,
        flange: 5.7,
        root: 7.0,
        area: 1032.0,
    },
    Section {
        name: "IPE 120",
        depth: 120.0,
        width: 64.0,
        web: 4.4,
        flange: 6.3,
        root: 7.0,
        area: 1321.0,
    },
    Section {
        name: "IPE 140",
        depth: 140.0,
        width: 73.0,
        web: 4.7,
        flange: 6.9,
        root: 7.0,
        area: 1643.0,
    },
    Section {
        name: "IPE 160",
        depth: 160.0,
        width: 82.0,
        web: 5.0,
        flange: 7.4,
        root: 9.0,
        area: 2009.0,
    },
    Section {
        name: "IPE 180",
        depth: 180.0,
        width: 91.0,
        web: 5.3,
        flange: 8.0,
        root: 9.0,
        area: 2395.0,
    },
    Section {
        name: "IPE 200",
        depth: 200.0,
        width: 100.0,
        web: 5.6,
        flange: 8.5,
        root: 12.0,
        area: 2848.0,
    },
    Section {
        name: "IPE 220",
        depth: 220.0,
        width: 110.0,
        web: 5.9,
        flange: 9.2,
        root: 12.0,
        area: 3337.0,
    },
    Section {
        name: "IPE 240",
        depth: 240.0,
        width: 120.0,
        web: 6.2,
        flange: 9.8,
        root: 15.0,
        area: 3912.0,
    },
    Section {
        name: "IPE 270",
        depth: 270.0,
        width: 135.0,
        web: 6.6,
        flange: 10.2,
        root: 15.0,
        area: 4595.0,
    },
    Section {
        name: "IPE 300",
        depth: 300.0,
        width: 150.0,
        web: 7.1,
        flange: 10.7,
        root: 15.0,
        area: 5381.0,
    },
    Section {
        name: "IPE 330",
        depth: 330.0,
        width: 160.0,
        web: 7.5,
        flange: 11.5,
        root: 18.0,
        area: 6261.0,
    },
    Section {
        name: "IPE 360",
        depth: 360.0,
        width: 170.0,
        web: 8.0,
        flange: 12.7,
        root: 18.0,
        area: 7273.0,
    },
    Section {
        name: "IPE 400",
        depth: 400.0,
        width: 180.0,
        web: 8.6,
        flange: 13.5,
        root: 21.0,
        area: 8446.0,
    },
    Section {
        name: "IPE 450",
        depth: 450.0,
        width: 190.0,
        web: 9.4,
        flange: 14.6,
        root: 21.0,
        area: 9882.0,
    },
    Section {
        name: "IPE 500",
        depth: 500.0,
        width: 200.0,
        web: 10.2,
        flange: 16.0,
        root: 21.0,
        area: 11552.0,
    },
    Section {
        name: "IPE 550",
        depth: 550.0,
        width: 210.0,
        web: 11.1,
        flange: 17.2,
        root: 24.0,
        area: 13442.0,
    },
    Section {
        name: "IPE 600",
        depth: 600.0,
        width: 220.0,
        web: 12.0,
        flange: 19.0,
        root: 24.0,
        area: 15598.0,
    },
];

pub use crate::steel_sections_he::{HEA, HEB, HEM};

/// Every table, IPE, HEA, HEB and HEM, in order.
fn all() -> impl Iterator<Item = &'static Section> {
    IPE.iter()
        .chain(HEA.iter())
        .chain(HEB.iter())
        .chain(HEM.iter())
}

/// A name in the form the tables use (`HEA200`), from `HEA 200` or the source page's `HE 200 A`.
fn canonical(name: &str) -> String {
    let upper: String = name
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    match upper.strip_prefix("HE") {
        Some(rest)
            if rest.chars().last().is_some_and(|c| c.is_ascii_alphabetic()) && rest.len() > 1 =>
        {
            let (digits, letter) = rest.split_at(rest.len() - 1);
            if digits.chars().all(|c| c.is_ascii_digit()) && !digits.is_empty() && letter != "X" {
                return format!("HE{letter}{digits}");
            }
            upper
        }
        _ => upper,
    }
}

/// The section a name gives (`IPE 300`, `HEA 200`, `HE 200 A`, in any case), if a table has it.
#[must_use]
pub fn by_name(name: &str) -> Option<&'static Section> {
    let wanted = canonical(name);
    all().find(|s| canonical(s.name) == wanted)
}

/// The area the dimensions give, in mm²: two flanges, the web between them, and the four root
/// fillets (`4 - pi` times the radius squared, less the corner each one leaves).
#[must_use]
pub fn area_of(s: &Section) -> f64 {
    2.0 * s.width * s.flange
        + (s.depth - 2.0 * s.flange) * s.web
        + (4.0 - std::f64::consts::PI) * s.root * s.root
}

/// The values a member takes from a standard section: its name, its profile and its sizes in
/// metres, as a member's own values keep them.
#[must_use]
pub fn member_values(s: &Section) -> serde_json::Map<String, serde_json::Value> {
    let mut values = serde_json::Map::new();
    values.insert("section".into(), serde_json::json!(s.name));
    values.insert("profile_kind".into(), serde_json::json!("i_section"));
    values.insert("width".into(), serde_json::json!(s.width / 1000.0));
    values.insert("depth".into(), serde_json::json!(s.depth / 1000.0));
    values.insert(
        "flange_thickness".into(),
        serde_json::json!(s.flange / 1000.0),
    );
    values.insert("web_thickness".into(), serde_json::json!(s.web / 1000.0));
    values
}

/// What Properties shows for an I section: the name of the standard section its sizes still match,
/// or "Custom" once a size has been changed by hand. `None` for any other profile.
#[must_use]
pub fn label(values: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    if values.get("profile_kind").and_then(|v| v.as_str()) != Some("i_section") {
        return None;
    }
    let named = values
        .get("section")
        .and_then(|v| v.as_str())
        .and_then(by_name);
    let matches = |key: &str, want: f64| {
        values
            .get(key)
            .and_then(|v| v.as_f64())
            .is_some_and(|got| (got - want / 1000.0).abs() < 1e-9)
    };
    Some(match named {
        Some(s)
            if matches("width", s.width)
                && matches("depth", s.depth)
                && matches("flange_thickness", s.flange)
                && matches("web_thickness", s.web) =>
        {
            s.name.to_owned()
        }
        _ => "Custom".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_area_is_within_one_percent_of_its_published_area() {
        for s in all() {
            let a = area_of(s);
            assert!(
                (a - s.area).abs() <= 0.01 * s.area,
                "{}: {a} against {}",
                s.name,
                s.area
            );
        }
    }

    #[test]
    fn the_source_page_form_of_a_name_finds_the_same_section() {
        assert_eq!(by_name("HE 200 A").map(|s| s.name), Some("HEA 200"));
        assert_eq!(by_name("HE 300 M").map(|s| s.name), Some("HEM 300"));
        assert_eq!(by_name("HEB200").map(|s| s.depth), Some(200.0));
    }
    #[test]
    fn a_name_finds_its_section_in_any_case() {
        assert_eq!(by_name("ipe 300").map(|s| s.depth), Some(300.0));
        assert!(by_name("IPE 90").is_none());
    }

    #[test]
    fn a_named_section_is_labelled_until_a_size_is_changed_by_hand() {
        let ipe = by_name("IPE 300").expect("in the table");
        let mut values = member_values(ipe);
        assert_eq!(label(&values).as_deref(), Some("IPE 300"));
        values.insert("depth".into(), serde_json::json!(0.31));
        assert_eq!(label(&values).as_deref(), Some("Custom"));
    }

    #[test]
    fn a_member_that_is_not_an_i_section_has_no_section_label() {
        let mut values = serde_json::Map::new();
        values.insert("profile_kind".into(), serde_json::json!("rectangle"));
        assert_eq!(label(&values), None);
    }
}
