use bevy::{platform::collections::HashMap, prelude::*};
use snd_file::graph::{GraphId, GraphRevisionId};

/// Which revision is currently "open" (not yet saved) for each graph -- absence of an entry means
/// the next edit to that graph should start a fresh revision via `GraphDatabase::revise`; presence
/// means it should fold into the existing one via `GraphDatabase::amend` instead (see
/// `editor::persistence::GraphWriter::revise_graph`). Cleared on a successful save
/// (`editor::persistence::attempt_save`), so the next edit after a save always starts a new
/// revision, same as the first edit after a fresh load.
#[derive(Resource, Default)]
pub struct WorkingGraphRevisions(pub HashMap<GraphId, GraphRevisionId>);
