use std::{marker::PhantomData, path::Path};

use bevy::{
    asset::io::{
        AssetReader, AssetReaderError, ErasedAssetReader, PathStream, Reader, file::FileAssetReader,
    },
    log::prelude::*,
};

use crate::graph::GraphLink;

/// A custom asset reader implementation that wraps a given asset reader implementation
pub struct SndReader<T: GraphLink> {
    pub(crate) inner:    Box<dyn ErasedAssetReader>,
    pub(crate) _phantom: PhantomData<T>,
}
impl<T: GraphLink> AssetReader for SndReader<T> {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        info!("Reading {}", path.display());

        if path.extension().and_then(|ext| ext.to_str()) == Some(super::EXTENSION) {
            let full_path = FileAssetReader::get_base_path()
                .join(super::ASSET_ROOT)
                .join(path);
            let reader = super::read_snd_bytes(full_path, path)?;
            let boxed: Box<dyn Reader> = Box::new(reader);
            return Ok(boxed);
        }

        self.inner.read(path).await
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.inner.read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        self.inner.read_directory(path).await
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.inner.is_directory(path).await
    }
}
