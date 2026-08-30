# Links

Describes the linking mechanism that connects ports **within a single graph**. Confirmed fully generic — one link/connection shape works for every Graph Type; only the `ConversionResult` that determines a link's "quality" comes from that Graph Type's own negotiation table (`design/graph/Types.md`).

## Two representations (carried over from today)

### Persisted

```rust
struct Connection {
    from_port: PortRef,
    to_port: PortRef,
    quality: ConnectionQuality, // Solid | Lossy | Failable — mirrors the negotiated ConversionResult
}
```

Stored per-graph as `Vec<(GraphNodeId, GraphNodeId, Connection)>` inside that graph's CRDT state (today's `GraphState<N, L>.links`) — unchanged in shape from the current implementation, just no longer coupled to a single flat `Type`/`ConversionResult` since those are now Graph-Type-specific. A link whose negotiation result is `WithNode` (best resolved through an intermediate conversion node) is still filtered out before it can be created as a direct connection — same rule as today.

### Live / in-editor

Not serialized — recomputed each frame from live port-anchor UI state, same as today's `Link { from: Entity, to: Entity, curve }` plus `LinkDragState` (idle / dragging, with a live `candidate` + `candidate_result: Option<ConversionResult>` while the user drags a new connection). Since this lives in `snd_editor` and only depends on the generic `PortType`/negotiation mechanism from `snd_graph`, it works unchanged for any Graph Type's node UI without each Graph Type needing to build its own link-rendering code.

## Validation

Unchanged from today: link endpoints are validated both at CRDT-apply time (missing node/port ids rejected when an operation is applied) and at revision-batch time (`GraphDatabase::validate_ops`-equivalent). This is generic — it only checks that referenced ports/nodes exist and that the two ports' types negotiate to something better than `None`, using whichever Graph Type's rules apply to that graph.

## What a Link is *not*: cross-Graph-Type references

A link only ever connects two ports inside the **same graph** (and therefore the same Graph Type). Referencing another graph's output — e.g. a System graph's "Material" node wanting a compiled Shader graph's result — is deliberately **not** modeled as a link, even though it crosses two ports conceptually. Per `design/graph/Value.md`, that case is a `Value::GraphRef(GraphId)` held as a port's literal value, resolved to the referenced graph's compiled artifact at compile/execution time. No edge is drawn between the two graphs, and no `Connection` struct is created for it. This document's link/connection mechanism is scoped strictly to within-graph edges; see `Value.md` for the cross-graph case.

## Open questions (not yet decided)

- ~~Whether the live/in-editor link visuals need Graph-Type-specific customization~~ — **resolved, no**: link visuals (`LinkCurve`, drag-candidate highlighting) stay fully shared across every Graph Type, no per-Graph-Type styling. The rest of the answer to this question reaffirms behavior this document already specifies rather than adding anything new: type-checked linking — a drag can't complete into a connection unless the two ports' types negotiate to better than `ConversionResult::None` — is already what "Validation" above and the generic `PortType`/negotiation mechanism (`design/graph/Types.md`) describe; this isn't a new requirement.
