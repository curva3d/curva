//! Helpers several commands in this tab share.

use curva_document::Document;
use curva_document::Shape;

pub(crate) fn instances_among(doc: &Document, ids: &[u64]) -> Vec<u64> {
    let ids_set = curva_document::id_set(ids);
    doc.state()
        .objects
        .iter()
        .filter(|o| ids_set.contains(&o.id) && matches!(o.shape, Shape::Instance(_)))
        .map(|o| o.id)
        .collect()
}
