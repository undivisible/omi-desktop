<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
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
    chatCompletion,
  } from "$lib/tauri";
  import { app, showToast } from "$lib/app.svelte";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { defaultConversationSearchHints, parseConversationSearchHints } from "$lib/conversation-search-hints";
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
  let searchFocused = $state(false);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  let searchHints = $state(defaultConversationSearchHints);
  let generatedHints = false;
  const hasFilters = $derived(Boolean(query.trim()));
  const sections = $derived(groupConversations(conversations));

  let meetingReadyUnlisten: (() => void) | undefined;

  onMount(() => {
    void refresh();
    void listen("meeting-conversation-ready", () => {
      void refresh();
      if (selectedId && detailConv) {
        void openDetail(selectedId);
      }
    }).then((unlisten) => { meetingReadyUnlisten = unlisten; });
  });
  onDestroy(() => {
    if (searchTimer) clearTimeout(searchTimer);
    if (meetingReadyUnlisten) meetingReadyUnlisten();
  });

  $effect(() => { if (app.nodes.length) void generateSearchHints(); });

  async function refresh() {
    loading = true;
    try {
      conversations = hasFilters
        ? await searchConversations(query.trim(), undefined, 50)
        : await listConversations(50);
    } catch {}
    loading = false;
  }

  function clearFilters() {
    query = "";
    void refresh();
  }

  function scheduleSearch() {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void refresh(), 180);
  }

  async function generateSearchHints() {
    if (generatedHints || !app.nodes.length) return;
    generatedHints = true;
    const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels, "conversations");
    if (!provider || !model || (!key && provider !== "grok")) return;
    try {
      const labels = app.nodes.slice(0, 24).map((node) => node.label).join(", ");
      const result = await chatCompletion({
        threadId: "conversation-search-hints",
        messages: [{ role: "user", content: `Create three concise natural-language searches for this user's conversations, based only on these local context labels: ${labels}. Return one search per line, no numbering.` }],
        model,
        apiKey: key,
        endpoint,
        engine: app.settings.engine ?? "direct",
      });
      const hints = parseConversationSearchHints(result.content);
      if (hints.length === 3) searchHints = hints;
    } catch {}
  }

  function groupConversations(items: Conversation[]): Array<{ label: string; conversations: Conversation[] }> {
    const groups = new Map<string, Conversation[]>();
    for (const conversation of items) {
      const label = sectionLabel(conversation.started_at);
      groups.set(label, [...(groups.get(label) || []), conversation]);
    }
    return [...groups].map(([label, conversations]) => ({ label, conversations }));
  }

  function sectionLabel(value: string): string {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "Earlier";
    const today = new Date();
    const startOfToday = new Date(today.getFullYear(), today.getMonth(), today.getDate());
    const daysAgo = Math.floor((startOfToday.getTime() - new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()) / 86_400_000);
    if (daysAgo === 0) return "Today";
    if (daysAgo === 1) return "Yesterday";
    if (daysAgo < 7) return "This week";
    if (date.getFullYear() === today.getFullYear()) return date.toLocaleDateString("en-US", { month: "long" });
    return String(date.getFullYear());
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

  function sourceIcon(source: string): string {
    if (source === "meeting") return "groups";
    if (source === "capture") return "mic";
    return "import_contacts";
  }

  function sourceLabel(source: string): string {
    if (source === "meeting") return "Meeting";
    if (source === "capture") return "Captured";
    return "Imported";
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
        onFinalize={() => {
          if (!detailConv) return;
          if (detailConv.source === "meeting") {
            void invoke<string>("confirm_finalize_meeting", { conversationId: detailConv.id })
              .then((path) => { showToast(`Exported meeting note to ${path}`); return refresh(); })
              .catch((error) => showToast(error instanceof Error ? error.message : "Could not finalize meeting"));
          } else {
            void finalizeConversation(detailConv.id, detailConv.title).then(refresh);
          }
        }}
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
        <input bind:value={query} oninput={scheduleSearch} onfocus={() => searchFocused = true} onblur={() => searchFocused = false} placeholder="" aria-label="Search conversations" />
        {#if !query && !searchFocused}
          <span class="search-examples" aria-hidden="true">{#each searchHints as hint (hint)}<span>{hint}</span>{/each}</span>
        {/if}
      </div>
      {#if hasFilters}
        <button type="button" class="ghost xs" onclick={clearFilters}>Clear</button>
      {/if}
    </div>
    {#if conversations.length === 0}
      <div class="empty-state">
        <MaterialIcon name="mic_none" size={48} />
        <h3>{hasFilters ? "No matching conversations" : "No conversations yet"}</h3>
        <p>{hasFilters ? "Try a different search." : "Start recording to create your first conversation."}</p>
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
        {#each sections as section (section.label)}
          <section class="conversation-section" aria-label={section.label}>
            <h3>{section.label}</h3>
            <div class="conversation-gallery">
              {#each section.conversations as conv (conv.id)}
                <button class="conv-card" onclick={() => openDetail(conv.id)}>
                  <div class="card-heading">
                    <span class="conv-source"><MaterialIcon name={sourceIcon(conv.source)} size={15} /> {sourceLabel(conv.source)}</span>
                    <span class="badge" class:finalized={conv.status === "finalized"} class:recording={conv.status === "recording"} class:processing={conv.status === "processing"}>{statusBadge(conv.status)}</span>
                  </div>
                  <div class="conv-title">{conv.title || "Untitled conversation"}</div>
                  <div class="conv-meta"><span>{formatDate(conv.started_at)}</span><span class="dot">·</span><span>{formatDuration(conv.duration_secs)}</span><span class="dot">·</span><span>{conv.speaker_count} speaker{conv.speaker_count !== 1 ? "s" : ""}</span></div>
                </button>
              {/each}
            </div>
          </section>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .convos { height: 100%; display: flex; flex-direction: column; }
  .filters { display: flex; align-items: center; gap: 0; margin-bottom: 14px; padding: 0; }
  .query-input { position: relative; display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; padding: 0 12px; border: 0; border-bottom: 1px solid var(--border); border-radius: 0; color: var(--text-muted); }
  .query-input:focus-within { border-color: var(--text-muted); }
  .query-input input { min-width: 0; width: 100%; padding: 7px 0; border: 0; outline: 0; background: transparent; color: var(--text); font: inherit; font-size: 12px; }
  .search-examples { position: absolute; left: 34px; right: 12px; top: 7px; height: 17px; overflow: hidden; pointer-events: none; font-size: 12px; color: var(--text-muted); }
  .search-examples span { display: block; height: 17px; animation: search-marquee 9s ease-in-out infinite; }
  @keyframes search-marquee { 0%, 27% { transform: translateY(0); } 33%, 60% { transform: translateY(-17px); } 66%, 93% { transform: translateY(-34px); } 100% { transform: translateY(0); } }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 2px; padding: 4px 0; }
  .conversation-section { padding: 10px 12px 2px; }
  .conversation-section h3 { margin: 0 0 7px; font-size: 11px; font-weight: 600; color: var(--text-muted); text-transform: uppercase; letter-spacing: .06em; }
  .conversation-gallery { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 7px; }
  .conv-card { display: flex; min-width: 0; min-height: 96px; flex-direction: column; gap: 8px; padding: 11px; background: var(--surface); border: 1px solid var(--border); color: var(--text); cursor: pointer; text-align: left; border-radius: 9px; }
  .conv-card:hover { background: var(--hover); border-color: var(--text-muted); }
  .card-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-width: 0; }
  .conv-source { display: flex; align-items: center; gap: 4px; color: var(--text-muted); font-size: 11px; }
  .conv-title { font-size: 13px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .conv-meta { font-size: 11px; color: var(--text-muted); margin-top: auto; display: flex; align-items: center; gap: 4px; white-space: nowrap; overflow: hidden; }
  .dot { opacity: 0.4; }
  .badge {
    flex-shrink: 0; font-size: 10px; padding: 2px 8px; border-radius: 10px;
    background: var(--surface); color: var(--text-muted);
  }
  .badge.finalized { background: #1a3a2a; color: #4ade80; }
  .badge.recording { background: #3a1a1a; color: #f87171; }
  .badge.processing { background: #3a2a1a; color: #fbbf24; }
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
  @media (prefers-reduced-motion: reduce) { .conversation-skeleton span, .search-examples span { animation: none; } .search-examples span:not(:first-child) { display: none; } }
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
