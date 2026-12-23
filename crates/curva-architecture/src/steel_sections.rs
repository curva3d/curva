//! Standard steel I sections by name. Sources, stated as data:
//! - IPE: Eurocode Applied's IPE design-properties page (`cdn.eurocodeapplied.com`), mm and mm².
//! - HEA, HEB, HEM 100 to 600: stad.fr's HE sections range page (`www.stad.fr/en/sections-products-ranges-he`),
//!   mm, with areas given in cm² there and kept here in mm².
//! The root radius is kept; the drawn body does not use it yet.

/// One standard section, in millimetres (`area` in mm²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub name: &'static str,
    pub depth: f64,
    pub width: f64,
    pub web: f64,
    pub flange: f64,
    pub root: f64,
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

/// The HEA sections, HEA 100 to HEA 600 (`HE 100 A` on the source page).
pub const HEA: [Section; 19] = [
    Section {
        name: "HEA 100",
        depth: 96.0,
        width: 100.0,
        web: 5.0,
        flange: 8.0,
        root: 12.0,
        area: 2124.0,
    },
    Section {
        name: "HEA 120",
        depth: 114.0,
        width: 120.0,
        web: 5.0,
        flange: 8.0,
        root: 12.0,
        area: 2534.0,
    },
    Section {
        name: "HEA 140",
        depth: 133.0,
        width: 140.0,
        web: 5.5,
        flange: 8.5,
        root: 12.0,
        area: 3142.0,
    },
    Section {
        name: "HEA 160",
        depth: 152.0,
        width: 160.0,
        web: 6.0,
        flange: 9.0,
        root: 15.0,
        area: 3877.0,
    },
    Section {
        name: "HEA 180",
        depth: 171.0,
        width: 180.0,
        web: 6.0,
        flange: 9.5,
        root: 15.0,
        area: 4525.0,
    },
    Section {
        name: "HEA 200",
        depth: 190.0,
        width: 200.0,
        web: 6.5,
        flange: 10.0,
        root: 18.0,
        area: 5383.0,
    },
    Section {
        name: "HEA 220",
        depth: 210.0,
        width: 220.0,
        web: 7.0,
        flange: 11.0,
        root: 18.0,
        area: 6434.0,
    },
    Section {
        name: "HEA 240",
        depth: 230.0,
        width: 240.0,
        web: 7.5,
        flange: 12.0,
        root: 21.0,
        area: 7684.0,
    },
    Section {
        name: "HEA 260",
        depth: 250.0,
        width: 260.0,
        web: 7.5,
        flange: 12.5,
        root: 24.0,
        area: 8682.0,
    },
    Section {
        name: "HEA 280",
        depth: 270.0,
        width: 280.0,
        web: 8.0,
        flange: 13.0,
        root: 24.0,
        area: 9727.0,
    },
    Section {
        name: "HEA 300",
        depth: 290.0,
        width: 300.0,
        web: 8.5,
        flange: 14.0,
        root: 27.0,
        area: 11253.0,
    },
    Section {
        name: "HEA 320",
        depth: 310.0,
        width: 300.0,
        web: 9.0,
        flange: 15.5,
        root: 27.0,
        area: 12437.0,
    },
    Section {
        name: "HEA 340",
        depth: 330.0,
        width: 300.0,
        web: 9.5,
        flange: 16.5,
        root: 27.0,
        area: 13348.0,
    },
    Section {
        name: "HEA 360",
        depth: 350.0,
        width: 300.0,
        web: 10.0,
        flange: 17.5,
        root: 27.0,
        area: 14276.0,
    },
    Section {
        name: "HEA 400",
        depth: 390.0,
        width: 300.0,
        web: 11.0,
        flange: 19.0,
        root: 27.0,
        area: 15898.0,
    },
    Section {
        name: "HEA 450",
        depth: 440.0,
        width: 300.0,
        web: 11.5,
        flange: 21.0,
        root: 27.0,
        area: 17803.0,
    },
    Section {
        name: "HEA 500",
        depth: 490.0,
        width: 300.0,
        web: 12.0,
        flange: 23.0,
        root: 27.0,
        area: 19754.0,
    },
    Section {
        name: "HEA 550",
        depth: 540.0,
        width: 300.0,
        web: 12.5,
        flange: 24.0,
        root: 27.0,
        area: 21176.0,
    },
    Section {
        name: "HEA 600",
        depth: 590.0,
        width: 300.0,
        web: 13.0,
        flange: 25.0,
        root: 27.0,
        area: 22646.0,
    },
];

