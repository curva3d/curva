use super::*;

#[test]
fn an_object_gives_the_same_id_every_time_and_a_copy_another() {
    let mut first = Ids::default();
    let mut second = Ids::default();
    assert_eq!(first.of_object(Some(7)), second.of_object(Some(7)));
    assert_ne!(first.of_object(Some(7)), first.of_object(Some(8)));
}

#[test]
fn an_object_id_never_meets_a_counter_id() {
    let mut counter = Ids::default();
    let mut by_object = Ids::default();
    let counted: Vec<String> = (0..64).map(|_| counter.next()).collect();
    for id in 0..64 {
        assert!(!counted.contains(&by_object.of_object(Some(id))));
    }
}

#[test]
fn without_an_object_the_counter_gives_the_id() {
    let mut counter = Ids::default();
    let mut other = Ids::default();
    assert_eq!(counter.of_object(None), other.next());
}
