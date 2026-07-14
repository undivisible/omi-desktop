<script lang="ts">
  import type { Conversation, ConversationSegment } from "$lib/tauri";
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

  function formatTime(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = Math.floor(secs % 60);
    return `${m}:${s.toString().padStart(2, "0")}`;
  }

  function speakerColor(i: number): string {
    const colors = ["#4ade80", "#60a5fa", "#f472b6", "#fbbf24", "#a78bfa", "#34d399"];
    return colors[i % colors.length];
  }
</script>

<div class="detail">
  <div class="meta-bar">
    <span><MaterialIcon name="schedule" size={14} /> {formatTime(conv.duration_secs)}</span>
    <span><MaterialIcon name="record_voice_over" size={14} /> {conv.speaker_count} speaker{conv.speaker_count !== 1 ? "s" : ""}</span>
    <span class="badge" class:finalized={conv.status === "finalized"}>{conv.status}</span>
  </div>

  {#if segments.length === 0}
    <div class="empty">
      <p class="sub">No transcription segments yet.</p>
    </div>
  {:else}
    <div class="segments">
      {#each segments as seg (seg.id)}
        <div class="segment">
          <div class="speaker" style="color:{speakerColor(seg.speaker_index)}">
            <span class="dot" style="background:{speakerColor(seg.speaker_index)}"></span>
            <span class="label">{seg.speaker_label || `Speaker ${seg.speaker_index + 1}`}</span>
            {#if seg.start_secs > 0}
              <span class="time">{formatTime(seg.start_secs)}</span>
            {/if}
          </div>
          <div class="text">{seg.text}</div>
        </div>
      {/each}
    </div>
  {/if}

  <div class="actions">
    <button class="ghost sm" onclick={onFinalize} disabled={conv.status === "finalized"}>
      <MaterialIcon name="check_circle" size={16} />
      Finalize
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
  .badge {
    font-size: 10px; padding: 2px 8px; border-radius: 10px;
    background: var(--surface); color: var(--text-muted);
  }
  .badge.finalized { background: #1a3a2a; color: #4ade80; }
  .segments { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 12px; padding: 8px 0; }
  .segment { padding: 8px 0; border-bottom: 1px solid var(--border); }
  .speaker { display: flex; align-items: center; gap: 6px; font-size: 12px; font-weight: 600; margin-bottom: 4px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
  .time { font-weight: 400; color: var(--text-muted); font-size: 11px; }
  .text { font-size: 13px; line-height: 1.5; color: var(--text); padding-left: 14px; }
  .empty { flex: 1; display: flex; align-items: center; justify-content: center; }
  .actions {
    display: flex; gap: 8px; padding: 12px 0; border-top: 1px solid var(--border);
  }
  .ghost { background: none; border: 0; color: var(--text-muted); cursor: pointer; display: flex; align-items: center; gap: 4px; font-size: 12px; }
  .ghost:hover { color: var(--text); }
  .ghost.danger:hover { color: #f87171; }
  .ghost:disabled { opacity: 0.4; cursor: not-allowed; }
</style>
