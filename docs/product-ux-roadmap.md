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
| Meeting overlay | [sohzm/cheating-daddy](https://github.com/sohzm/cheating-daddy) | Always-on-top assistant, session start, click-through, keyboard reposition, screen+audio context, live Q&A stream | Identity as “cheat app”; cloud-only Gemini Live dependency |
| Tasks / work tracking | [makeplane/plane](https://github.com/makeplane/plane) | List density, priority/status chips, filters, fast create, board/list mental model, property-first rows | Full PM suite bloat on day one |
| Floating notch | [TheBoredTeam/boring.notch](https://github.com/TheBoredTeam/boring.notch) | Hardware-aware sizing, hover expand, dwell/leave behavior, low-friction surface | Music-visualizer identity |
| Default chat composer | Existing Omi Paper grey shell | Neutral grey chrome, model/attach chrome without color noise | Pastel shell on Home |
| Focus | Boring-notch simplicity + chat pattern | One job, one input, chat history of sessions | Fake team chat semantics |
| Memories | Search chat + knowledge graph | Conversational retrieval, type chips, recent seeds | Replacing graph with chat-only |
| Rewind/Meeting prep | Cheating Daddy + calendar tools | Pre-brief, people research, then live capture mode | Mixing prep and live capture into one ambiguous button |

## Meeting overlay maturity (current)

### Where Omi is now
- **Exists as embedded Rewind “Meeting mode”**, not a dedicated always-on overlay window.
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

### Gap summary
Omi has good **capture infrastructure** (audio, transcript, frames, notes).  
Omi is still weak as a **meeting overlay product** (presence, placement, latency of guidance, click-through, mode clarity).

Current maturity: **~35–45%** toward a cheating-daddy-class overlay UX.

## Tasks maturity (current)

### Where Omi is now
- Local create/toggle/delete.
- Filters: All / Open / Done.
- Priority + category fields.
- Simple row list.

### Where Plane is
- Multi-view work management (list/board/timeline).
- Rich issue properties (assignee, state machine, labels, cycles).
- Dense, high-signal task rows with keyboard fluency.
- Product language for triage and status movement.

### Gap summary
Omi is a **personal task inbox**. Plane is a **work system**.  
Use Plane for density, filters, and property chips — not for enterprise project architecture.

Current maturity: **~20–30%** toward Plane-inspired personal task UX.

---

## Roadmap / TODOs

### Goal A — Meeting Overlay (Cheating Daddy reference)
- [ ] Split **Research** and **Live Assist** into distinct modes with one primary CTA per mode.
- [ ] Create a dedicated always-on-top meeting overlay window (not only a Rewind section).
- [ ] Add session lifecycle UI: idle → researching → live → wrapping-up.
- [ ] Show continuous transcript + latest AI suggestion cards in the overlay.
- [ ] Add one-key actions from suggestion cards: `Note`, `Decision`, `Action`, `Dismiss`.
- [ ] Add keyboard reposition + click-through toggle for the overlay.
- [ ] Persist meeting brief (local memory + optional research pack) into the live session context.
- [ ] Add post-meeting wrap: summary, extracted tasks, open related memories.

### Goal B — Tasks (Plane reference)
- [ ] Redesign task rows: title + state + priority + due chips, denser spacing.
- [ ] Add quick property edit without opening a form.
- [ ] Add filters for priority / due / source (manual, meeting, AI).
- [ ] Support multi-select complete/delete.
- [ ] Add keyboard create (`c`) and toggle (`x`/`space`) affordances.
- [ ] Optional later: lightweight board columns (Open / Today / Done), not full sprint planning.

### Goal C — Home / Default Chat
- [x] Restore neutral grey default chat composer.
- [ ] Keep attachments + model picker without restyling Home into pastel themes.
- [ ] Improve empty state to “start working” prompts, not dashboard noise.
- [ ] Preserve even top/bottom input padding across denser content (attachments/models).

### Goal D — Cross-surface consistency
- [ ] Define screen color roles:
  - Home/Chat: grey
  - Focus: green pastel
  - Memories: blue pastel
  - Meeting/Rewind: red pastel
  - Tasks: amber/neutral operational
  - Insights: violet
- [ ] Shared composer anatomy: shell → input pad → toolbar.
- [ ] Shared empty states and loading skeletons.
- [ ] Shared toast/error language for permissions (mic/screen/deepgram).

### Goal E — Notch as lightweight overlay cousin
- [ ] Keep hardware-aware sizing and hover expand.
- [ ] Ensure reliable leave-to-collapse.
- [ ] Keep compose size stable on focus.
- [ ] Use notch only for glanceable status + quick ask; full meeting work stays in overlay.

### Goal F — Validation / quality
- [ ] Native smoke: meeting research → start → capture → stop → extract tasks.
- [ ] Native smoke: tasks create/filter/complete/delete density pass.
- [ ] Regression: chat grey shell, attachments, model picker, send flow.
- [ ] Preflight + clippy before each push.

---

## Near-term sequencing

1. **Home chat grey restore** (done in this change)
2. **Meeting mode clarity** (research vs live CTA) inside Rewind
3. **Tasks densification** (Plane list cues)
4. **Dedicated meeting overlay window** (cheating-daddy parity)
5. **Keyboard/click-through overlay controls**
6. **Post-meeting task extraction loop**
