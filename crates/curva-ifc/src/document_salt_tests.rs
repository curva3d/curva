use super::*;

#[test]
fn one_object_in_two_documents_gets_two_ids() {
    assert_ne!(
        Ids::for_document("a").of_object(Some(12)),
        Ids::for_document("b").of_object(Some(12))
    );
}

#[test]
fn one_object_in_one_document_gets_one_id_every_time() {
    assert_eq!(
        Ids::for_document("a").of_object(Some(12)),
        Ids::for_document("a").of_object(Some(12))
    );
}
