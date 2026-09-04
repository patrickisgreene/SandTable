use std::{fs, io::Read, path::Path};

use super::OpLogError;

/// zstd's own magic bytes -- `design/file/Compression.md`'s "File identification": no separate
/// explicit "is this compressed" flag, the reader just sniffs the leading bytes. Plain RON text
/// starts with a human-readable RON value; a compressed file starts with these.
pub const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

pub fn is_compressed(bytes: &[u8]) -> bool { bytes.len() >= 4 && bytes[0..4] == ZSTD_MAGIC }

/// Level `0` (zstd's own default) -- no tuning has been done yet; `design/file/Compression.md`
/// leaves the exact level as an open implementation-time call.
pub fn compress(bytes: &[u8]) -> Result<Vec<u8>, OpLogError> {
    Ok(zstd::stream::encode_all(bytes, 0)?)
}

pub fn decompress(bytes: &[u8]) -> Result<Vec<u8>, OpLogError> {
    Ok(zstd::stream::decode_all(bytes)?)
}

/// Reads `path`, transparently decompressing if it's a zstd-compressed file -- every read path
/// in this module goes through this rather than a raw `fs::read`, so the RON-line-splitting logic
/// downstream never has to know or care which encoding was actually on disk. `Ok(Vec::new())` for
/// a missing file (callers already treat an empty/absent file as "nothing written yet").
pub fn read_raw(path: &Path) -> Result<Vec<u8>, OpLogError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes = fs::read(path)?;
    if is_compressed(&bytes) {
        decompress(&bytes)
    } else {
        Ok(bytes)
    }
}

/// Whether `path` is currently stored compressed -- reads just enough to check zstd's magic
/// bytes, not the whole file. `false` for a missing file (a fresh file defaults to plain RON,
/// same as [`super::Header::default`]'s implicit assumption).
pub fn is_path_compressed(path: &Path) -> Result<bool, OpLogError> {
    if !path.exists() {
        return Ok(false);
    }
    let mut file = fs::File::open(path)?;
    let mut magic = [0u8; 4];
    match file.read_exact(&mut magic) {
        Ok(()) => Ok(is_compressed(&magic)),
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(err) => Err(err.into()),
    }
}
