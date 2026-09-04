use serde::{Deserialize, Serialize};

use crate::{
    RecordId,
    ai::{AgentId, ConversationId, PairingId, ProviderProfileId},
    graph::GraphId,
};

/// Which specific instance within a [`super::Domain`] an op applies to --
/// `design/file/FileFormat.md`'s `TargetId`. `Variables`/`Properties` are singletons (one
/// file-wide pool/bag each, not one per something); `File` is `domain: Meta` bookkeeping only
/// (Index/footer).
///
/// `Graph(GraphId)` uses `snd_file`'s own existing [`crate::graph::GraphId`] alias rather than a
/// type from `snd_graph` -- per `design/graph/Value.md`'s deferred `GraphRef` note, `snd_file`
/// can't depend on `snd_graph` yet without a cycle (`snd_graph` currently depends on `snd_file`),
/// so this moves once that dependency direction is untangled (Roadmap step 3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TargetId {
    Graph(GraphId),
    Theme(RecordId),
    Profile(RecordId),
    Execution(RecordId),
    Variables,
    Properties,
    LinkedFiles,
    AiAgent(AgentId),
    AiProvider(ProviderProfileId),
    AiConversation(ConversationId),
    AiPairing(PairingId),
    AiAudit,
    File,
}
