use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_app::core::VariableId;
use snd_extension::ExtensionRegistry;
use snd_file::{GraphRef, RawValue, SndContents, graph::GraphId};

use crate::{CompileArtifactCache, CompileCacheKey};

/// Determines when an entire Graph Type is evaluated.
///
/// This is independent of [`snd_graph::NodeExecutionMode`], which controls how an individual
/// node is dispatched once its graph is being evaluated.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub enum GraphExecutionKind {
    /// Produces a reusable artifact that can be referenced by other graphs.
    Compile,
    /// Runs only in response to an explicit execution request.
    Execute,
}

#[derive(Debug, derive_more::Display, derive_more::Error)]
pub enum CompileError {
    #[display("compile is pending")]
    Pending,
    #[display("no compiler is registered for Graph Type '{graph_type}'")]
    MissingCompiler { graph_type: SmolStr },
    #[display("{message}")]
    Failed { message: String },
}

pub struct CompileContext<'a> {
    pub graph_id:           GraphId,
    pub revision:           u64,
    pub file:               &'a SndContents,
    pub variables:          Option<&'a mut BTreeMap<VariableId, RawValue>>,
    pub extensions:         Option<&'a ExtensionRegistry>,
    /// Directory containing the active `.snd` file. Compile-time importers resolve every source
    /// relative to this directory and reject paths that escape it.
    pub workspace_root:     Option<&'a Path>,
    /// Compile artifacts resolved for this graph's direct `GraphRef` dependencies. Compilers use
    /// these values to substitute graph-reference literals without depending on one another.
    pub resolved_artifacts: Option<&'a BTreeMap<GraphId, RawValue>>,
}

