//! Which sheets are selected in the Layouts panel, as clicks change it: a plain click picks one sheet, Ctrl
//! toggles one, and Shift takes the run from the last one picked to the clicked one. The order is the panel's.

/// The selection after a click on `at`, and the sheet a Shift click runs from next time.
#[must_use]
pub fn after_click(
    current: &[u64],
    anchor: Option<u64>,
    order: &[u64],
    at: u64,
    ctrl: bool,
    shift: bool,
) -> (Vec<u64>, Option<u64>) {
    if shift {
        let from = anchor.and_then(|a| order.iter().position(|id| *id == a));
        let to = order.iter().position(|id| *id == at);
        if let (Some(from), Some(to)) = (from, to) {
            let (low, high) = (from.min(to), from.max(to));
            return (order[low..=high].to_vec(), anchor);
        }
    }
    if ctrl {
        let mut next = current.to_vec();
        if let Some(index) = next.iter().position(|id| *id == at) {
            next.remove(index);
        } else {
            next.push(at);
        }
        return (next, Some(at));
    }
    (vec![at], Some(at))
}

#[cfg(test)]
mod tests {
    use super::after_click;

    const ORDER: [u64; 5] = [1, 2, 3, 4, 5];

    #[test]
    fn a_plain_click_picks_one_sheet() {
        let (chosen, anchor) = after_click(&[1, 2], None, &ORDER, 3, false, false);
        assert_eq!(chosen, vec![3]);
        assert_eq!(anchor, Some(3));
    }

    #[test]
    fn ctrl_toggles_a_sheet_and_moves_the_anchor() {
        let (chosen, anchor) = after_click(&[3], Some(3), &ORDER, 5, true, false);
        assert_eq!(chosen, vec![3, 5]);
        assert_eq!(anchor, Some(5));
        let (chosen, _) = after_click(&chosen, anchor, &ORDER, 3, true, false);
        assert_eq!(chosen, vec![5]);
    }

    #[test]
    fn shift_takes_the_run_from_the_anchor_in_panel_order() {
        let (chosen, anchor) = after_click(&[5], Some(5), &ORDER, 2, false, true);
        assert_eq!(chosen, vec![2, 3, 4, 5]);
        assert_eq!(anchor, Some(5));
    }

    #[test]
    fn shift_with_no_anchor_picks_only_the_clicked_sheet() {
        let (chosen, anchor) = after_click(&[], None, &ORDER, 4, false, true);
        assert_eq!(chosen, vec![4]);
        assert_eq!(anchor, Some(4));
    }
}
