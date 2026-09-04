use xxhash_rust::xxh3::xxh3_64;

/// Fixed trailing footer length: magic (4B) + index-line byte offset (8B) + checksum of that
/// offset (4B) + reserved padding (8B) -- `design/file/FileFormat.md`'s file layout.
pub const FOOTER_LEN: usize = 24;
const MAGIC: &[u8; 4] = b"SNDX";

/// The last 24 bytes of a `.snd` file -- points at the current Index line so a reader can find it
/// in O(1) instead of a full backward scan. Not itself RON; the only non-RON-line content in the
/// file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Footer {
    pub index_offset: u64,
}

impl Footer {
    pub fn encode(&self) -> [u8; FOOTER_LEN] {
        let mut buf = [0u8; FOOTER_LEN];
        buf[0..4].copy_from_slice(MAGIC);
        buf[4..12].copy_from_slice(&self.index_offset.to_le_bytes());
        let csum = (xxh3_64(&self.index_offset.to_le_bytes()) as u32).to_le_bytes();
        buf[12..16].copy_from_slice(&csum);
        // buf[16..24]: reserved padding, left zeroed.
        buf
    }

    /// `None` for anything that doesn't check out (wrong length, bad magic, checksum mismatch) --
    /// per FileFormat.md, the index is always an optional optimization, never a correctness
    /// requirement, so callers fall back to a full linear scan rather than treating this as fatal.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != FOOTER_LEN || &bytes[0..4] != MAGIC {
            return None;
        }
        let offset = u64::from_le_bytes(bytes[4..12].try_into().ok()?);
        let stored_csum = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        let expected_csum = xxh3_64(&offset.to_le_bytes()) as u32;
        (stored_csum == expected_csum).then_some(Self {
            index_offset: offset,
        })
    }
}
