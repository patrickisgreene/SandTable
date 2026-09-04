use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use crate::SANDTABLE_API_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub id:                    SmolStr,
    pub name:                  SmolStr,
    pub version:               u32,
    pub sandtable_api_version: u32,
    pub backend:               BackendManifest,
    #[serde(default)]
    pub node_types:            Vec<NodeTypeManifest>,
    #[serde(default)]
    pub graph_type:            Option<GraphTypeManifest>,
    /// Optional persistent AI provider declaration. Provider extensions are CLI-only because
    /// the Wasm sandbox intentionally has no network host calls.
    #[serde(default)]
    pub ai_provider:           Option<AiProviderManifest>,
    #[serde(default)]
    pub tools:                 Vec<ToolManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolManifest {
    pub id:                    SmolStr,
    pub label:                 SmolStr,
    pub icon:                  SmolStr,
    #[serde(default)]
    pub supported_graph_types: SupportedGraphTypesManifest,
    #[serde(default)]
    pub options:               Vec<ToolOptionManifest>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub enum SupportedGraphTypesManifest {
    #[default]
    Any,
    Only(Vec<SmolStr>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ToolOptionManifest {
    Checkbox {
        id:      SmolStr,
        label:   SmolStr,
        default: bool,
    },
    Select {
        id:      SmolStr,
        label:   SmolStr,
        choices: Vec<SmolStr>,
        default: SmolStr,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderManifest {
    pub label:         SmolStr,
    #[serde(default)]
    pub configuration: Vec<AiProviderFieldManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderFieldManifest {
    pub id:       SmolStr,
    pub label:    SmolStr,
    #[serde(default)]
    pub required: bool,
    /// Secrets are supplied to the child only during session initialization and never persisted
    /// in the manifest or workspace.
    #[serde(default)]
    pub secret:   bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BackendManifest {
    Cli { path: PathBuf },
    Wasm { path: PathBuf },
}
impl BackendManifest {
    pub fn path(&self) -> &Path {
        match self {
            Self::Cli { path } | Self::Wasm { path } => path,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeTypeManifest {
    pub id:         SmolStr,
    pub graph_type: SmolStr,
    pub label:      SmolStr,
    pub category:   SmolStr,
    pub version:    u32,
    #[serde(default)]
    pub ports:      Vec<PortManifest>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortManifest {
    pub name:      SmolStr,
    pub ty:        SmolStr,
    pub direction: PortDirectionManifest,
    #[serde(default)]
    pub array:     bool,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PortDirectionManifest {
    Input,
    Output,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphTypeManifest {
    pub id:          SmolStr,
    pub execution:   GraphExecutionManifest,
    #[serde(default)]
    pub types:       Vec<TypeManifest>,
    #[serde(default)]
    pub categories:  Vec<CategoryManifest>,
    #[serde(default)]
    pub conversions: Vec<ConversionManifest>,
    #[serde(default)]
    pub node_types:  Vec<NodeTypeManifest>,
    #[serde(default)]
    pub panel:       Option<PanelManifest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphExecutionManifest {
    Compile,
    Execute,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelManifest {
    pub title:  SmolStr,
    #[serde(default)]
    pub region: PanelRegionManifest,
    pub layout: PanelLayout,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelRegionManifest {
    Left,
    Bottom,
    #[default]
    Floating,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PanelLayout {
    Row(Vec<PanelItem>),
    Column(Vec<PanelItem>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PanelItem {
    Layout(PanelLayout),
    Widget(PanelWidget),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PanelWidget {
    Label {
        id:   SmolStr,
        text: SmolStr,
        #[serde(default)]
        bind: Option<SmolStr>,
    },
    TexturePreview {
        id:   SmolStr,
        bind: SmolStr,
    },
    StatusIndicator {
        id:   SmolStr,
        bind: SmolStr,
    },
    Button {
        id:   SmolStr,
        text: SmolStr,
    },
    TextField {
        id:    SmolStr,
        label: SmolStr,
        #[serde(default)]
        value: SmolStr,
    },
    NumberField {
        id:    SmolStr,
        label: SmolStr,
        #[serde(default)]
        value: f64,
    },
}

impl PanelWidget {
    pub fn id(&self) -> &str {
        match self {
            Self::Label { id, .. }
            | Self::TexturePreview { id, .. }
            | Self::StatusIndicator { id, .. }
            | Self::Button { id, .. }
            | Self::TextField { id, .. }
            | Self::NumberField { id, .. } => id,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeManifest {
    pub name:    SmolStr,
    pub value:   SmolStr,
    #[serde(default)]
    pub literal: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryManifest {
    pub name:    SmolStr,
    #[serde(default)]
    pub members: Vec<SmolStr>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionManifest {
    pub from:   SmolStr,
    pub to:     SmolStr,
    pub result: ConversionKind,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ConversionKind {
    Cast,
    Risky,
    WithNode,
}

#[derive(Debug, derive_more::Display)]
pub enum ManifestError {
    #[display("failed to read extension manifest '{}': {source}", path.display())]
    Read {
        path:   PathBuf,
        source: std::io::Error,
    },
    #[display("failed to parse extension manifest '{}': {source}", path.display())]
    Parse {
        path:   PathBuf,
        source: ron::error::SpannedError,
    },
    #[display(
        "extension requires SandTable API {found}, but this host supports exactly {expected}"
    )]
    ApiVersion { expected: u32, found: u32 },
    #[display("invalid extension manifest: {_0}")]
    Invalid(String),
}

impl std::error::Error for ManifestError {}

impl ExtensionManifest {
    pub fn load(extension_dir: &Path) -> Result<Self, ManifestError> {
        let path = extension_dir.join("manifest.ron");
        let bytes = fs::read(&path).map_err(|source| ManifestError::Read {
            path: path.clone(),
            source,
        })?;
        let manifest: Self =
            ron::de::from_bytes(&bytes).map_err(|source| ManifestError::Parse {
                path: path.clone(),
                source,
            })?;
        manifest.validate(extension_dir)?;
        Ok(manifest)
    }

    pub fn validate(&self, extension_dir: &Path) -> Result<(), ManifestError> {
        validate_id(&self.id, "extension id")?;
        if self.name.is_empty() {
            return Err(invalid("extension name cannot be empty"));
        }
        if self.version == 0 {
            return Err(invalid("extension version cannot be 0"));
        }
        if self.sandtable_api_version != SANDTABLE_API_VERSION {
            return Err(ManifestError::ApiVersion {
                expected: SANDTABLE_API_VERSION,
                found:    self.sandtable_api_version,
            });
        }
        if self.ai_provider.is_some() && !matches!(&self.backend, BackendManifest::Cli { .. }) {
            return Err(invalid("AI provider extensions must use the Cli backend"));
        }
        validate_relative_path(self.backend.path())?;
        let root = extension_dir
            .canonicalize()
            .map_err(|source| ManifestError::Read {
                path: extension_dir.into(),
                source,
            })?;
        let backend_path = extension_dir.join(self.backend.path());
        let backend = backend_path
            .canonicalize()
            .map_err(|source| ManifestError::Read {
                path: backend_path,
                source,
            })?;
        if !backend.starts_with(&root) {
            return Err(invalid("backend path escapes its extension directory"));
        }
        validate_nodes(&self.node_types)?;
        if let Some(graph) = &self.graph_type {
            validate_graph_type(graph)?;
            let mut all_nodes = self
                .node_types
                .iter()
                .map(|node| node.id.as_str())
                .collect::<HashSet<_>>();
            for node in &graph.node_types {
                if !all_nodes.insert(node.id.as_str()) {
                    return Err(invalid(format!("duplicate node type '{}'", node.id)));
                }
            }
        }
        let mut tool_ids = HashSet::new();
        for tool in &self.tools {
            validate_id(&tool.id, "tool id")?;
            if tool.label.is_empty() || !tool_ids.insert(tool.id.as_str()) {
                return Err(invalid(format!("invalid or duplicate tool '{}'", tool.id)));
            }
            let mut option_ids = HashSet::new();
            for option in &tool.options {
                let (id, valid) = match option {
                    ToolOptionManifest::Checkbox { id, .. } => (id, true),
                    ToolOptionManifest::Select {
                        id,
                        choices,
                        default,
                        ..
                    } => (id, !choices.is_empty() && choices.contains(default)),
                };
                validate_id(id, "tool option id")?;
                if !valid || !option_ids.insert(id.as_str()) {
                    return Err(invalid(format!("invalid or duplicate option '{id}'")));
                }
            }
        }
        Ok(())
    }
}
fn validate_nodes(nodes: &[NodeTypeManifest]) -> Result<(), ManifestError> {
    let mut ids = HashSet::new();
    for node in nodes {
        validate_id(&node.id, "node type id")?;
        validate_id(&node.graph_type, "graph type id")?;
        if !ids.insert(node.id.as_str()) {
            return Err(invalid(format!("duplicate node type '{}'", node.id)));
        }
        if node.version == 0 {
            return Err(invalid(format!("node '{}' has version 0", node.id)));
        }
        if node.label.is_empty() || node.category.is_empty() {
            return Err(invalid(format!(
                "node '{}' must have a non-empty label and category",
                node.id
            )));
        }
        let mut ports = HashSet::new();
        for port in &node.ports {
            validate_id(&port.name, "port name")?;
            if port.ty.is_empty() {
                return Err(invalid(format!(
                    "port '{}.{}' has an empty type",
                    node.id, port.name
                )));
            }
            if !ports.insert(port.name.as_str()) {
                return Err(invalid(format!(
                    "duplicate port '{}.{}'",
                    node.id, port.name
                )));
            }
        }
    }
    Ok(())
}
fn validate_graph_type(graph: &GraphTypeManifest) -> Result<(), ManifestError> {
    validate_id(&graph.id, "graph type id")?;
    for ty in &graph.types {
        validate_id(&ty.name, "declared type name")?;
        if ty.value.is_empty() {
            return Err(invalid(format!(
                "declared type '{}' has an empty reflected value type",
                ty.name
            )));
        }
    }
    let types = graph
        .types
        .iter()
        .map(|ty| ty.name.as_str())
        .collect::<HashSet<_>>();
    if types.len() != graph.types.len() {
        return Err(invalid("duplicate declared graph type"));
    }
    let mut categories = HashSet::new();
    for category in &graph.categories {
        if category.name.is_empty() || !categories.insert(category.name.as_str()) {
            return Err(invalid(format!(
                "invalid or duplicate category '{}'",
                category.name
            )));
        }
        for member in &category.members {
            if !types.contains(member.as_str()) {
                return Err(invalid(format!(
                    "category '{}' references unknown type '{member}'",
                    category.name
                )));
            }
        }
    }
    let mut conversions = HashSet::new();
    for conversion in &graph.conversions {
        if !types.contains(conversion.from.as_str()) || !types.contains(conversion.to.as_str()) {
            return Err(invalid(format!(
                "conversion '{} -> {}' references an unknown type",
                conversion.from, conversion.to
            )));
        }
        if !conversions.insert((conversion.from.as_str(), conversion.to.as_str())) {
            return Err(invalid(format!(
                "duplicate conversion '{} -> {}'",
                conversion.from, conversion.to
            )));
        }
    }
    validate_nodes(&graph.node_types)?;
    for node in &graph.node_types {
        for port in &node.ports {
            if !types.contains(port.ty.as_str()) {
                return Err(invalid(format!(
                    "port '{}.{}' references unknown type '{}'",
                    node.id, port.name, port.ty
                )));
            }
        }
    }
    if let Some(node) = graph
        .node_types
        .iter()
        .find(|node| node.graph_type != graph.id)
    {
        return Err(invalid(format!(
            "node '{}' is scoped to graph type '{}' but is nested under '{}'",
            node.id, node.graph_type, graph.id
        )));
    }
    if let Some(panel) = &graph.panel {
        validate_panel(panel)?;
    }
    Ok(())
}

fn validate_panel(panel: &PanelManifest) -> Result<(), ManifestError> {
    if panel.title.is_empty() {
        return Err(invalid("panel title cannot be empty"));
    }
    let mut ids = HashSet::new();
    validate_panel_layout(&panel.layout, &mut ids)
}

fn validate_panel_layout<'a>(
    layout: &'a PanelLayout,
    ids: &mut HashSet<&'a str>,
) -> Result<(), ManifestError> {
    let items = match layout {
        PanelLayout::Row(items) | PanelLayout::Column(items) => items,
    };
    for item in items {
        match item {
            PanelItem::Layout(layout) => validate_panel_layout(layout, ids)?,
            PanelItem::Widget(widget) => {
                validate_id(widget.id(), "panel widget id")?;
                if !ids.insert(widget.id()) {
                    return Err(invalid(format!(
                        "duplicate panel widget id '{}'",
                        widget.id()
                    )));
                }
                let binding = match widget {
                    PanelWidget::Label { bind, .. } => bind.as_deref(),
                    PanelWidget::TexturePreview { bind, .. }
                    | PanelWidget::StatusIndicator { bind, .. } => Some(bind.as_str()),
                    _ => None,
                };
                if let Some(binding) = binding {
                    validate_binding(binding)?;
                }
            },
        }
    }
    Ok(())
}

fn validate_binding(binding: &str) -> Result<(), ManifestError> {
    let Some((scope, key)) = binding.split_once('.') else {
        return Err(invalid(format!(
            "panel binding '{binding}' must be 'output.<name>', 'status.<name>', or 'response.<name>'"
        )));
    };
    if !matches!(scope, "output" | "status" | "response") {
        return Err(invalid(format!("unknown panel binding scope '{scope}'")));
    }
    validate_id(key, "panel binding key")
}
fn validate_id(value: &str, kind: &str) -> Result<(), ManifestError> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        Err(invalid(format!(
            "{kind} '{value}' must use only ASCII letters, digits, '-' or '_'"
        )))
    } else {
        Ok(())
    }
}
fn validate_relative_path(path: &Path) -> Result<(), ManifestError> {
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        Err(invalid(format!(
            "backend path '{}' must be a contained relative path",
            path.display()
        )))
    } else {
        Ok(())
    }
}
fn invalid(message: impl Into<String>) -> ManifestError { ManifestError::Invalid(message.into()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_paths_must_be_contained_and_relative() {
        assert!(validate_relative_path(Path::new("bin/extension")).is_ok());
        assert!(validate_relative_path(Path::new("../extension")).is_err());
        assert!(validate_relative_path(Path::new("/bin/extension")).is_err());
    }

    #[test]
    fn unknown_conversion_types_are_rejected() {
        let graph = GraphTypeManifest {
            id:          "custom".into(),
            execution:   GraphExecutionManifest::Compile,
            types:       vec![TypeManifest {
                name:    "Foo".into(),
                value:   "f32".into(),
                literal: true,
            }],
            categories:  vec![],
            conversions: vec![ConversionManifest {
                from:   "Foo".into(),
                to:     "Missing".into(),
                result: ConversionKind::Cast,
            }],
            node_types:  vec![],
            panel:       None,
        };
        assert!(validate_graph_type(&graph).is_err());
    }

    #[test]
    fn panels_reject_duplicate_widget_ids() {
        let panel = PanelManifest {
            title:  "Preview".into(),
            region: PanelRegionManifest::Floating,
            layout: PanelLayout::Column(vec![
                PanelItem::Widget(PanelWidget::Label {
                    id:   "same".into(),
                    text: "One".into(),
                    bind: None,
                }),
                PanelItem::Widget(PanelWidget::Button {
                    id:   "same".into(),
                    text: "Run".into(),
                }),
            ]),
        };
        assert!(validate_panel(&panel).is_err());
    }

    #[test]
    fn floating_is_the_default_panel_region() {
        assert_eq!(
            PanelRegionManifest::default(),
            PanelRegionManifest::Floating
        );
    }

    #[test]
    fn wasm_cannot_declare_an_ai_provider() {
        let manifest = ExtensionManifest {
            id:                    "provider".into(),
            name:                  "Provider".into(),
            version:               1,
            sandtable_api_version: SANDTABLE_API_VERSION,
            backend:               BackendManifest::Wasm {
                path: "provider.wasm".into(),
            },
            node_types:            vec![],
            graph_type:            None,
            ai_provider:           Some(AiProviderManifest {
                label:         "Provider".into(),
                configuration: vec![],
            }),
            tools:                 vec![],
        };
        assert!(manifest.validate(Path::new(".")).is_err());
    }
}
