use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::{
    BackendError, BackendManifest, CliBackend, ExtensionBackend, ExtensionManifest,
    ExtensionOutputs, ExtensionRequest, ManifestError, NodeTypeManifest, WasmBackend,
};

#[derive(Clone)]
pub struct LoadedExtension {
    pub directory: PathBuf,
    pub manifest:  ExtensionManifest,
    backend:       Arc<dyn ExtensionBackend>,
}

#[derive(Resource, Default, Clone)]
pub struct ExtensionRegistry {
    extensions:  HashMap<SmolStr, LoadedExtension>,
    load_errors: Vec<String>,
}

#[derive(Debug, derive_more::Display)]
pub enum ExtensionLoadError {
    #[display("{_0}")]
    Manifest(ManifestError),
    #[display("{_0}")]
    Backend(BackendError),
    #[display("duplicate extension id '{_0}'")]
    DuplicateId(SmolStr),
    #[display("failed to enumerate extension directory '{}': {source}", path.display())]
    Directory {
        path:   PathBuf,
        source: std::io::Error,
    },
}

impl std::error::Error for ExtensionLoadError {}

impl ExtensionRegistry {
    pub fn discover(root: &Path) -> Result<Self, ExtensionLoadError> {
        fs::create_dir_all(root).map_err(|source| ExtensionLoadError::Directory {
            path: root.into(),
            source,
        })?;
        let entries = fs::read_dir(root).map_err(|source| ExtensionLoadError::Directory {
            path: root.into(),
            source,
        })?;
        let mut registry = Self::default();
        for entry in entries {
            let entry = entry.map_err(|source| ExtensionLoadError::Directory {
                path: root.into(),
                source,
            })?;
            if entry
                .file_type()
                .map_err(|source| ExtensionLoadError::Directory {
                    path: entry.path(),
                    source,
                })?
                .is_dir()
            {
                if let Err(error) = registry.load(&entry.path()) {
                    registry.load_errors.push(error.to_string());
                }
            }
        }
        Ok(registry)
    }

    pub fn load(&mut self, directory: &Path) -> Result<(), ExtensionLoadError> {
        let manifest = ExtensionManifest::load(directory).map_err(ExtensionLoadError::Manifest)?;
        if self.extensions.contains_key(&manifest.id) {
            return Err(ExtensionLoadError::DuplicateId(manifest.id));
        }
        let backend_path = directory
            .join(manifest.backend.path())
            .canonicalize()
            .map_err(|source| ExtensionLoadError::Directory {
                path: directory.join(manifest.backend.path()),
                source,
            })?;
        let backend: Arc<dyn ExtensionBackend> = match &manifest.backend {
            BackendManifest::Cli { .. } => Arc::new(CliBackend::new(backend_path)),
            BackendManifest::Wasm { .. } => {
                Arc::new(WasmBackend::new(backend_path).map_err(ExtensionLoadError::Backend)?)
            },
        };
        self.extensions.insert(
            manifest.id.clone(),
            LoadedExtension {
                directory: directory.into(),
                manifest,
                backend,
            },
        );
        Ok(())
    }

    pub fn extension(&self, id: &str) -> Option<&LoadedExtension> { self.extensions.get(id) }

    pub fn load_errors(&self) -> &[String] { &self.load_errors }

    pub fn node_type(&self, extension: &str, node_type: &str) -> Option<&NodeTypeManifest> {
        let extension = self.extensions.get(extension)?;
        extension
            .manifest
            .node_types
            .iter()
            .chain(
                extension
                    .manifest
                    .graph_type
                    .iter()
                    .flat_map(|graph| graph.node_types.iter()),
            )
            .find(|node| node.id == node_type)
    }

    pub fn invoke(&self, request: &ExtensionRequest) -> Result<ExtensionOutputs, BackendError> {
        let id = request.extension_id.as_str();
        let extension = self
            .extensions
            .get(id)
            .ok_or_else(|| BackendError::Extension(format!("extension '{id}' is not loaded")))?;
        if self.node_type(id, &request.node_type).is_none() {
            return Err(BackendError::Extension(format!(
                "extension '{id}' has no node type '{}'",
                request.node_type
            )));
        }
        extension.backend.invoke(request)
    }

    pub fn invoke_panel(
        &self,
        request: &crate::PanelEventRequest,
    ) -> Result<crate::PanelEventOutput, BackendError> {
        let id = request.extension_id.as_str();
        let extension = self
            .extensions
            .get(id)
            .ok_or_else(|| BackendError::Extension(format!("extension '{id}' is not loaded")))?;
        let graph = extension
            .manifest
            .graph_type
            .as_ref()
            .filter(|graph| graph.id == request.graph_type)
            .ok_or_else(|| {
                BackendError::Extension(format!(
                    "extension '{id}' does not define Graph Type '{}'",
                    request.graph_type
                ))
            })?;
        if graph.panel.is_none() {
            return Err(BackendError::Extension(format!(
                "Graph Type '{}' does not declare a panel",
                request.graph_type
            )));
        }
        extension.backend.invoke_panel(request)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &LoadedExtension)> {
        self.extensions
            .iter()
            .map(|(id, extension)| (id.as_str(), extension))
    }
}

pub struct ExtensionPlugin;

impl Plugin for ExtensionPlugin {
    fn build(&self, app: &mut App) {
        match ExtensionRegistry::discover(&extension_directory()) {
            Ok(registry) => {
                for error in registry.load_errors() {
                    error!("failed to load extension: {error}");
                }
                app.insert_resource(registry);
            },
            Err(error) => {
                error!("failed to load extensions: {error}");
                app.init_resource::<ExtensionRegistry>();
            },
        }
    }
}

pub fn extension_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    root.unwrap_or_else(std::env::temp_dir)
        .join("sandtable")
        .join("extensions")
}
