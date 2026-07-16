# Omi AI Interop & Collaboration Architecture

> Design doc: unifying omi's multimodal meeting AI with the rotary (rx4) dedicated agent so they act as one coherent system.

## 1. Problem statement

Omi desktop ships **two independent AI stacks** that never talk to each other:

1. **Multimodal meeting AI** — `meeting_overlay.rs` (screen capture + vision), `audio_capture.rs` (system audio → transcription → insights), `stt.rs` (speech-to-text), `meeting_profiles.rs` (interview/sales/presentation profiles), `insight_engine.rs` (observational insights), `assistants.rs` (proactive scheduler: focus, morning briefing, dream, scan, skill_review, skill_curator). This stack is **perception-first**: it watches and suggests.
2. **Rotary agent** — `rotary_engine.rs` embeds `rx4`, the dedicated coding/task agent with tool use, sessions, skills, and guardrails. This stack is **action-first**: it works autonomously on tasks.

The proactive scheduler in `assistants.rs` nominally owns both, but there is no shared context, no event flow, and no shared skill or memory layer between them. Consequences:

- A meeting where the user says *"follow up on the login redirect bug"* produces a meeting insight that dies in the insight log. The rotary agent never sees it and never opens a session to fix it.
- The rotary agent learns a debugging technique and stores it as an `rx4::Skill`, but the meeting AI cannot surface that skill as a suggestion during the next code-review meeting.
- `GraphMemory` (rx4) and `MemoryDb` (omi) hold overlapping knowledge with no bridge. Insights and skills live in parallel silos.

The goal of this work is an **interop layer** that makes the two stacks behave as one AI: a shared context bus, bidirectional handoffs, a unified skill/memory layer, and proactive orchestration driven by meeting outcomes.

## 2. Architecture

### 2.1 Component map

```mermaid
flowchart LR
    subgraph Perception[Multimodal Meeting AI]
        MO[meeting_overlay.rs<br/>screen + vision]
        AC[audio_capture.rs<br/>audio → transcript]
        STT[stt.rs]
        MP[meeting_profiles.rs]
        IE[insight_engine.rs]
    end

    subgraph Action[Rotary Agent]
        RE[rotary_engine.rs<br/>rx4 Agent + tools]
        SE[rx4::SkillEngine]
        GM[rx4::GraphMemory]
    end

    subgraph Interop[AI Interop Layer — ai_interop.rs]
        BUS[InteropBus<br/>tokio broadcast]
        SC[SharedContext<br/>SkillEngine + GraphMemory refs]
        BR1[bridge_meeting_to_rotary]
        BR2[bridge_rotary_to_meeting]
    end

    subgraph Orchestration[Proactive Scheduler]
        AS[assistants.rs]
    end

    MO --> IE
    AC --> STT
    STT --> IE
    IE -->|publish MeetingInsight| BUS
    MP -->|publish TaskSuggested| BUS
    BUS --> BR1 -->|rotary context / task| RE
    RE -->|publish SkillLearned| BUS
    SE --> BR2
    BUS --> BR2 -->|meeting suggestion context| IE
    GM <--> SC
    SE <--> SC
    AS -->|trigger rotary session| RE
    AS -->|subscribe| BUS
```

### 2.2 Shared context bus

The `InteropBus` is a `tokio::sync::broadcast` channel carrying `InteropEvent` values. Both stacks are producers and consumers:

- **Meeting AI publishes** `MeetingInsight` (an actionable observation), `TaskSuggested` (a concrete handoff candidate), and `ContextUpdated` (transcript/profile state changed).
- **Rotary agent publishes** `SkillLearned` (a new `rx4::Skill` was created or its confidence crossed a threshold) and `ContextUpdated` (session memory changed).
- **Proactive scheduler subscribes** and uses events to decide when to spin up a rotary session.

Broadcast was chosen over `mpsc` because there are multiple subscribers (rotary, meeting suggestion generator, scheduler) and events are ephemeral notifications, not work items. Capacity is bounded; slow subscribers miss events rather than blocking producers — acceptable for a notification bus.

### 2.3 Shared skill/memory layer

`SharedContext` holds `Arc<Mutex<SkillEngine>>` and `Arc<Mutex<GraphMemory>>` references. Both stacks read/write through the same handles:

