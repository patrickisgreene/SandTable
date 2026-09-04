/// How a link's `GpuLink.control_a`/`control_b` (see its docs) should be interpreted by the
/// shader: as cubic bezier handles (`Bezier`), or as the two corners of a naive
/// start -> horizontal -> vertical -> horizontal -> end "subway" step path (`Subway`) -- sharp
/// corners, no awareness of other nodes it might cross through.
#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq)]
pub enum LinkCurve {
    #[default]
    Bezier = 0,
    Subway = 1,
}
