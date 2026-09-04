# AI Integration

Built-in AI integration for SandTable. It serves two audiences through one curated capability
surface:

1. **Development-time agents** such as Codex and Claude Code, which connect to a running app to
   inspect, drive, debug, and visually verify it.
2. **Runtime user agents**, either hosted inside SandTable through a configured model provider or
   connected as an external MCP client.

The feature is built on `design/app/Extensions.md` rather than introducing a parallel provider
plugin system. It extends the extension manifest and typed RON protocol for AI providers, while
keeping ordinary node/Graph Type extension behavior unchanged. MCP is the public live-app
interface; Bevy Remote Protocol is not exposed because its reflected ECS mutation surface is
broader than the deliberately curated AI API.

## Architecture and crate boundaries

AI orchestration lives in a new `snd_ai` crate. It owns agent/provider profiles, sessions, model
loops, the MCP server, permissions, approvals, audit coordination, provider adapters, and the AI
panel. It depends on `snd_extension` for manifest discovery and backend plumbing, and on the app,
file, graph, execution, and editor boundaries needed to implement tools. `snd_extension` remains a
generic leaf: it does not learn about agents, MCP, graphs, editor commands, or permissions.

The root `sandtable` crate adds `snd_ai::AiPlugin` after `snd_extension`, `snd_exec`, and
`snd_editor::EditorPlugins`, and before the loading/presentation plugins. This lets AI tools use
registries and editor commands that already exist, and lets the Present stage spawn the registered
AI panel.

```mermaid
graph TD
    external[External MCP clients] -->|Streamable HTTP on loopback| ai[snd_ai]
    ui[In-app agent panel] --> ai
    ai --> builtins[Built-in Ollama / Anthropic adapters]
    ai --> extension[snd_extension]
    extension --> provider[Manifest-backed CLI provider]
    ai --> editor[AppCommand / EditorCommand]
    ai --> exec[snd_exec]
    ai --> file[snd_file unified op log]
    editor --> file
```

Every mutation enters through the same `AppCommand`/`EditorCommand` and persistence paths used by
the UI. An AI tool must not write ECS state or append file operations directly. This preserves
validation, dirty-state tracking, conflict handling, revision behavior, and execution records.

## Agent and provider model

An **agent profile** is workspace-owned configuration for one user-controlled agent. It contains a
stable `AgentId`, display name, provider profile reference, model name, system prompt, limits,
permission policy, and conversation identity. Provider profiles hold non-secret connection data
such as an Ollama endpoint or Anthropic account label. Secret values are referenced by credential
ID and stored only in the operating-system credential manager; they are never written into `.snd`,
manifests, audit arguments, logs, screenshots, or MCP results.

SandTable ships compiled-in adapters for:

- **Ollama**, for local model endpoints.
- **Anthropic**, for Claude models through Anthropic's API.

Additional providers are loadable extensions. A provider manifest uses the existing extension
identity, compatibility gate, and `Cli` backend path, plus an `ai_provider` declaration describing
provider metadata and configurable non-secret fields. Provider extensions are CLI-only in v1.
The networkless Wasm sandbox receives no new HTTP host calls and cannot implement a network-backed
provider.

Unlike an ordinary CLI node invocation, which remains a fresh process per call, a provider CLI is
started once per agent session. SandTable and the child exchange newline-delimited RON frames over
stdin/stdout until the session ends. The additive protocol supports:

- session initialization with provider configuration and credential values supplied in memory;
- model turns containing conversation input and available tool schemas;
- streamed text/tool-call deltas;
- tool results;
- cancellation and orderly shutdown;
- structured provider errors.

Only protocol frames may appear on stdout; provider diagnostics use stderr. A crash, malformed
frame, timeout, or premature EOF fails the current turn and marks the provider session disconnected
without corrupting the conversation. SandTable may restart it only in response to an explicit user
resume/retry action. Provider credentials are re-resolved from the keyring for the new process.

## Sessions and autonomy

An agent acts only after an explicit user prompt or resume action. Once started, one turn may make
multiple tool calls until it completes, fails, is cancelled, or reaches an approval boundary. No
time-based triggers, document-change triggers, or unattended background goals are supported.

Multiple agents share the current materialized document. Each keeps private conversation state,
provider process, credentials, permissions, selection/view context, pending approvals, and
subscriptions. Agents are independent in v1: they cannot message, invoke, or delegate to another
agent.