pub trait GraphCompiler: Send + Sync + 'static {
    /// Increment when compiler behavior changes in a cache-incompatible way.
    fn version(&self) -> u32;
    /// Deterministic hash of reachable external inputs used before cache lookup. Compilers that
    /// do not read external data retain the graph-revision-only cache behavior.
    fn dependency_fingerprint(&self, _context: &CompileContext<'_>) -> Result<u64, CompileError> {
        Ok(0)
    }
    /// Compile-kind graphs referenced by the reachable portion of this graph.
    fn dependencies(&self, _context: &CompileContext<'_>) -> Result<Vec<GraphRef>, CompileError> {
        Ok(Vec::new())
    }
    fn cacheable(&self, _context: &CompileContext<'_>) -> Result<bool, CompileError> { Ok(true) }
    fn compile(&self, context: &mut CompileContext<'_>) -> Result<RawValue, CompileError>;
}

struct Registration {
    kind:     GraphExecutionKind,
    compiler: Option<Box<dyn GraphCompiler>>,
}

#[derive(Resource, Default)]
pub struct GraphExecutionRegistry(HashMap<SmolStr, Registration>);

impl GraphExecutionRegistry {
    pub fn register(&mut self, graph_type: impl Into<SmolStr>, kind: GraphExecutionKind) {
        let graph_type = graph_type.into();
        let compiler = self.0.remove(&graph_type).and_then(|entry| entry.compiler);
        self.0.insert(graph_type, Registration { kind, compiler });
    }

    pub fn register_compiler<C: GraphCompiler>(
        &mut self,
        graph_type: impl Into<SmolStr>,
        compiler: C,
    ) {
        self.0.insert(
            graph_type.into(),
            Registration {
                kind:     GraphExecutionKind::Compile,
                compiler: Some(Box::new(compiler)),
            },
        );
    }

    pub fn kind(&self, graph_type: &str) -> Option<GraphExecutionKind> {
        self.0.get(graph_type).map(|entry| entry.kind)
    }

    pub fn compile(
        &self,
        graph_type: &str,
        context: &mut CompileContext<'_>,
        cache: &mut CompileArtifactCache,
    ) -> Result<RawValue, CompileError> {
        self.compile_inner(graph_type, context, cache, &mut Vec::new())
    }

    fn compile_inner(
        &self,
        graph_type: &str,
        context: &mut CompileContext<'_>,
        cache: &mut CompileArtifactCache,
        stack: &mut Vec<GraphId>,
    ) -> Result<RawValue, CompileError> {
        if stack.contains(&context.graph_id) {
            return Err(CompileError::Failed {
                message: format!("compile dependency cycle includes {}", context.graph_id),
            });
        }
        stack.push(context.graph_id);
        let result = (|| {
            let registration =
                self.0
                    .get(graph_type)
                    .ok_or_else(|| CompileError::MissingCompiler {
                        graph_type: graph_type.into(),
                    })?;
            let compiler =
                registration
                    .compiler
                    .as_ref()
                    .ok_or_else(|| CompileError::MissingCompiler {
                        graph_type: graph_type.into(),
                    })?;
            let dependencies = compiler.dependencies(context)?;
            let mut resolved_artifacts = BTreeMap::new();
            for reference in dependencies {
                context
                    .file
                    .graph
                    .current_revision_id(reference.0)
                    .map_err(|_| CompileError::Failed {
                        message: format!("referenced graph {} does not exist", reference.0),
                    })?;
                let dependency_type = snd_file::graph::graph_type(&context.file.graph, reference.0);
                let mut dependency_context = CompileContext {
                    graph_id:           reference.0,
                    revision:           context.file.graph.checksum(),
                    file:               context.file,
                    variables:          context.variables.as_deref_mut(),
                    extensions:         context.extensions,
                    workspace_root:     context.workspace_root,
                    resolved_artifacts: None,
                };
                let artifact =
                    self.compile_inner(dependency_type, &mut dependency_context, cache, stack)?;
                resolved_artifacts.insert(reference.0, artifact);
            }
            let mut effective_context = CompileContext {
                graph_id:           context.graph_id,
                revision:           context.revision,
                file:               context.file,
                variables:          context.variables.as_deref_mut(),
                extensions:         context.extensions,
                workspace_root:     context.workspace_root,
                resolved_artifacts: Some(&resolved_artifacts),
            };
            let key = CompileCacheKey {
                graph_id:               effective_context.graph_id,
                revision:               effective_context.revision,
                graph_type:             graph_type.into(),
                compiler_version:       compiler.version(),
                dependency_fingerprint: compiler.dependency_fingerprint(&effective_context)?,
            };
            let cacheable = compiler.cacheable(&effective_context)?;
            if cacheable && let Some(value) = cache.get(&key) {
                return Ok(value);
            }
            let value = compiler.compile(&mut effective_context)?;
            if cacheable {
                cache.insert(key, value.clone());
            }
            Ok(value)
        })();
        stack.pop();
        result
    }
}

pub trait RegisterGraphExecutionExt {
    fn register_graph_execution(
        &mut self,
        graph_type: impl Into<SmolStr>,
        kind: GraphExecutionKind,
    ) -> &mut Self;
    fn register_graph_compiler<C: GraphCompiler>(
        &mut self,
        graph_type: impl Into<SmolStr>,
        compiler: C,
    ) -> &mut Self;
}

impl RegisterGraphExecutionExt for App {
    fn register_graph_execution(
        &mut self,
        graph_type: impl Into<SmolStr>,
        kind: GraphExecutionKind,
    ) -> &mut Self {
        self.init_resource::<GraphExecutionRegistry>();
        self.world_mut()
            .resource_mut::<GraphExecutionRegistry>()
            .register(graph_type, kind);
        self
    }

    fn register_graph_compiler<C: GraphCompiler>(
        &mut self,
        graph_type: impl Into<SmolStr>,
        compiler: C,
    ) -> &mut Self {
        self.init_resource::<GraphExecutionRegistry>();
        self.world_mut()
            .resource_mut::<GraphExecutionRegistry>()
            .register_compiler(graph_type, compiler);
        self
    }
}
