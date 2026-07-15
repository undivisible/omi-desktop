<script lang="ts">
  import { onMount } from "svelte";
  import {
    type Conversation,
    type ConversationSegment,
    listConversations,
    searchConversations,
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
  let query = $state("");
  let startedOn = $state("");
  const hasFilters = $derived(Boolean(query.trim() || startedOn));

  onMount(() => { void refresh(); });

  async function refresh() {
    loading = true;
    try {
      conversations = hasFilters
        ? await searchConversations(query.trim(), startedOn || undefined, 50)
        : await listConversations(50);
    } catch {}
    loading = false;
  }

  function clearFilters() {
    query = "";
    startedOn = "";
    void refresh();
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
      <div class="conversation-skeleton" role="status" aria-live="polite" aria-label="Loading transcription">
        <span></span><span></span><span></span>
      </div>
    {:else}
      <ConversationDetail
        conversation={detailConv}
        segments={detailSegments}
        onFinalize={() => { if (detailConv) finalizeConversation(detailConv.id, detailConv.title).then(refresh); }}
        onDelete={() => { if (detailConv) deleteConversation(detailConv.id).then(() => { closeDetail(); refresh(); }); }}
      />
    {/if}
  {:else if loading}
    <div class="conversation-skeleton" role="status" aria-live="polite" aria-label="Loading conversations">
      <span></span><span></span><span></span>
    </div>
  {:else}
    <div class="filters">
      <div class="query-input">
        <MaterialIcon name="search" size={16} />
        <input bind:value={query} oninput={() => void refresh()} placeholder="Search conversations" aria-label="Search conversations" />
      </div>
      <input type="date" bind:value={startedOn} onchange={() => void refresh()} aria-label="Conversation date" />
      {#if hasFilters}
        <button type="button" class="ghost xs" onclick={clearFilters}>Clear</button>
      {/if}
    </div>
    {#if conversations.length === 0}
      <div class="empty-state">
        <MaterialIcon name="mic_none" size={48} />
        <h3>{hasFilters ? "No matching conversations" : "No conversations yet"}</h3>
        <p>{hasFilters ? "Try a different search or date." : "Start recording to create your first conversation."}</p>
        {#if hasFilters}
          <button type="button" class="ghost" onclick={clearFilters}>Clear filters</button>
        {/if}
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
  {/if}
</div>

<style>
  .convos { height: 100%; display: flex; flex-direction: column; }
  .filters { display: flex; align-items: center; gap: 8px; padding: 8px 12px 4px; }
  .query-input { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; padding: 0 8px; border: 1px solid var(--border); border-radius: 7px; color: var(--text-muted); }
  .query-input:focus-within { border-color: var(--text-muted); }
  .query-input input { min-width: 0; width: 100%; padding: 7px 0; border: 0; outline: 0; background: transparent; color: var(--text); font: inherit; font-size: 12px; }
  .filters > input { padding: 6px 7px; border: 1px solid var(--border); border-radius: 7px; background: transparent; color: var(--text); font: inherit; font-size: 12px; color-scheme: dark; }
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
  .conversation-skeleton { display: grid; gap: 12px; padding: 16px; }
  .conversation-skeleton span {
    height: 38px; border-radius: 8px;
    background: linear-gradient(90deg, var(--bg-secondary), var(--bg-tertiary), var(--bg-secondary));
    background-size: 200% 100%; animation: shimmer 1.2s ease-in-out infinite;
  }
  .conversation-skeleton span:nth-child(2) { width: 82%; }
  .conversation-skeleton span:nth-child(3) { width: 68%; }
  @keyframes shimmer { to { background-position: -200% 0; } }
  @media (prefers-reduced-motion: reduce) { .conversation-skeleton span { animation: none; } }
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