Sessions are long-lived and retain identity, permissions, subscriptions, and provider context until
disconnect, explicit revocation, or app shutdown. In-app conversations persist across launches and
can resume in a later session. Clearing a conversation removes its messages and working context,
but does not remove the action audit or any document operations the agent authored.

## Curated capability surface

Development and runtime agents use the same capability definitions. Their assigned permission
policy determines which capabilities are visible and callable.

### Read capabilities

Subject to permissions and redaction, agents may query:

- workspace metadata and dirty/load state;
- graphs, nodes, ports, links, node properties, graph types, and validation failures;
- file-wide variables, themes, preference profiles, linked files, and their revision metadata;
- execution state, execution records, progress, logs, and results;
- active/viewed graph, selection, panel/view state, and other relevant editor context;
- registered Graph Types, node types, extensions, providers, and panels;
- curated diagnostics such as `AppState`/`RunningState`, load-stage progress, schedules, errors, and
  summarized ECS counts.

Development diagnostics never provide an arbitrary reflected-world query or mutation escape hatch.
Credential values are never readable. Fields or log content marked sensitive are redacted unless
the agent has the separate sensitive-data capability and the user confirms that disclosure.

### Mutation capabilities

With the corresponding permission, agents may:

- add, delete, duplicate, and edit graphs, nodes, links, literals, and node properties;
- edit variables, themes, preference profiles, linked-file references, and other authored state;
- navigate graphs and change semantic editor selection/view state;
- request graph execution, cancellation, and execution-record inspection;
- create named revision markers and request compensating revision restoration.

There are no direct AI undo or redo tools. Corrections are new forward operations. Revision restore
uses the existing filtered-replay/diff mechanism from `design/app/Revisions.md` and is always a
confirmed high-risk action.

### Development-only presentation capabilities

An authenticated development session may capture the app window or a named panel for visual
verification. Captures apply the same sensitive-data redaction rules as structured reads. The API
does not inject raw pointer, keyboard, focus, or window-manager input; app driving remains semantic
and goes through commands.

### Live subscriptions

MCP clients may subscribe to document changes, selection/view changes, execution progress and
logs, validation errors, app-state transitions, and extension/provider status. Notifications carry
stable target IDs and versions so a client can decide whether to update cached state or re-query.
Subscriptions are private to the session and are removed when it disconnects or is revoked.

## MCP endpoint

SandTable exposes stateful MCP Streamable HTTP on a loopback address. MCP messages use their native
JSON schemas; RON is not embedded in JSON-RPC. `snd_ai` converts between the MCP-facing types and
the same typed values used by the manifest-backed RON provider protocol.

### Development activation and discovery

`sandtable open [FILE] --mcp` explicitly enables development access. Without the flag, no
development MCP listener starts. Optional open-subcommand flags may override the loopback port or
supply a token; otherwise the app chooses an available port and generates a high-entropy token.

On startup, the app writes a short-lived connection descriptor containing the endpoint and token
to an access-restricted platform runtime/temp file and prints only the descriptor path. The file is
removed on orderly shutdown and includes the server process ID so clients can reject stale files.
The server binds only to loopback, validates `Origin`, and requires the bearer token on every MCP
request. Development connections receive a broad default profile, still subject to sensitive-data
redaction and mandatory high-risk approvals.

### Runtime pairing

External runtime MCP access is off by default. The user enables it from the AI panel, approves a
pairing request/code, names the client, and assigns an agent profile. Each pairing receives its own
revocable credential; there is no workspace-wide shared token. Pairing a client in one `.snd`
workspace grants it no access to another.

Revocation closes the associated connections, cancels their pending unapproved calls, removes
subscriptions, and prevents reconnection. It does not erase conversations, audits, or authored
document operations.

## Permissions and approvals

Permissions are stored per workspace and agent profile. The policy grants capability groups—such
as document reads, editor context, diagnostics, graph edits, profile/theme edits, execution, and
revisions—with optional per-tool allow/deny overrides. A denied tool is omitted from discovery
where possible and rejected authoritatively at invocation time.

Permission alone does not bypass mandatory confirmation. The following always produce an approval
request:

- graph execution that may access the filesystem, network, processes, or another external system;
- destructive deletion;
- broad or file-wide bulk mutation;
- revision restoration;
- provider credential or account changes;
- disclosure of otherwise redacted sensitive data.

Approvals appear as ordered, per-agent cards showing agent/client identity, tool, summarized
arguments, risk reason, and **Approve once** / **Deny** actions. There is no permanent approval for
these mandatory-risk classes. One pending agent does not block editing or unrelated agents' read
operations. The original call resumes only after approval and must revalidate its preconditions
before mutation.

