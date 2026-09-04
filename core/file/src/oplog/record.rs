use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::xxh3_64;

use super::{AnyOp, ClientId, Domain, Index, TargetId};
use crate::ai::{ActionId, ActorId};

/// A line's payload -- one unified enum spanning every domain (see [`AnyOp`]'s own docs for why
/// `Op` isn't generic).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OpKind {
    Op(AnyOp),
    /// A target's full materialized current state, inline, as RON -- a read-performance cache
    /// only, never removing/superseding the ops it summarizes (`design/file/FileFormat.md`'s
    /// "Snapshot: a cache, not a compaction"). Kept as an opaque pre-encoded RON string here
    /// rather than a further-typed payload: the exact per-domain "materialized state" shape
    /// isn't specified in FileFormat.md itself, and each domain's existing `*State` type (e.g.
    /// `properties::PropertiesState`) is what should actually fill this in once wired up.
    Snapshot(String),
    RevisionMarker {
        label: String,
    },
    /// The stable identity associated with this file. The current v1 model
    /// shares this identity between all writers of the file.
    ClientRegistration(ClientId),
    /// `domain: Meta, target: File` only -- the file's trailing index, pointed to by the
    /// [`super::Footer`].
    Index(Index),
}

/// One line of the op log -- `design/file/FileFormat.md`'s op record shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpRecord {
    /// Monotonic, file-wide, assigned at append time -- canonical order.
    pub seq:    u64,
    /// Wall-clock, advisory only.
    pub ts:     DateTime<Utc>,
    pub author: ClientId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor:  Option<ActorId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionId>,
    pub domain: Domain,
    pub target: TargetId,
    pub kind:   OpKind,
    /// xxh3-64 of this record's own fields (see [`OpRecord::compute_checksum`] for exactly what
    /// that covers) -- verified lazily, only for lines actually read
    /// (`design/file/FileFormat.md`'s corruption detection).
    pub csum:   u64,
}

/// The 6 non-`csum` fields, serialized identically on write and re-derived identically on read,
/// so a checksum mismatch reliably catches any change to any of them. Doesn't literally hash
/// "this line's bytes minus the csum field" the way FileFormat.md's prose puts it -- splicing a
/// placeholder value back out of RON's own textual output is fragile -- it hashes a canonical
/// re-serialization of just these 6 fields instead, which is deterministic given the same
/// serializer both times and catches exactly the same tampering/corruption.
#[derive(Serialize)]
struct ChecksumPayload<'a> {
    seq:    u64,
    ts:     DateTime<Utc>,
    author: ClientId,
    #[serde(skip_serializing_if = "Option::is_none")]
    actor:  Option<ActorId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<ActionId>,
    domain: Domain,
    target: &'a TargetId,
    kind:   &'a OpKind,
}

impl OpRecord {
    pub fn compute_checksum(
        seq: u64,
        ts: DateTime<Utc>,
        author: ClientId,
        actor: Option<ActorId>,
        action: Option<ActionId>,
        domain: Domain,
        target: &TargetId,
        kind: &OpKind,
    ) -> u64 {
        let payload = ChecksumPayload {
            seq,
            ts,
            author,
            actor,
            action,
            domain,
            target,
            kind,
        };
        let bytes = ron::ser::to_string(&payload).unwrap_or_default();
        xxh3_64(bytes.as_bytes())
    }

    pub fn new(seq: u64, author: ClientId, domain: Domain, target: TargetId, kind: OpKind) -> Self {
        Self::new_attributed(seq, author, None, None, domain, target, kind)
    }

    pub fn new_attributed(
        seq: u64,
        author: ClientId,
        actor: Option<ActorId>,
        action: Option<ActionId>,
        domain: Domain,
        target: TargetId,
        kind: OpKind,
    ) -> Self {
        let ts = Utc::now();
        let csum = Self::compute_checksum(seq, ts, author, actor, action, domain, &target, &kind);
        Self {
            seq,
            ts,
            author,
            actor,
            action,
            domain,
            target,
            kind,
            csum,
        }
    }

    /// Verifies this record's `csum` against a fresh re-derivation from its own fields.
    pub fn verify(&self) -> bool {
        Self::compute_checksum(
            self.seq,
            self.ts,
            self.author,
            self.actor,
            self.action,
            self.domain,
            &self.target,
            &self.kind,
        ) == self.csum
    }
}
