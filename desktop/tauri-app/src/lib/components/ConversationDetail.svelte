<script lang="ts">
  import { renameConversationSpeaker, updateConversationSegment, type Conversation, type ConversationSegment } from "$lib/tauri";
  import { showToast } from "$lib/app.svelte";
  import MaterialIcon from "./MaterialIcon.svelte";

  let {
    conversation: conv,
    segments,
    onFinalize,
    onDelete,
  }: {
    conversation: Conversation;
    segments: ConversationSegment[];
    onFinalize: () => void;
    onDelete: () => void;
  } = $props();
  let editingSegment = $state<number | null>(null);
  let editingText = $state("");
  let speakerNames = $state<Record<number, string>>({});

  const meColor = "#facc15";

  function speakerColorFor(seg: ConversationSegment): string {
    if (seg.is_user) return meColor;
    const colors = ["#4ade80", "#60a5fa", "#f472b6", "#fbbf24", "#fb923c", "#34d399"];
    return colors[seg.speaker_index % colors.length];
  }

  function defaultSpeakerLabel(seg: ConversationSegment): string {
    if (seg.is_user) return "Me";
    return seg.speaker_label ?? `Speaker ${seg.speaker_index + 1}`;
  }

  function formatTime(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m}:${s.toString().padStart(2, "0")}`;
  }

  function formatDate(value: string): string {
    try {
      return new Date(value).toLocaleDateString("en-US", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
    } catch {
      return value;
    }
  }

  const isMeeting = $derived(conv.source === "meeting");

  function startEditing(segment: ConversationSegment) {
    editingSegment = segment.id;
    editingText = segment.text;
  }

  async function saveSegment(segment: ConversationSegment) {
    const text = editingText.trim();
    if (!text || text === segment.text) {
      editingSegment = null;
      return;
    }
    await updateConversationSegment(conv.id, segment.id, text);
    segment.text = text;
    editingSegment = null;
  }

  async function saveSpeaker(segment: ConversationSegment) {
    const label = (speakerNames[segment.speaker_index] ?? segment.speaker_label ?? "").trim();
    if (!label || label === segment.speaker_label) return;
    await renameConversationSpeaker(conv.id, segment.speaker_index, label);
    for (const item of segments) {
      if (item.speaker_index === segment.speaker_index) item.speaker_label = label;
    }
  }
</script>

<div class="detail">
  {#if isMeeting}
    <div class="meeting-header">
      <h2>{conv.title || "Untitled meeting"}</h2>
      <div class="meeting-meta">
        <span><MaterialIcon name="event" size={14} /> {formatDate(conv.started_at)}</span>
        <span><MaterialIcon name="schedule" size={14} /> {formatTime(conv.duration_secs)}</span>
        <span><MaterialIcon name="groups" size={14} /> {conv.speaker_count} speaker{conv.speaker_count !== 1 ? "s" : ""}</span>
        <span class="badge" class:finalized={conv.status === "finalized"}>{conv.status}</span>
      </div>
    </div>
  {:else}
    <div class="meta-bar">
      <span><MaterialIcon name="schedule" size={14} /> {formatTime(conv.duration_secs)}</span>
      <span><MaterialIcon name="record_voice_over" size={14} /> {conv.speaker_count} speaker{conv.speaker_count !== 1 ? "s" : ""}</span>
      <span class="badge" class:finalized={conv.status === "finalized"}>{conv.status}</span>
    </div>
  {/if}

  {#if segments.length === 0}
    <div class="empty">
      <p class="sub">No transcription segments yet.</p>
    </div>
  {:else}
    <div class="segments">
      {#each segments as seg (seg.id)}
        <div class="segment" class:me={seg.is_user}>
          <div class="speaker" style="color:{speakerColorFor(seg)}">
            <span class="dot" style="background:{speakerColorFor(seg)}"></span>
            {#if seg.is_user}<MaterialIcon name="person" size={13} />{/if}
            <input
              class="speaker-name"
              aria-label={`Name speaker ${seg.speaker_index + 1}`}
              value={speakerNames[seg.speaker_index] ?? defaultSpeakerLabel(seg)}
              oninput={(event) => { speakerNames[seg.speaker_index] = event.currentTarget.value; }}
              onchange={() => void saveSpeaker(seg).catch((error) => showToast(error instanceof Error ? error.message : "Could not rename speaker"))}
            />
            {#if seg.start_secs > 0}
              <span class="time">{formatTime(seg.start_secs)}</span>
            {/if}
          </div>
          {#if editingSegment === seg.id}
            <textarea class="segment-editor" bind:value={editingText} aria-label="Transcript text"></textarea>
            <div class="edit-actions">
              <button class="ghost sm" onclick={() => { editingSegment = null; }}>Cancel</button>
              <button class="ghost sm" onclick={() => void saveSegment(seg).catch((error) => showToast(error instanceof Error ? error.message : "Could not save transcript"))}>Save</button>
            </div>
          {:else}
            <button class="text" onclick={() => startEditing(seg)} title="Edit transcript segment">{seg.text}</button>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <div class="actions">
    <button class="ghost sm" onclick={onFinalize} disabled={conv.status === "finalized" && !isMeeting}>
      <MaterialIcon name={isMeeting ? "file_export" : "check_circle"} size={16} />
      {isMeeting ? "Finalize & Export" : "Finalize"}
    </button>
    <button class="ghost sm danger" onclick={onDelete}>
      <MaterialIcon name="delete" size={16} />
      Delete
    </button>
  </div>
</div>

<style>
  .detail {
    flex: 1; display: flex; flex-direction: column; min-height: 0; padding: 8px 12px;
  }
  .meta-bar {
    display: flex; align-items: center; gap: 16px; padding: 8px 0;
    font-size: 12px; color: var(--text-muted);
  }
  .meta-bar span { display: flex; align-items: center; gap: 4px; }
  .meeting-header {
    padding: 8px 0; border-bottom: 1px solid var(--border);
  }
  .meeting-header h2 { margin: 0 0 6px; font-size: 15px; font-weight: 600; }
  .meeting-meta { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; font-size: 12px; color: var(--text-muted); }
  .meeting-meta span { display: flex; align-items: center; gap: 4px; }
  .badge {
    font-size: 10px; padding: 2px 8px; border-radius: 10px;
    background: var(--surface); color: var(--text-muted);
  }
  .badge.finalized { background: #1a3a2a; color: #4ade80; }
  .segments { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 12px; padding: 8px 0; }
  .segment { padding: 8px 0; border-bottom: 1px solid var(--border); }
  .segment.me { padding-left: 8px; border-left: 2px solid #facc15; }
  .speaker { display: flex; align-items: center; gap: 6px; font-size: 12px; font-weight: 600; margin-bottom: 4px; }
  .speaker-name { min-width: 0; max-width: 180px; border: 0; border-bottom: 1px solid transparent; background: transparent; color: inherit; font: inherit; padding: 0; }
  .speaker-name:focus { outline: 0; border-bottom-color: currentColor; }
  .dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
  .time { font-weight: 400; color: var(--text-muted); font-size: 11px; }
  .text { display: block; width: 100%; border: 0; background: transparent; font-size: 13px; line-height: 1.5; color: var(--text); padding: 0 0 0 14px; text-align: left; cursor: text; }
  .segment-editor { box-sizing: border-box; width: 100%; min-height: 84px; resize: vertical; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); color: var(--text); font: inherit; line-height: 1.5; padding: 8px 10px; }
  .edit-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 6px; }
  .empty { flex: 1; display: flex; align-items: center; justify-content: center; }
  .actions {
    display: flex; gap: 8px; padding: 12px 0; border-top: 1px solid var(--border);
  }
  .ghost { background: none; border: 0; color: var(--text-muted); cursor: pointer; display: flex; align-items: center; gap: 4px; font-size: 12px; }
  .ghost:hover { color: var(--text); }
  .ghost.danger:hover { color: #f87171; }
  .ghost:disabled { opacity: 0.4; cursor: not-allowed; }
</style>
