use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::RawValue;

#[test]
fn empty_operations_is_a_noop() {
    let mut state = GraphState::default();
    state.apply(&empty_ops()).unwrap();
    assert_eq!(state, GraphState::default());
}

#[test]
fn add_node_then_remove_node() {
    let a = node_id();
    let mut state = GraphState::default();
    state.apply(&ops(vec![add_node(a, 42)])).unwrap();
    assert_eq!(state.nodes.get(&a), Some(&42));

    state.apply(&ops(vec![remove_node(a)])).unwrap();
    assert!(!state.nodes.contains_key(&a));
    assert!(state.nodes.is_empty());
}

#[test]
fn adding_an_existing_node_replaces_it() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![add_node(a, 1), add_node(a, 2)]))
        .unwrap();
    assert_eq!(state.nodes.get(&a), Some(&2));
}

#[test]
fn removing_a_missing_node_is_idempotent() {
    let a = node_id();
    let mut state = GraphState::default();
    state.apply(&ops(vec![remove_node(a)])).unwrap();
    assert!(state.nodes.is_empty());
}

#[test]
fn remove_node_drops_incident_links() {
    let a = node_id();
    let b = node_id();
    let mut state = GraphState::default();
    state.nodes.insert(a, 1);
    state.nodes.insert(b, 2);
    state.links = vec![(a, b, ()), (b, a, ()), (a, b, ())];

    state.apply(&ops(vec![remove_node(a)])).unwrap();
    assert!(state.links.is_empty());
}

#[test]
fn attributes_are_updated_and_deleted() {
    let mut state = GraphState::default();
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
fn node_meta_is_updated_and_deleted() {
    let a = node_id();
    let mut state = GraphState::default();
    let red = RawValue {
        type_path: "String".into(),
        bytes:     b"red".to_vec(),
    };
    let blue = RawValue {
        type_path: "String".into(),
        bytes:     b"blue".to_vec(),
    };

    state
        .apply(&ops(vec![
            update_meta(a, "color", red.clone()),
            update_meta(
                a,
                "size",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                },
            ),
        ]))
        .unwrap();
    assert_eq!(state.node_meta.get(&a).unwrap().get("color"), Some(&red));

    state
        .apply(&ops(vec![update_meta(a, "color", blue.clone())]))
        .unwrap();
    assert_eq!(state.node_meta.get(&a).unwrap().get("color"), Some(&blue));

    state.apply(&ops(vec![delete_meta(a, "color")])).unwrap();
    assert!(!state.node_meta.get(&a).unwrap().contains_key("color"));
}

#[test]
fn deleting_the_last_node_meta_key_removes_the_empty_entry() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![update_meta(
            a,
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        )]))
        .unwrap();

    state.apply(&ops(vec![delete_meta(a, "color")])).unwrap();
    assert!(!state.node_meta.contains_key(&a));
}

#[test]
fn node_meta_tracks_multiple_keys_independently() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![
            update_meta(
                a,
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"red".to_vec(),
                },
            ),
            update_meta(
                a,
                "size",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     3u32.to_le_bytes().to_vec(),
                },
            ),
        ]))
        .unwrap();

    assert_eq!(
        state.node_meta.get(&a).unwrap().get("color"),
        Some(&RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        })
    );
    assert_eq!(
        state.node_meta.get(&a).unwrap().get("size"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     3u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn deleting_node_meta_for_an_unknown_node_is_idempotent() {
    let a = node_id();
    let mut state = GraphState::default();
    state.apply(&ops(vec![delete_meta(a, "color")])).unwrap();
    assert!(state.node_meta.is_empty());
}

#[test]
fn deleting_a_missing_node_meta_key_is_idempotent() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![update_meta(
            a,
            "color",
            RawValue {
                type_path: "String".into(),
                bytes:     b"red".to_vec(),
            },
        )]))
        .unwrap();

    state.apply(&ops(vec![delete_meta(a, "size")])).unwrap();
    assert_eq!(
        state.node_meta.get(&a).unwrap().get("color"),
        Some(&RawValue {
            type_path: "String".into(),
            bytes:     b"red".to_vec(),
        })
    );
}

#[test]
fn remove_node_purges_its_metadata() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![
            add_node(a, 1),
            update_meta(
                a,
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"red".to_vec(),
                },
            ),
        ]))
        .unwrap();
    assert!(state.node_meta.contains_key(&a));

    state.apply(&ops(vec![remove_node(a)])).unwrap();
    assert!(!state.node_meta.contains_key(&a));
}

#[test]
fn remove_node_leaves_other_nodes_metadata_untouched() {
    let a = node_id();
    let b = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![
            add_node(a, 1),
            add_node(b, 2),
            update_meta(
                a,
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"red".to_vec(),
                },
            ),
            update_meta(
                b,
                "color",
                RawValue {
                    type_path: "String".into(),
                    bytes:     b"blue".to_vec(),
                },
            ),
        ]))
        .unwrap();

    state.apply(&ops(vec![remove_node(a)])).unwrap();
    assert!(!state.node_meta.contains_key(&a));
    assert_eq!(
        state.node_meta.get(&b).unwrap().get("color"),
        Some(&RawValue {
            type_path: "String".into(),
            bytes:     b"blue".to_vec(),
        })
    );
}

#[test]
fn operations_apply_in_order() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![
            add_node(a, 1),
            update_attr(
                "x",
                RawValue {
                    type_path: "u32".into(),
                    bytes:     1u32.to_le_bytes().to_vec(),
                },
            ),
            add_node(a, 2),
        ]))
        .unwrap();
    assert_eq!(state.nodes.get(&a), Some(&2));
    assert_eq!(
        state.attributes.get("x"),
        Some(&RawValue {
            type_path: "u32".into(),
            bytes:     1u32.to_le_bytes().to_vec(),
        })
    );
}

#[test]
fn apply_collects_errors_and_keeps_going() {
    let a = node_id();
    let missing = node_id();
    let mut state = GraphState::default();
    let err = state
        .apply(&ops(vec![add_node(a, 1), link(a, missing)]))
        .unwrap_err();
    assert!(!err.is_empty());
    assert!(state.nodes.contains_key(&a));
}

#[test]
fn link_two_existing_nodes_creates_a_link() {
    let a = node_id();
    let b = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![add_node(a, 1), add_node(b, 2)]))
        .unwrap();

    state.apply(&ops(vec![link(a, b)])).unwrap();
    assert_eq!(state.links, vec![(a, b, ())]);
}

#[test]
fn link_reports_the_missing_node() {
    let a = node_id();
    let missing = node_id();
    let mut state = GraphState::default();
    state.apply(&ops(vec![add_node(a, 1)])).unwrap();

    let err = state.apply(&ops(vec![link(a, missing)])).unwrap_err();
    assert_eq!(err, vec![GraphError::InvalidNodeId(missing)]);
    assert!(state.links.is_empty());
}

#[test]
fn unlink_removes_links_in_either_direction() {
    let a = node_id();
    let b = node_id();
    let mut state = GraphState::default();
    state.nodes.insert(a, 1);
    state.nodes.insert(b, 2);
    state.links = vec![(a, b, ()), (b, a, ())];

    state.apply(&ops(vec![unlink(a, b)])).unwrap();
    assert!(state.links.is_empty());
}
