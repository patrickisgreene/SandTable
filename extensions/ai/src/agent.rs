use std::{
    collections::BTreeMap,
    sync::{Mutex, mpsc},
};

use bevy::prelude::*;
use chrono::Utc;
use snd_app::core::{WorkspaceDirty, WorkspaceHandle};
use snd_file::{
    SndContents,
    ai::{AgentId, ConversationMessage, ConversationRole, SessionId},
};

use crate::{
    OllamaProvider, ProviderDelta, ProviderError, ProviderMessage, ProviderTurn, ToolRegistry,
};

#[derive(Message, Debug, Clone, Event)]
pub struct PromptAgent {
    pub agent:  AgentId,
    pub prompt: String,
}

#[derive(Message, Debug, Clone, Event)]
pub struct CancelAgentTurn {
    pub agent: AgentId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnStatus {
    Streaming,
    WaitingForApproval,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct LiveTurn {
    pub session: SessionId,
    pub status:  TurnStatus,
    pub text:    String,
    pub error:   Option<String>,
}

#[derive(Resource, Default)]
pub struct AgentSessions {
    pub turns: BTreeMap<AgentId, LiveTurn>,
}

enum RuntimeMessage {
    Delta {
        agent: AgentId,
        delta: ProviderDelta,
    },
    Failed {
        agent: AgentId,
        error: String,
    },
}

#[derive(Resource)]
struct AgentRuntime {
    runtime:  tokio::runtime::Runtime,
    sender:   mpsc::Sender<RuntimeMessage>,
    receiver: Mutex<mpsc::Receiver<RuntimeMessage>>,
}

impl Default for AgentRuntime {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            runtime: tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .thread_name("sandtable-ai")
                .build()
                .expect("AI runtime"),
            sender,
            receiver: Mutex::new(receiver),
        }
    }
}

pub struct AgentPlugin;

impl Plugin for AgentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AgentRuntime>()
            .init_resource::<AgentSessions>()
            .insert_resource(ToolRegistry::built_in())
            .add_message::<PromptAgent>()
            .add_message::<CancelAgentTurn>()
            .add_systems(
                Update,
                (start_prompts, cancel_turns, receive_provider_output),
            );
    }
}

fn start_prompts(
    mut prompts: MessageReader<PromptAgent>,
    runtime: Res<AgentRuntime>,
    tools: Res<ToolRegistry>,
    handle: Option<Res<WorkspaceHandle>>,
    files: Res<Assets<SndContents>>,
    mut sessions: ResMut<AgentSessions>,
) {
    let Some(handle) = handle else {
        return;
    };
    let Some(contents) = files.get(&handle.0) else {
        return;
    };
    for prompt in prompts.read() {
        let Some(agent) = contents.ai.agents.get(&prompt.agent).cloned() else {
            continue;
        };
        let Some(provider) = contents.ai.providers.get(&agent.provider).cloned() else {
            continue;
        };
        if sessions.turns.get(&agent.id).is_some_and(|turn| {
            matches!(
                turn.status,
                TurnStatus::Streaming | TurnStatus::WaitingForApproval
            )
        }) {
            continue;
        }
        let endpoint = provider
            .endpoint
            .as_deref()
            .unwrap_or("http://127.0.0.1:11434");
        let Ok(ollama) = OllamaProvider::new(endpoint) else {
            continue;
        };
        let messages = contents
            .ai
            .conversations
            .get(&agent.conversation)
            .map(|conversation| {
                conversation
                    .messages
                    .iter()
                    .map(|message| ProviderMessage {
                        role:      match message.role {
                            ConversationRole::User => "user",
                            ConversationRole::Assistant => "assistant",
                            ConversationRole::Tool => "tool",
                        }
                        .into(),
                        content:   message.content.clone(),
                        tool_name: message.tool_name.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut messages: Vec<ProviderMessage> = messages;
        messages.push(ProviderMessage {
            role:      "user".into(),
            content:   prompt.prompt.clone(),
            tool_name: None,
        });
        sessions.turns.insert(
            agent.id,
            LiveTurn {
                session: SessionId::new(),
                status:  TurnStatus::Streaming,
                text:    String::new(),
                error:   None,
            },
        );
        let turn = ProviderTurn {
            model: agent.model,
            messages,
            tools: tools.provider_tools(),
        };
        let output = runtime.sender.clone();
        let agent_id = agent.id;
        runtime.runtime.spawn(async move {
            let (tx, mut rx) =
                tokio::sync::mpsc::channel::<Result<ProviderDelta, ProviderError>>(32);
            let error_output = output.clone();
            let relay = tokio::spawn(async move {
                while let Some(item) = rx.recv().await {
                    match item {
                        Ok(delta) => {
                            let _ = output.send(RuntimeMessage::Delta {
                                agent: agent_id,
                                delta,
                            });
                        },
                        Err(error) => {
                            let _ = output.send(RuntimeMessage::Failed {
                                agent: agent_id,
                                error: error.to_string(),
                            });
                        },
                    }
                }
            });
            if let Err(error) = ollama.run_turn(turn, tx).await {
                let _ = error_output.send(RuntimeMessage::Failed {
                    agent: agent_id,
                    error: error.to_string(),
                });
            }
            let _ = relay.await;
        });
    }
}

fn cancel_turns(mut requests: MessageReader<CancelAgentTurn>, mut sessions: ResMut<AgentSessions>) {
    for request in requests.read() {
        if let Some(turn) = sessions.turns.get_mut(&request.agent) {
            turn.status = TurnStatus::Cancelled;
        }
    }
}

fn receive_provider_output(
    runtime: Res<AgentRuntime>,
    mut sessions: ResMut<AgentSessions>,
    handle: Option<Res<WorkspaceHandle>>,
    mut files: ResMut<Assets<SndContents>>,
    mut dirty: Option<ResMut<WorkspaceDirty>>,
) {
    let Ok(receiver) = runtime.receiver.lock() else {
        return;
    };
    while let Ok(message) = receiver.try_recv() {
        match message {
            RuntimeMessage::Delta { agent, delta } => {
                let Some(turn) = sessions.turns.get_mut(&agent) else {
                    continue;
                };
                if turn.status == TurnStatus::Cancelled {
                    continue;
                }
                match delta {
                    ProviderDelta::Text(text) => turn.text.push_str(&text),
                    ProviderDelta::ToolCall { name, .. } => {
                        turn.status = TurnStatus::WaitingForApproval;
                        turn.error = Some(format!(
                            "Tool call '{name}' is waiting for dispatcher approval"
                        ));
                    },
                    ProviderDelta::Finished => {
                        turn.status = TurnStatus::Completed;
                        if let Some(handle) = &handle
                            && let Some(mut contents) = files.get_mut(&handle.0)
                            && let Some(conversation_id) = contents
                                .ai
                                .agents
                                .get(&agent)
                                .map(|profile| profile.conversation)
                            && let Some(conversation) =
                                contents.ai.conversations.get_mut(&conversation_id)
                        {
                            conversation.messages.push(ConversationMessage {
                                id:         uuid::Uuid::new_v4(),
                                role:       ConversationRole::Assistant,
                                content:    turn.text.clone(),
                                tool_name:  None,
                                created_at: Utc::now(),
                            });
                            if let Some(dirty) = &mut dirty {
                                dirty.0 = true;
                            }
                        }
                    },
                }
            },
            RuntimeMessage::Failed { agent, error } => {
                if let Some(turn) = sessions.turns.get_mut(&agent) {
                    turn.status = TurnStatus::Failed;
                    turn.error = Some(error);
                }
            },
        }
    }
}