/// The HEB sections, HEB 100 to HEB 600 (`HE 100 B` on the source page).
pub const HEB: [Section; 19] = [
    Section {
        name: "HEB 100",
        depth: 100.0,
        width: 100.0,
        web: 6.0,
        flange: 10.0,
        root: 12.0,
        area: 2604.0,
    },
    Section {
        name: "HEB 120",
        depth: 120.0,
        width: 120.0,
        web: 6.5,
        flange: 11.0,
        root: 12.0,
        area: 3401.0,
    },
    Section {
        name: "HEB 140",
        depth: 140.0,
        width: 140.0,
        web: 7.0,
        flange: 12.0,
        root: 12.0,
        area: 4296.0,
    },
    Section {
        name: "HEB 160",
        depth: 160.0,
        width: 160.0,
        web: 8.0,
        flange: 13.0,
        root: 15.0,
        area: 5425.0,
    },
    Section {
        name: "HEB 180",
        depth: 180.0,
        width: 180.0,
        web: 8.5,
        flange: 14.0,
        root: 15.0,
        area: 6525.0,
    },
    Section {
        name: "HEB 200",
        depth: 200.0,
        width: 200.0,
        web: 9.0,
        flange: 15.0,
        root: 18.0,
        area: 7808.0,
    },
    Section {
        name: "HEB 220",
        depth: 220.0,
        width: 220.0,
        web: 9.5,
        flange: 16.0,
        root: 18.0,
        area: 9104.0,
    },
    Section {
        name: "HEB 240",
        depth: 240.0,
        width: 240.0,
        web: 10.0,
        flange: 17.0,
        root: 21.0,
        area: 10599.0,
    },
    Section {
        name: "HEB 260",
        depth: 260.0,
        width: 260.0,
        web: 10.0,
        flange: 17.5,
        root: 24.0,
        area: 11845.0,
    },
    Section {
        name: "HEB 280",
        depth: 280.0,
        width: 280.0,
        web: 10.5,
        flange: 18.0,
        root: 24.0,
        area: 13137.0,
    },
    Section {
        name: "HEB 300",
        depth: 300.0,
        width: 300.0,
        web: 11.0,
        flange: 19.0,
        root: 27.0,
        area: 14908.0,
    },
    Section {
        name: "HEB 320",
        depth: 320.0,
        width: 300.0,
        web: 11.5,
        flange: 20.5,
        root: 27.0,
        area: 16135.0,
    },
    Section {
        name: "HEB 340",
        depth: 340.0,
        width: 300.0,
        web: 12.0,
        flange: 21.5,
        root: 27.0,
        area: 17090.0,
    },
    Section {
        name: "HEB 360",
        depth: 360.0,
        width: 300.0,
        web: 12.5,
        flange: 22.5,
        root: 27.0,
        area: 18064.0,
    },
    Section {
        name: "HEB 400",
        depth: 400.0,
        width: 300.0,
        web: 13.5,
        flange: 24.0,
        root: 27.0,
        area: 19778.0,
    },
    Section {
        name: "HEB 450",
        depth: 450.0,
        width: 300.0,
        web: 14.0,
        flange: 26.0,
        root: 27.0,
        area: 21798.0,
    },
    Section {
        name: "HEB 500",
        depth: 500.0,
        width: 300.0,
        web: 14.5,
        flange: 28.0,
        root: 27.0,
        area: 23864.0,
    },
    Section {
        name: "HEB 550",
        depth: 550.0,
        width: 300.0,
        web: 15.0,
        flange: 29.0,
        root: 27.0,
        area: 25406.0,
    },
    Section {
        name: "HEB 600",
        depth: 600.0,
        width: 300.0,
        web: 15.5,
        flange: 30.0,
        root: 27.0,
        area: 26996.0,
    },
];

/// The HEM sections, HEM 100 to HEM 600 (`HE 100 M` on the source page).
pub const HEM: [Section; 19] = [
    Section {
        name: "HEM 100",
        depth: 120.0,
        width: 106.0,
        web: 12.0,
        flange: 20.0,
        root: 12.0,
        area: 5324.0,
    },
    Section {
        name: "HEM 120",
        depth: 140.0,
        width: 126.0,
        web: 12.5,
        flange: 21.0,
        root: 12.0,
        area: 6641.0,
    },
    Section {
        name: "HEM 140",
        depth: 160.0,
        width: 146.0,
        web: 13.0,
        flange: 22.0,
        root: 12.0,
        area: 8056.0,
    },
    Section {
        name: "HEM 160",
        depth: 180.0,
        width: 166.0,
        web: 14.0,
        flange: 23.0,
        root: 15.0,
        area: 9705.0,
    },
    Section {
        name: "HEM 180",
        depth: 200.0,
        width: 186.0,
        web: 14.5,
        flange: 24.0,
        root: 15.0,
        area: 11325.0,
    },
    Section {
        name: "HEM 200",
        depth: 220.0,
        width: 206.0,
        web: 15.0,
        flange: 25.0,
        root: 18.0,
        area: 13128.0,
    },
    Section {
        name: "HEM 220",
        depth: 240.0,
        width: 226.0,
        web: 15.5,
        flange: 26.0,
        root: 18.0,
        area: 14944.0,
    },
    Section {
        name: "HEM 240",
        depth: 270.0,
        width: 248.0,
        web: 18.0,
        flange: 32.0,
        root: 21.0,
        area: 19959.0,
    },
    Section {
        name: "HEM 260",
        depth: 290.0,
        width: 268.0,
        web: 18.0,
        flange: 32.5,
        root: 24.0,
        area: 21965.0,
    },
    Section {
        name: "HEM 280",
        depth: 310.0,
        width: 288.0,
        web: 18.5,
        flange: 33.0,
        root: 24.0,
        area: 24017.0,
    },
    Section {
        name: "HEM 300",
        depth: 340.0,
        width: 310.0,
        web: 21.0,
        flange: 39.0,
        root: 27.0,
        area: 30308.0,
    },
    Section {
        name: "HEM 320",
        depth: 359.0,
        width: 309.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 31205.0,
    },
    Section {
        name: "HEM 340",
        depth: 377.0,
        width: 309.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 31583.0,
    },
    Section {
        name: "HEM 360",
        depth: 395.0,
        width: 308.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 31881.0,
    },
    Section {
        name: "HEM 400",
        depth: 432.0,
        width: 307.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 32578.0,
    },
    Section {
        name: "HEM 450",
        depth: 478.0,
        width: 307.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 33544.0,
    },
    Section {
        name: "HEM 500",
        depth: 524.0,
        width: 306.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 34430.0,
    },
    Section {
        name: "HEM 550",
        depth: 572.0,
        width: 306.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 35438.0,
    },
    Section {
        name: "HEM 600",
        depth: 620.0,
        width: 305.0,
        web: 21.0,
        flange: 40.0,
        root: 27.0,
        area: 36366.0,
    },
];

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
