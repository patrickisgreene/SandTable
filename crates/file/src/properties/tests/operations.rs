use pretty_assertions_sorted::assert_eq;

use super::*;

#[test]
fn merge_update_supersedes_prior_update_and_delete() {
    let mut newer = ops(vec![insert("foo", SndData::Uint(2))]);
    ops(vec![insert("foo", SndData::Uint(1)), remove("foo")])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![insert("foo", SndData::Uint(2))]));
}

#[test]
fn merge_removes_superseded_inserts() {
    let mut newer = ops(vec![remove("a")]);
    ops(vec![insert("a", SndData::Uint(1))])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![remove("a")]));
}

#[test]
fn merge_insert_supersedes_prior_insert_and_remove() {
    let mut newer = ops(vec![insert("a", SndData::Uint(2))]);
    ops(vec![insert("a", SndData::Uint(1)), remove("a")])
        .merge_into_self(&mut newer)
        .unwrap();
    assert_eq!(newer, ops(vec![insert("a", SndData::Uint(2))]));
}
