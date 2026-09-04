use derive_more::{Display, Error, From};

#[derive(Debug, Display, Error, From)]
pub enum SndAssetLoaderError {
    #[display("I/O error while loading snd asset: {_0}")]
    Io(std::io::Error),
    #[display("failed to read snd op log: {_0}")]
    OpLog(crate::oplog::OpLogError),
}
