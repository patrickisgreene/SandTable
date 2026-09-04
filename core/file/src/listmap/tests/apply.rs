use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn empty_operations_is_a_noop() {
    let mut state = ListMapState::default();
    state.apply(&empty_ops()).unwrap();
    assert_eq!(state, ListMapState::default());
}

#[test]
fn attributes_are_updated_and_deleted() {
    let mut state = ListMapState::default();
    let red = RawValue {
        type_path: "String".into(),
        bytes:     b"red".to_vec(),
    };
    let blue = RawValue {
        type_path: "String".into(),
        bytes:     b"blue".to_vec(),
    };

    state
        .apply(&ops(vec![update_attr("color", red.clone())]))
        .unwrap();
    assert_eq!(state.attributes.get("color"), Some(&red));

    state
        .apply(&ops(vec![update_attr("color", blue.clone())]))
        .unwrap();
    assert_eq!(state.attributes.get("color"), Some(&blue));

    state.apply(&ops(vec![delete_attr("color")])).unwrap();
    assert!(!state.attributes.contains_key("color"));
}

#[test]
fn entries_are_inserted_and_removed() {
    let mut state = ListMapState::default();

    state.apply(&ops(vec![insert(1, 1, 10)])).unwrap();
    assert_eq!(
        state.entries.get(&1).map(|x| x.get(&1)).flatten(),
        Some(&10)
    );

    state.apply(&ops(vec![insert(1, 1, 20)])).unwrap();
    assert_eq!(
        state.entries.get(&1).map(|x| x.get(&1)).flatten(),
        Some(&20)
    );

    state.apply(&ops(vec![remove(1, 1)])).unwrap();
    assert!(!state.entries.contains_key(&1));
}
