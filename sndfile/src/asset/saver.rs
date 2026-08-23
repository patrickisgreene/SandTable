use bevy::{
    asset::{
        io::file::FileAssetReader,
        saver::{AssetSaver, SavedAsset},
    },
    reflect::prelude::*,
    tasks::ConditionalSendFuture,
};

use crate::asset::{SndAssetLoaderError, SndContents};

/// Saves a [`SndContents`] by `bincode`-encoding it
/// and writing it through [`FileWriter`](crate::FileWriter), which takes
/// the same `<file>.lock` sidecar lock [`SndReader`](super::SndReader)
/// takes on the read side, rather than writing through the `writer` Bevy
/// hands `save` — that writer knows nothing about this crate's lock
/// coordination, and using it directly would let a save race a concurrent
/// locked read or write.
#[derive(Default, TypePath)]
pub struct SndAssetSaver;

impl AssetSaver for SndAssetSaver {
    type Asset = SndContents;
    type Error = SndAssetLoaderError;
    type OutputLoader = ();
    type Settings = ();

    fn save(
        &self,
        _writer: &mut bevy::asset::io::Writer,
        asset: SavedAsset<'_, '_, Self::Asset>,
        _settings: &Self::Settings,
        asset_path: bevy::asset::AssetPath<'_>,
    ) -> impl ConditionalSendFuture<
        Output = Result<<Self::OutputLoader as bevy::asset::AssetLoader>::Settings, Self::Error>,
    > {
        async move {
            let bytes = bincode_next::serde::encode_to_vec(&*asset, crate::SND_FORMAT)
                .map_err(SndAssetLoaderError::Encode)?;

            let full_path = FileAssetReader::get_base_path()
                .join(super::ASSET_ROOT)
                .join(asset_path.path());

            super::write_snd_bytes(full_path, &bytes)
        }
    }
}
