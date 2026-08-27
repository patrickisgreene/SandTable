use derive_more::{Display, Error, From};

#[derive(Debug, Display, Error, From)]
pub enum SndAssetLoaderError {
    #[display("I/O error while loading snd asset: {_0}")]
    Io(std::io::Error),
    #[display("failed to decode snd asset: {_0}")]
    Decode(bincode_next::error::DecodeError),
    #[display("failed to encode snd asset: {_0}")]
    #[from(skip)]
    Encode(bincode_next::error::EncodeError),
}
