//! Which objects a pane hides by its own layers, "In this view" (spec `sublayers.md`). A pane's
//! hidden layers are set by the view it shows or by the layer table, and they hide only in that
//! pane: the other panes draw the same objects. A hidden layer hides its sublayers too, and an
//! object on a hidden layer is hidden wherever it is added, so nothing needs to be kept in step.

use curva_document::Layer;

/// The ids of the layers a pane hides: `hidden` and every sublayer under them, sorted, each once.
#[must_use]
pub fn hidden_layer_ids(layers: &[Layer], hidden: &[u64]) -> Vec<u64> {
    let mut out: Vec<u64> = hidden.to_vec();
    loop {
        let before = out.len();
        for layer in layers {
            let under_hidden = layer.parent.is_some_and(|parent| out.contains(&parent));
            if under_hidden && !out.contains(&layer.id) {
                out.push(layer.id);
            }
        }
        if out.len() == before {
            break;
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether an object on `layer` is hidden in a pane, given the ids from [`hidden_layer_ids`].
#[must_use]
pub fn is_hidden_on(layer: u64, hidden_ids: &[u64]) -> bool {
    hidden_ids.binary_search(&layer).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{hidden_layer_ids, is_hidden_on};
    use curva_document::{Document, Layer};

    fn layers_of(doc: &Document) -> Vec<Layer> {
        doc.layers().to_vec()
    }

    #[test]
    fn a_hidden_layer_hides_its_sublayers_too() {
        let mut doc = Document::default();
        let wall = doc.add_layer("Walls".to_owned());
        let brick = doc.add_sublayer(wall, "Brick".to_owned());
        let other = doc.add_layer("Other".to_owned());
        let ids = hidden_layer_ids(&layers_of(&doc), &[wall]);
        assert!(is_hidden_on(wall, &ids));
        assert!(is_hidden_on(brick, &ids));
        assert!(!is_hidden_on(other, &ids));
    }

    #[test]
    fn a_sublayer_hidden_alone_leaves_its_parent_shown() {
        let mut doc = Document::default();
        let wall = doc.add_layer("Walls".to_owned());
        let brick = doc.add_sublayer(wall, "Brick".to_owned());
        let ids = hidden_layer_ids(&layers_of(&doc), &[brick]);
        assert!(is_hidden_on(brick, &ids));
        assert!(!is_hidden_on(wall, &ids));
    }

    #[test]
    fn nothing_hidden_hides_nothing_and_a_repeat_is_once() {
        let mut doc = Document::default();
        let wall = doc.add_layer("Walls".to_owned());
        let brick = doc.add_sublayer(wall, "Brick".to_owned());
        assert!(hidden_layer_ids(&layers_of(&doc), &[]).is_empty());
        let ids = hidden_layer_ids(&layers_of(&doc), &[wall, wall, brick]);
        assert_eq!(ids.len(), 2);
    }
}
