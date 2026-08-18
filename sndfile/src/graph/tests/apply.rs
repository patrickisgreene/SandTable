use pretty_assertions_sorted::assert_eq;

use super::*;
use crate::SndData;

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
    let red = SndData::String("red".to_string());
    let blue = SndData::String("blue".to_string());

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
fn operations_apply_in_order() {
    let a = node_id();
    let mut state = GraphState::default();
    state
        .apply(&ops(vec![
            add_node(a, 1),
            update_attr("x", SndData::Uint(1)),
            add_node(a, 2),
        ]))
        .unwrap();
    assert_eq!(state.nodes.get(&a), Some(&2));
    assert_eq!(state.attributes.get("x"), Some(&SndData::Uint(1)));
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
