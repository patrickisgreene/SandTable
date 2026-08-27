use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::SndData;

#[test]
fn empty_operations_is_a_noop() {
    let mut state = PropertiesState::default();
    state.apply(&empty_ops()).unwrap();
    assert_eq!(state, PropertiesState::default());
}

#[test]
fn entries_are_inserted_and_removed() {
    let mut state = PropertiesState::default();

    state
        .apply(&ops(vec![insert("a", SndData::Uint(1))]))
        .unwrap();
    assert_eq!(state.entries.get("a"), Some(&SndData::Uint(1)));

    state
        .apply(&ops(vec![insert("a", SndData::Uint(2))]))
        .unwrap();
    assert_eq!(state.entries.get("a"), Some(&SndData::Uint(2)));

    state.apply(&ops(vec![remove("a")])).unwrap();
    assert!(!state.entries.contains_key("a"));
}

#[test]
fn as_operations_reconstructs_the_state() {
    let mut state = PropertiesState::default();
    state
        .apply(&ops(vec![
            insert("a", SndData::Uint(1)),
            insert("color", SndData::String("red".to_string())),
        ]))
        .unwrap();

    let mut reconstructed = PropertiesState::default();
    reconstructed.apply(&state.as_operations()).unwrap();
    assert_eq!(reconstructed, state);
}
