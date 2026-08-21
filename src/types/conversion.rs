#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub enum ConversionResult {
    None,
    Cast,
    Risky,
    WithNode,
}