- Meeting insights are converted by `bridge_meeting_to_rotary` into `rx4::graph_memory::MemoryNode` entries (e.g. a `Bug` node for *"login redirect bug"*) and inserted into the shared `GraphMemory`. The rotary agent's `ConversationExtractor` and `CodebaseScanner` already write to the same graph, so meeting-derived knowledge becomes queryable alongside codebase knowledge.
- Rotary skills (`rx4::SkillEngine::list`/`search`) are exposed to the meeting AI through `bridge_rotary_to_meeting`, which returns `SkillSuggestion` values the meeting suggestion generator can inject into the system prompt for the active `MeetingProfile`.

This keeps a **single source of truth**: one `SkillEngine`, one `GraphMemory`. No skill/memory duplication.

## 3. Event/message flow

### 3.1 Meeting → Rotary handoff

```mermaid
sequenceDiagram
    participant MA as Meeting AI (insight_engine)
    participant BUS as InteropBus
    participant BR as bridge_meeting_to_rotary
    participant RX as Rotary Agent
    participant GM as GraphMemory

    MA->>MA: detect actionable item<br/>("follow up on login redirect bug")
    MA->>BUS: publish(MeetingInsight{ actionable: true })
    BUS->>BR: receive event
    BR->>GM: add_node(Bug: "login redirect bug")
    BR->>BUS: publish(ContextUpdated)
    BR->>RX: enqueue task prompt<br/>"Investigate login redirect bug"
    RX->>RX: open session, run tools
    RX->>BUS: publish(SkillLearned) on success
```

The handoff is **asynchronous and non-blocking** from the meeting AI's perspective. The meeting AI never waits on the rotary agent; it publishes and continues suggesting. The rotary agent picks up the task on its own runtime.

### 3.2 Rotary → Meeting context

```mermaid
sequenceDiagram
    participant RX as Rotary Agent
    participant SE as SkillEngine
    participant BUS as InteropBus
    participant BR as bridge_rotary_to_meeting
    participant IE as Meeting suggestion generator

    RX->>SE: create_from_conversation → Skill
    RX->>BUS: publish(SkillLearned{ skill_id })
    BUS->>BR: receive event
    BR->>SE: search / get skill
    BR->>IE: inject SkillSuggestion into active profile prompt
    IE->>IE: code-review meeting suggests<br/>"try the git-bisect technique rotary learned"
```

### 3.3 Proactive orchestration

`assistants.rs` subscribes to the bus. When it sees a `MeetingInsight` with `actionable: true` and a matching `TaskSuggested`, the scheduler can queue a rotary session (via the existing `run_proactive_assistant` path) instead of only writing a briefing. The dream/scan assistants can additionally consume `SkillLearned` events to fold new skills into the morning briefing.

## 4. API surface

### 4.1 `InteropEvent`

```rust
pub enum InteropEvent {
    MeetingInsight { id, headline, category, confidence, actionable, source },
    SkillLearned { skill_id, name, description, trigger_patterns, confidence },
    TaskSuggested { id, title, description, priority, source_insight_id, due_hint },
    ContextUpdated { scope, summary },
}
```

### 4.2 `InteropBus`

```rust
pub struct InteropBus { tx: broadcast::Sender<InteropEvent> }

impl InteropBus {
    pub fn new(capacity: usize) -> Self;
    pub fn publish(&self, event: InteropEvent) -> Result<(), PublishError>;
    pub fn subscribe(&self) -> broadcast::Receiver<InteropEvent>;
}
```

### 4.3 `SharedContext`

```rust
pub struct SharedContext {
    pub skills: Arc<Mutex<SkillEngine>>,
    pub graph: Arc<Mutex<GraphMemory>>,
}

impl SharedContext {
    pub fn new(skills_dir: PathBuf) -> Self;
    pub fn add_meeting_node(&self, node: rx4::graph_memory::MemoryNode) -> String;
    pub fn search_skills(&self, query: &str) -> Vec<SkillSuggestion>;
}
```

### 4.4 Bridges

```rust
pub fn bridge_meeting_to_rotary(
    insight: &MeetingInsight,
    context: &SharedContext,
    bus: &InteropBus,
) -> Result<TaskSuggested, InteropError>;

pub fn bridge_rotary_to_meeting(
    skill_id: &str,
    context: &SharedContext,
) -> Option<SkillSuggestion>;
```

## 5. Implementation plan (phased)

