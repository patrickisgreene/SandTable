use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    reflect::prelude::*,
};

use crate::asset::{SndAssetLoaderError, SndContents};

/// Loads a [`SndContents`] from bytes already read (and lock-coordinated)
/// by [`SndReader`]. This loader itself does no locking; it materializes the
/// RON/zstd op log from those already lock-coordinated bytes.
#[derive(TypePath, Default)]
pub struct SndAssetLoader;

impl AssetLoader for SndAssetLoader {
    type Asset = SndContents;
    type Error = SndAssetLoaderError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        crate::oplog::read_snd_contents_from_bytes(&bytes).map_err(SndAssetLoaderError::OpLog)
    }

    fn extensions(&self) -> &[&str] { &[super::EXTENSION] }
}
