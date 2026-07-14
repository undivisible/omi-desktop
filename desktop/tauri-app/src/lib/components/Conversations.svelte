<script lang="ts">
  import { onMount } from "svelte";
  import {
    type Conversation,
    type ConversationSegment,
    listConversations,
    getConversation,
    getConversationSegments,
    finalizeConversation,
    deleteConversation,
    exportConversationsJson,
    exportConversationsMarkdown,
  } from "$lib/tauri";
  import { showToast } from "$lib/app.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import MaterialIcon from "./MaterialIcon.svelte";
  import ConversationDetail from "./ConversationDetail.svelte";

  let { parentScreen = "conversations" }: { parentScreen?: string } = $props();
  let conversations = $state<Conversation[]>([]);
  let loading = $state(true);
  let selectedId = $state<string | null>(null);
  let detailConv = $state<Conversation | null>(null);
  let detailSegments = $state<ConversationSegment[]>([]);
  let detailLoading = $state(false);

  onMount(() => { void refresh(); });

  async function refresh() {
    loading = true;
    try {
      conversations = await listConversations(50);
    } catch {}
    loading = false;
  }

  async function openDetail(id: string) {
    selectedId = id;
    detailLoading = true;
    try {
      detailConv = await getConversation(id);
      detailSegments = await getConversationSegments(id);
    } catch {}
    detailLoading = false;
  }

  function closeDetail() { selectedId = null; detailConv = null; detailSegments = []; }

  function formatDate(s: string): string {
    try { return new Date(s).toLocaleDateString("en-US", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }); }
    catch { return s; }
  }

  function formatDuration(s: number): string {
    if (s < 60) return `${s}s`;
    const m = Math.floor(s / 60);
    const sec = s % 60;
    return `${m}m ${sec}s`;
  }

  function statusBadge(status: string): string {
    if (status === "recording") return "● Recording";
    if (status === "processing") return "⋯ Processing";
    if (status === "finalized") return "✓ Finalized";
    if (status === "archived") return "Archived";
    return status;
  }

  async function exportConversations(format: "json" | "markdown") {
    const destination = await save({
      defaultPath: `omi-conversations.${format === "json" ? "json" : "md"}`,
      filters: [{ name: format === "json" ? "JSON" : "Markdown", extensions: [format === "json" ? "json" : "md"] }],
    });
    if (!destination) return;
    const [path, size] = format === "json"
      ? await exportConversationsJson(undefined, destination)
      : await exportConversationsMarkdown(destination);
    showToast(`Exported ${size}B to ${path}`);
  }
</script>

<div class="convos">
  {#if selectedId && detailConv}
    <div class="detail-header">
      <button class="ghost sm" onclick={closeDetail}>
        <MaterialIcon name="arrow_back" size={16} />
        Back
      </button>
      <h2 style="margin:0;font-size:16px">{detailConv.title || "Untitled"}</h2>
    </div>
    {#if detailLoading}
      <p class="sub" style="padding:16px">Loading transcription…</p>
    {:else}
      <ConversationDetail
        conversation={detailConv}
        segments={detailSegments}
        onFinalize={() => { if (detailConv) finalizeConversation(detailConv.id, detailConv.title).then(refresh); }}
        onDelete={() => { if (detailConv) deleteConversation(detailConv.id).then(() => { closeDetail(); refresh(); }); }}
      />
    {/if}
  {:else if loading}
    <p class="sub" style="padding:16px">Loading conversations…</p>
  {:else if conversations.length === 0}
    <div class="empty-state">
      <MaterialIcon name="mic_none" size={48} />
      <h3>No conversations yet</h3>
      <p>Start recording to create your first conversation.</p>
    </div>
  {:else}
    <div style="display:flex;align-items:center;justify-content:space-between;padding:4px 12px">
      <span class="sub" style="font-size:12px">{conversations.length} conversations</span>
      <button type="button" class="ghost xs" onclick={() => void exportConversations("json").catch((error) => showToast(error instanceof Error ? error.message : "Export failed"))} title="Export all to JSON">
        <MaterialIcon name="file_download" size={14} /> Export
      </button>
      <button type="button" class="ghost xs" onclick={() => void exportConversations("markdown").catch((error) => showToast(error instanceof Error ? error.message : "Export failed"))} title="Export all to Markdown">Markdown</button>
    </div>
    <div class="list">
      {#each conversations as conv (conv.id)}
        <button class="conv-row" onclick={() => openDetail(conv.id)}>
          <div class="conv-left">
            <MaterialIcon name={conv.source === "capture" ? "mic" : "import_contacts"} size={18} />
          </div>
          <div class="conv-body">
            <div class="conv-title">{conv.title || "Untitled conversation"}</div>
            <div class="conv-meta">
              <span>{formatDate(conv.started_at)}</span>
              <span class="dot">·</span>
              <span>{formatDuration(conv.duration_secs)}</span>
              <span class="dot">·</span>
              <span>{conv.speaker_count} speaker{conv.speaker_count !== 1 ? "s" : ""}</span>
            </div>
          </div>
          <div class="conv-right">
            <span class="badge" class:finalized={conv.status === "finalized"} class:recording={conv.status === "recording"}>
              {statusBadge(conv.status)}
            </span>
          </div>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .convos { height: 100%; display: flex; flex-direction: column; }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 2px; padding: 4px 0; }
  .conv-row {
    display: flex; align-items: center; gap: 12px; padding: 10px 12px;
    background: transparent; border: 0; color: var(--text); cursor: pointer;
    text-align: left; width: 100%; border-radius: 8px;
  }
  .conv-row:hover { background: var(--hover); }
  .conv-left { flex-shrink: 0; width: 28px; color: var(--text-muted); display: flex; align-items: center; justify-content: center; }
  .conv-body { flex: 1; min-width: 0; }
  .conv-title { font-size: 13px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .conv-meta { font-size: 11px; color: var(--text-muted); margin-top: 2px; display: flex; align-items: center; gap: 4px; }
  .dot { opacity: 0.4; }
  .conv-right { flex-shrink: 0; }
  .badge {
    font-size: 10px; padding: 2px 8px; border-radius: 10px;
    background: var(--surface); color: var(--text-muted);
  }
  .badge.finalized { background: #1a3a2a; color: #4ade80; }
  .badge.recording { background: #3a1a1a; color: #f87171; }
  .detail-header {
    display: flex; align-items: center; gap: 8px; padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .empty-state {
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    flex: 1; gap: 12px; color: var(--text-muted); padding: 48px;
  }
  .empty-state h3 { margin: 0; font-size: 16px; }
  .empty-state p { margin: 0; font-size: 13px; }
  .ghost { background: none; border: 0; color: var(--text-muted); cursor: pointer; display: flex; align-items: center; gap: 4px; font-size: 12px; }
  .ghost:hover { color: var(--text); }
  h2 { font-size: 16px; margin: 0; flex: 1; }
</style>