## Concurrency and attribution

`ClientId` retains its `snd_file` meaning: the app process/session participating in file
concurrency. AI-originated command batches additionally carry stable actor/action metadata:

```rust
struct AiActionContext {
    actor: ActorId,       // agent profile or paired external client
    action: ActionId,     // one requested tool call / approved mutation batch
    session: SessionId,
}
```

Resulting file operations record optional `actor` and `action` fields alongside `author: ClientId`.
Non-AI operations leave those fields absent. This preserves process-level conflict semantics while
making every AI-authored operation directly attributable without relying only on sequence ranges.

Every mutating tool includes the version of each target on which its proposal was based. Immediately
before dispatch, the host compares those preconditions with the current per-target index versions.
A mismatch rejects the call as stale and returns the affected targets and current versions. The
agent must re-read, reconsider, and explicitly resubmit; the host does not silently CRDT-merge a
stale proposal and does not lock a target for an agent's multi-step task.

## Durable AI data and audit

AI state is a dedicated domain in the unified `.snd` op log, separate from the existing app
preference `Profiles` domain and from the near-historyless `Properties` domain. It contains:

- agent and non-secret provider profiles;
- external-client pairings and permission assignments (never bearer-token material);
- persistent conversations and their messages/tool summaries;
- append-only audit entries.

`TargetId` gains independently indexed AI targets for profiles, conversations, and the audit log so
loading one conversation does not require replaying every agent's history. Conversation/profile
history follows normal snapshot and revision-retention behavior. Live audit entries are retained
for the workspace lifetime and are not made purge-eligible by the ordinary 100-revision window;
only an explicit audit-clear action may retire them for a later `Vacuum`.

Each audit entry records:

- timestamp, `ActorId`, `SessionId`, and `ActionId`;
- provider/model or paired external-client identity;
- tool name and redacted argument summary;
- permission and approval outcome, including the approving user action when applicable;
- success, denial, cancellation, stale-precondition failure, or provider/tool error;
- resulting target versions, operation sequence IDs, execution-record IDs, and revision marker IDs.

Audit logging occurs for denied and failed calls as well as successful mutations. It must never
contain credential values or unredacted sensitive data. Clearing a conversation leaves its audit
entries and authored operations intact.

## In-app user experience

The AI panel manages provider accounts, agent profiles, external-client pairing/revocation,
conversations, permission groups, pending approvals, and audit viewing. Multiple conversations may
exist, but each visible run is clearly labeled with its agent/provider identity. Streaming output
and tool progress update in place; cancellation stops the current model turn and any cancellable
tool without rolling back already committed operations.

The panel is toggled by its Nerd Font icon in the bottom execution pill and opens upward from that
pill. Its visibility is independent of the Run target menu: opening either surface does not close
the other.

An in-app agent and an external MCP agent use the same tool dispatcher, authorization checks,
precondition validation, approval queue, attribution, and audit writer. The UI must not contain a
second privileged path that can bypass those controls.

## Failure and privacy rules

- A disconnected external client loses its live session and subscriptions; its durable profile,
  conversation, and audit remain available for an authorized reconnect.
- A provider failure never commits a partially decoded tool call. Tool mutations commit only after
  complete validation, authorization, approval, and precondition checks.
- Cancellation is forward-only: completed operations remain in history, and no automatic undo is
  attempted.
- Screenshots, logs, tool results, audit summaries, and provider requests all pass through the same
  redaction layer.
- Provider prompts receive only the context selected by the agent loop and allowed by the profile;
  granting document read access does not automatically upload the entire workspace.

## Resolved decisions

- One curated tool surface serves development and runtime agents; permissions differ, not APIs.
- MCP is the public live-app protocol; Bevy Remote Protocol is not part of the AI interface.
- SandTable supports both in-app provider agents and paired external MCP clients.
- MCP uses stateful loopback Streamable HTTP and native JSON; extension-provider traffic uses RON.
- `snd_ai` is a dedicated crate above the generic `snd_extension` leaf.
- Ollama and Anthropic are built in; third-party providers use persistent CLI extension sessions.
- Agents share the document but keep private state, cannot delegate, and start only on user request.
- Mutations use normal commands, actor attribution, and target-version preconditions.
- Permissions use capability groups plus overrides; sensitive data is redacted by default.
- High-risk actions always require per-call confirmation.
- AI profiles, conversations, and lifetime audit records use a dedicated `.snd` storage domain;
  secrets use the OS credential manager.
