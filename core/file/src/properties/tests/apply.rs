use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::RawValue;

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
        .apply(&ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     1u32.to_le_bytes().to_vec(),
            },
        )]))
        .unwrap();
    assert_eq!(
        state.entries.get("a"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );

    state
        .apply(&ops(vec![insert(
            "a",
            RawValue {
                type_path: "u32".into(),
                bytes:     2u32.to_le_bytes().to_vec(),
            },
        )]))
        .unwrap();
    assert_eq!(
        state.entries.get("a"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     2u32.to_le_bytes().to_vec(),
        })
    );

    state.apply(&ops(vec![remove("a")])).unwrap();
    assert!(!state.entries.contains_key("a"));
}

#[test]
fn as_operations_reconstructs_the_state() {
    let mut state = PropertiesState::default();
    state
        .apply(&ops(vec![
            insert(
                "a",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                },
            ),
            insert(
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"red".to_vec(),
                },
            ),
        ]))
        .unwrap();

    let mut reconstructed = PropertiesState::default();
    reconstructed.apply(&state.as_operations()).unwrap();
    assert_eq!(reconstructed, state);
}
