# Omi Desktop UX Roadmap

Goal: make every primary surface feel intentional and reference-grade —
chat first where it helps, dense tooling where it matters, and one consistent
overlay language for live meeting assistance.

## Product goal

Ship a Tauri-first Omi desktop that feels like one product, not several bolted UIs:

- **Home/Chat** is the default workspace surface: quiet, grey, trustworthy.
- **Meeting overlay** is the live companion: transparent, always-available, action-dense.
- **Tasks** are operational, scannable, Plane-like project tooling.
- **Focus / Memories / Rewind / Insights** stay domain-specific, but share input patterns, spacing, and feedback.

## Reference map

| Surface | Best reference | What to steal | What not to copy |
|---|---|---|---|
| Meeting overlay | [sohzm/cheating-daddy](https://github.com/sohzm/cheating-daddy) | Always-on-top assistant, session start, click-through, keyboard reposition, screen+audio context, live Q&A stream | Identity as "cheat app"; cloud-only Gemini Live dependency |
| Tasks / work tracking | [makeplane/plane](https://github.com/makeplane/plane) | List density, priority/status chips, filters, fast create, board/list mental model, property-first rows | Full PM suite bloat on day one |
| Floating notch | [TheBoredTeam/boring.notch](https://github.com/TheBoredTeam/boring.notch) | Hardware-aware sizing, hover expand, dwell/leave behavior, low-friction surface | Music-visualizer identity |
| Default chat composer | Existing Omi Paper grey shell | Neutral grey chrome, model/attach chrome without color noise | Pastel shell on Home |
| Focus | Boring-notch simplicity + chat pattern | One job, one input, chat history of sessions | Fake team chat semantics |
| Memories | Search chat + knowledge graph | Conversational retrieval, type chips, recent seeds, graph as ambient backdrop | Replacing graph with chat-only |
| Rewind/Meeting prep | Cheating Daddy + calendar tools | Pre-brief, people research, then live capture mode | Mixing prep and live capture into one ambiguous button |
| Insights | Linear-style signal density | Compact cards, priority badges, dismiss/snooze, source links | Full analytics dashboard |
| Conversations | Otter.ai + ChatGPT sidebar | Transcript bubbles, speaker labels, search-in-transcript, summary header | Cloud-only transcription dependency |
| Onboarding | Vercel + Linear onboarding | One screen per step, progressive disclosure, skip-able | Multi-page wizard fatigue |
| Settings | macOS System Settings + Raycast | Sidebar sections, search, inline toggles, no nested modals | Windows control-panel density |

## Meeting overlay maturity (current)

### Where Omi is now
- **Exists as embedded Rewind "Meeting mode"**, not a dedicated always-on overlay window.
- Start/stop meeting capture works via Deepgram + meeting storage.
- Live transcript stream, manual frame capture, notes/decisions/actions exist.
- Pre-brief can pull local memory and generate LinkedIn/web research links.
- Insights surface during meeting via `meeting-insight` events.
- Composer direction is improving (research vs start separation), but UX still lives inside Rewind.

### Where cheating-daddy is
- Dedicated **transparent always-on-top overlay**.
- Explicit **Start Session** flow with profile/language setup.
- Real-time assistant answers based on screen + interviewer/audio context.
- Keyboard-first window placement and click-through mode.
- Designed for continuous presence during calls, not a page subsection.
- Profile system: Interview, Sales Call, Business Meeting, Presentation, Negotiation.

### Gap summary
Omi has good **capture infrastructure** (audio, transcript, frames, notes).
Omi is still weak as a **meeting overlay product** (presence, placement, latency of guidance, click-through, mode clarity).

Current maturity: **~35-45%** toward a cheating-daddy-class overlay UX.

### Detailed feature gap

| Feature | cheating-daddy | Omi now | Priority |
|---|---|---|---|
| Always-on-top overlay window | Yes (Electron) | No (embedded in Rewind) | P0 |
| Click-through mode | Yes (Ctrl/Cmd+M) | No | P1 |
| Keyboard window reposition | Yes (Ctrl/Cmd+Arrows) | No | P1 |
| Session profiles | Yes (5 profiles) | No | P2 |
| Screen capture context | Yes (continuous) | Manual frame only | P1 |
| Audio capture context | Yes (system+mic) | Yes (system+mic via Deepgram) | Done |
| Real-time AI responses | Yes (Gemini Live) | Insights events only | P1 |
| Live transcript | No | Yes | Omi advantage |
| Meeting notes/decisions/actions | No | Yes | Omi advantage |
| Pre-meeting research/brief | No | Yes (local + web links) | Omi advantage |
| Post-meeting summary | No | Partial (records persist) | P2 |

## Tasks maturity (current)

### Where Omi is now
- Local create/toggle/delete.
- Filters: All / Open / Done.
- Priority + category fields.
- Simple row list.
- No keyboard shortcuts.
- No multi-select.
- No inline edit.
- No source tracking (manual vs meeting vs AI).

### Where Plane is
- Multi-view work management (list/board/timeline).
- Rich issue properties (assignee, state machine, labels, cycles).
- Dense, high-signal task rows with keyboard fluency.
- Product language for triage and status movement.
- Command palette for quick actions.
- Drag-and-drop state transitions.

### Gap summary
Omi is a **personal task inbox**. Plane is a **work system**.
Use Plane for density, filters, and property chips — not for enterprise project architecture.

Current maturity: **~20-30%** toward Plane-inspired personal task UX.

### Detailed feature gap

| Feature | Plane | Omi now | Priority |
|---|---|---|---|
| Dense property-first rows | Yes | Basic rows | P0 |
| State machine (todo/in-progress/done) | Yes | Binary complete | P1 |
| Priority chips | Yes | Text label | P0 |
| Due date chips | Yes | Category only | P1 |
| Labels/tags | Yes | No | P2 |
| Keyboard create/toggle | Yes | No | P1 |
| Multi-select | Yes | No | P2 |
| Inline edit | Yes | No | P1 |
| Filters (priority/due/source) | Yes | Status only | P1 |
| Board view | Yes | No | P3 |
| Command palette | Yes | No | P3 |
| Source tracking (meeting/AI/manual) | No | No | P1 (Omi unique) |

## Memories maturity (current)

### Where Omi is now
- Chat-style search surface with pastel type chips.
- Graph rendered as ambient backdrop on empty state.
- Local memory search via gbrain FTS.
- Fallback to graph node label matching.
- Recent nodes seed the initial view.

### Where a great memories surface would be
- Graph + chat coexist: graph is always visible, chat overlays results.
- Clicking a graph node filters/starts a search.
- Search results highlight matching nodes in the graph.
- Memory types have consistent pastel identity across graph + chat chips.
- Time-based filtering (recent, this week, older).
- Memory creation from chat (save a search result as a note).

Current maturity: **~50-60%** — graph + search foundation exists, needs interaction bridge.

## Research maturity (current)

### Where Omi is now
- Dedicated Research workspace in the main navigation.
- Cross-source search across memories, notes, conversations, workspace files, and Gmail-synced emails.
- AI ask with cited sources using the user's configured BYOK provider.
- Interactive graph view of connected files, emails, and memories via `MemoryGraph`.
- Project source panel with `automatic`/`always`/`exclude` context modes.

### Where a great research surface would be
- Graph and list coexist with bidirectional highlighting (selecting a result highlights the node).
- Time filters and source filters in search.
- Save a search result as a note or project source.
- Open local files directly from a file result.
- Email body previews and thread grouping.

Current maturity: **~70-75%** — unified search, ask, and graph are wired; interaction polish and direct file/email actions remain.

## Focus maturity (current)

### Where Omi is now
- Chat-style session history (You/Focus bubbles).
- Start/stop with one input.
- Activity tracking (app name, window title).
- Stats footer (sessions, total minutes).

### Where a great focus surface would be
- Current session timer prominent.
- Distraction alerts inline in the chat thread.
- Focus session tags/categories.
- Weekly focus goal + progress bar.
- Auto-end on idle detection.

Current maturity: **~55-65%** — solid chat pattern, needs richer session feedback.

## Rewind maturity (current)

### Where Omi is now
- Meeting research chat (LinkedIn/web links, local context, people chips).
- Live meeting capture (transcript, notes, decisions, actions).
- Timeline with frame thumbnails.
- Playback mode.
- Filmstrip + lightbox.
- Stats bar.

### Where a great rewind surface would be
- Meeting prep and live capture are clearly separated modes.
- Post-meeting auto-summary with extracted tasks.
- Timeline search with semantic results (not just text).
- Frame OCR search.
- Export meeting as markdown/PDF.

Current maturity: **~45-55%** — capture is strong, prep/live separation improving, post-meeting weak.

---

## Roadmap / TODOs

### Goal A — Meeting Overlay (Cheating Daddy reference)
- [ ] Split **Research** and **Live Assist** into distinct modes with one primary CTA per mode.
- [ ] Create a dedicated always-on-top meeting overlay window (not only a Rewind section).
- [ ] Add session lifecycle UI: idle -> researching -> live -> wrapping-up.
- [ ] Show continuous transcript + latest AI suggestion cards in the overlay.
- [ ] Add one-key actions from suggestion cards: `Note`, `Decision`, `Action`, `Dismiss`.
- [ ] Add keyboard reposition + click-through toggle for the overlay.
- [ ] Persist meeting brief (local memory + optional research pack) into the live session context.
- [ ] Add post-meeting wrap: summary, extracted tasks, open related memories.
- [ ] Add session profiles: Interview, Sales Call, Standup, 1:1, Presentation.
- [ ] Add screen capture context feed to the overlay (not just manual frames).
- [ ] Wire real-time AI responses (streaming) into the overlay during live mode.

### Goal B — Tasks (Plane reference)
- [ ] Redesign task rows: title + state + priority + due chips, denser spacing.
- [ ] Add quick property edit without opening a form.
- [ ] Add filters for priority / due / source (manual, meeting, AI).
- [ ] Support multi-select complete/delete.
- [ ] Add keyboard create (`c`) and toggle (`x`/`space`) affordances.
- [ ] Add inline rename (double-click title).
- [ ] Add source badge: manual, meeting, AI-extracted.
- [ ] Add due date picker (today, tomorrow, this week, custom).
- [ ] Optional later: lightweight board columns (Open / Today / Done), not full sprint planning.
- [ ] Optional later: command palette for task actions.

### Goal C — Home / Default Chat
- [x] Restore neutral grey default chat composer.
- [x] Keep attachments + model picker without restyling Home into pastel themes.
- [ ] Improve empty state to "start working" prompts, not dashboard noise.
- [ ] Preserve even top/bottom input padding across denser content (attachments/models).
- [ ] Add thread title auto-generation from first message.
- [ ] Add message regeneration / edit.
- [ ] Add slash command discoverability (`/` shows command menu).

### Goal D — Cross-surface consistency
- [ ] Define screen color roles:
  - Home/Chat: grey
  - Focus: green pastel
  - Memories: blue pastel
  - Meeting/Rewind: red pastel
  - Tasks: amber/neutral operational
  - Insights: violet
- [ ] Shared composer anatomy: shell -> input pad -> toolbar.
- [ ] Shared empty states and loading skeletons.
- [ ] Shared toast/error language for permissions (mic/screen/deepgram).
- [ ] Shared type-chip palette across Memories graph + chat + Rewind people chips.
- [ ] Consistent bubble radius (14px) and padding across all chat surfaces.

### Goal E — Notch as lightweight overlay cousin
- [x] Keep hardware-aware sizing and hover expand.
- [x] Ensure reliable leave-to-collapse.
- [x] Keep compose size stable on focus.
- [ ] Use notch only for glanceable status + quick ask; full meeting work stays in overlay.
- [ ] Add meeting status indicator in notch when a session is live.
- [ ] Add quick "join overlay" action from notch during active meeting.

### Goal F — Memories
- [x] Show graph as ambient backdrop on empty state (no text/border/background).
- [x] Chat search with pastel type chips.
- [ ] Bridge graph <-> chat: clicking a node starts a filtered search.
- [ ] Highlight matching nodes in graph when search results return.
- [ ] Add time filter: Recent, This week, Older.
- [ ] Add "save as note" action on search results.
- [ ] Ensure graph + chat can coexist (split view or toggle).

### Goal G — Focus
- [x] Chat-style session history.
- [x] Start/stop with one input.
- [ ] Add prominent current-session timer.
- [ ] Add distraction alerts inline in chat thread.
- [ ] Add weekly focus goal + progress bar.
- [ ] Add auto-end on idle detection.
- [ ] Add session tags/categories.

### Goal H — Rewind / Meeting prep
- [x] Research chat with LinkedIn/web links.
- [x] Live capture (transcript, notes, decisions, actions).
- [ ] Auto-generate post-meeting summary.
- [ ] Auto-extract tasks from transcript.
- [ ] Link extracted tasks to Tasks surface with "meeting" source badge.
- [ ] Add timeline semantic search (not just text).
- [ ] Add meeting export (markdown/PDF).

### Goal I — Insights
- [ ] Audit current Insight.svelte for density and signal.
- [ ] Add dismiss/snooze on insight cards.
- [ ] Add source links on each insight.
- [ ] Add priority badges.
- [ ] Add filter: All / Tasks / Meetings / Memories.

### Goal J — Conversations
- [ ] Audit Conversations.svelte for transcript UX.
- [ ] Add speaker labels and color coding.
- [ ] Add search-in-transcript.
- [ ] Add summary header per conversation.
- [ ] Add action items extracted per conversation.

### Goal K — Onboarding
- [ ] Audit Onboarding.svelte for step clarity.
- [ ] Ensure one screen per step.
- [ ] Add progressive disclosure (skip-able, returnable).
- [ ] Add progress indicator.
- [ ] Test on fresh install.

### Goal L — Settings
- [ ] Audit Settings.svelte for section clarity.
- [ ] Add settings search.
- [ ] Ensure inline toggles, no nested modals.
- [ ] Group: Profile, AI Providers, Memory, Capture, Notifications, Privacy, Shortcuts, About.
- [ ] Add reset/danger zone with confirmation.

### Goal M — Validation / quality
- [ ] Native smoke: meeting research -> start -> capture -> stop -> extract tasks.
- [ ] Native smoke: tasks create/filter/complete/delete density pass.
- [ ] Native smoke: memories search -> graph interaction -> save note.
- [ ] Native smoke: focus start -> activity tracking -> stop -> history.
- [ ] Regression: chat grey shell, attachments, model picker, send flow.
- [ ] Regression: notch expand/collapse, compose, quick ask.
- [ ] Preflight + clippy before each push.

---

## Near-term sequencing

1. **Home chat grey restore** (done)
2. **Memories graph as ambient backdrop** (done)
3. **Meeting mode clarity** (research vs live CTA) inside Rewind
4. **Tasks densification** (Plane list cues: property chips, denser rows, keyboard)
5. **Dedicated meeting overlay window** (cheating-daddy parity)
6. **Keyboard/click-through overlay controls**
7. **Post-meeting task extraction loop**
8. **Memories graph <-> chat interaction bridge**
9. **Focus session timer + distraction alerts**
10. **Insights density pass**
11. **Conversations transcript UX pass**
12. **Onboarding step audit**
13. **Settings search + section audit**

## Architecture notes

- Meeting overlay will need a new Tauri webview window (like `notch`) with:
  - `always_on_top: true`
  - `transparent: true`
  - `decorations: false`
  - Keyboard shortcuts for reposition + click-through
  - IPC for transcript stream, AI suggestions, session state
- Task densification is frontend-only (existing Rust commands suffice).
- Memories graph bridge needs a new IPC command to filter graph by search query, or frontend filtering of existing nodes.
- Post-meeting extraction can reuse `meeting::extract` + `create_action_item` Rust paths.