**Phase 0 — Foundation (this change).**
- Add `ai_interop.rs` with `InteropEvent`, `InteropBus`, `SharedContext`, both bridges, and unit tests.
- Register `mod ai_interop;` in `lib.rs`. No runtime wiring yet.

**Phase 1 — Meeting → Rotary handoff wiring.**
- In `insight_engine.rs`, after generating actionable insights, publish `MeetingInsight` events on a process-wide `InteropBus` and call `bridge_meeting_to_rotary` to seed `GraphMemory` and emit `TaskSuggested`.
- In `rotary_engine.rs`, add a bus subscriber that turns `TaskSuggested` into an `Agent::prompt` call on a dedicated session.

**Phase 2 — Rotary → Meeting context wiring.**
- In `rotary_engine.rs::RotaryAssistant::create_skill`, publish `SkillLearned` after a skill is saved.
- In `meeting_profiles.rs` / the live suggestion prompt builder, call `bridge_rotary_to_meeting` to inject matching skills into the system prompt for the active profile.

**Phase 3 — Unified skill/memory layer.**
- Replace `RotaryAssistant`'s private `SkillEngine`/`GraphMemory` with the shared `SharedContext` handles so the meeting AI and rotary agent read/write the same instances.
- Migrate `insight_engine.rs`'s `MemoryDb` graph reads to also consult `SharedContext.graph` for cross-stack queries.

**Phase 4 — Proactive orchestration.**
- In `assistants.rs`, subscribe to the bus. Add a `post_meeting_rotary` assistant that fires a rotary session when a `MeetingInsight{ actionable: true }` + `TaskSuggested` pair is observed.
- Feed `SkillLearned` events into the morning briefing and `skill_review` assistants.

## 6. Code sketches for key integration points

### 6.1 Publishing from the insight engine

```rust
// insight_engine.rs (Phase 1 sketch)
use crate::ai_interop::{InteropBus, InteropEvent, MeetingInsight, bridge_meeting_to_rotary};

pub fn publish_actionable_insights(
    insights: &[InsightGen],
    bus: &InteropBus,
    context: &SharedContext,
) {
    for i in insights.iter().filter(|i| is_actionable(i)) {
        let meeting = MeetingInsight {
            id: i.headline.replace(' ', "-"),
            headline: i.headline.clone(),
            category: i.category.clone(),
            confidence: i.confidence,
            actionable: true,
            source: i.source.clone(),
        };
        let _ = bridge_meeting_to_rotary(&meeting, context, bus);
    }
}
```

### 6.2 Subscribing in the rotary engine

```rust
// rotary_engine.rs (Phase 1 sketch)
let mut rx = bus.subscribe();
tokio::spawn(async move {
    while let Ok(event) = rx.recv().await {
        if let InteropEvent::TaskSuggested(task) = event {
            let _ = engine.prompt(&task.description).await;
        }
    }
});
```

### 6.3 Injecting rotary skills into a meeting profile prompt

```rust
// meeting_profiles.rs (Phase 2 sketch)
use crate::ai_interop::{SharedContext, bridge_rotary_to_meeting};

pub fn augment_prompt(base: &str, topic: &str, context: &SharedContext) -> String {
    let mut out = base.to_string();
    if let Some(s) = context.search_skills(topic).into_iter().next() {
        out.push_str("\n\nRelevant technique learned by your rotary agent:\n");
        out.push_str(&format!("- {} ({}): {}\n", s.name, s.description, s.instructions));
    }
    out
}
```

### 6.4 Scheduler-driven rotary session

```rust
// assistants.rs (Phase 4 sketch)
let mut rx = bus.subscribe();
tokio::spawn(async move {
    while let Ok(event) = rx.recv().await {
        if let InteropEvent::MeetingInsight(m) = &event {
            if m.actionable {
                run_proactive_assistant(app, "post_meeting_rotary").await;
            }
        }
    }
});
```

## 7. Open questions

- **Backpressure**: should `TaskSuggested` carry a dedup key so repeated identical insights don't spawn duplicate rotary sessions? Likely yes — planned for Phase 1.
- **Permissions**: rotary tasks spawned from meeting insights inherit the agent's `Scope::Coding` guardrails. Do we need a narrower `Scope::MeetingFollowup`? Defer until Phase 4 shows real usage.
- **Persistence**: `InteropBus` is in-memory only. Should `TaskSuggested` be persisted to `MemoryDb` so a crash doesn't lose handoffs? Yes — Phase 1 will mirror task suggestions into the existing tasks table.
