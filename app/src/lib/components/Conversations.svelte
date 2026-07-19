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
    createActiveMeetingAction,
    createActiveMeetingRecord,
    meetingCaptureFrame,
    meetingStart,
    meetingStop,
    listMeetingRecords,
    type MeetingInsight,
    type MeetingRecord,
  } from "$lib/tauri";
  import {
    applyMeetingTranscript,
    emptyMeetingTranscript,
    meetingTranscriptText,
    type MeetingTranscript,
    type TranscriptChunk,
  } from "$lib/meeting-transcript";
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
  let searchHints = $state(defaultConversationSearchHints);
  let generatedHints = false;
  let hintGeneratedAt = 0;
  const HINT_COOLDOWN_MS = 60_000;
  let hintTimer: ReturnType<typeof setTimeout> | undefined;
  const hasFilters = $derived(Boolean(app.globalSearchQuery.trim()));
  const sections = $derived(groupConversations(conversations));

  let meetingReadyUnlisten: (() => void) | undefined;

  let meetingActive = $state(false);
  let meetingPhase = $state<"idle" | "live" | "wrapping-up">("idle");
  let meetingTitle = $state("");
  let meetingElapsed = $state(0);
  let meetingPrompt = $state("");
  let meetingInsights = $state<MeetingInsight[]>([]);
  let meetingNote = $state("");
  let meetingAction = $state("");
  let meetingTranscript = $state<MeetingTranscript>(emptyMeetingTranscript());
  let meetingStartedAt = $state<number | null>(null);
  let meetingRecords = $state<MeetingRecord[]>([]);
  let wrapUpTimer: ReturnType<typeof setTimeout> | null = null;
  let unlistenPrompt: (() => void) | undefined;
  let unlistenStopped: (() => void) | undefined;
  let unlistenTranscript: (() => void) | undefined;

  onMount(() => {
    void refresh();
    void listen("meeting-conversation-ready", () => {
      void refresh();
      if (selectedId && detailConv) {
        void openDetail(selectedId);
      }
    }).then((unlisten) => { meetingReadyUnlisten = unlisten; });

    void listen<MeetingInsight>("meeting-insight", (event) => { meetingPrompt = event.payload.text; meetingInsights = [event.payload, ...meetingInsights].slice(0, 3); }).then((stop) => { unlistenPrompt = stop; });
    void listen("meeting-stopped", () => { meetingActive = false; meetingPrompt = ""; meetingTranscript = emptyMeetingTranscript(); if (meetingPhase === "live") beginWrapUp(); }).then((stop) => { unlistenStopped = stop; });
    void listen<TranscriptChunk>("stt-transcript", (event) => {
      if (meetingActive) meetingTranscript = applyMeetingTranscript(meetingTranscript, event.payload);
    }).then((stop) => { unlistenTranscript = stop; });
  });
  onDestroy(() => {
    if (meetingReadyUnlisten) meetingReadyUnlisten();
    unlistenPrompt?.();
    unlistenStopped?.();
    unlistenTranscript?.();
  });

  $effect(() => {
    if (!app.nodes.length) return;
    if (hintTimer) clearTimeout(hintTimer);
    hintTimer = window.setTimeout(() => void generateSearchHints(), 1500);
    return () => { if (hintTimer) { clearTimeout(hintTimer); hintTimer = undefined; } };
  });

  $effect(() => {
    app.conversationSearchHints = searchHints;
  });

  $effect(() => {
    if (app.screen === "timeline" && app.timelineView === "conversations") {
      app.globalSearchQuery;
      void refresh();
    }
  });

  $effect(() => {
    if (meetingPhase !== "live") return;
    const started = meetingStartedAt ?? Date.now();
    const timer = setInterval(() => {
      meetingElapsed = Math.max(0, Math.floor((Date.now() - started) / 1000));
    }, 1000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (app.startMeetingRequested && app.screen === "timeline" && app.timelineView === "conversations") {
      app.startMeetingRequested = false;
      if (!meetingActive) void startMeeting();
    }
  });

  $effect(() => {
    const final = meetingTranscript.finalText;
    if (!meetingTitle.trim() && final.trim()) {
      const first = final.trim().split(/[.!?]/)[0].trim();
      meetingTitle = first.slice(0, 60) || first;
    }
  });

  async function refresh() {
    loading = true;
    try {
      conversations = hasFilters
        ? await searchConversations(app.globalSearchQuery.trim(), undefined, 50)
        : await listConversations(50);
    } catch {}
    loading = false;
  }

  function clearFilters() {
    app.globalSearchQuery = "";
    void refresh();
  }

  async function generateSearchHints() {
    if (!app.nodes.length) return;
    if (generatedHints && Date.now() - hintGeneratedAt < HINT_COOLDOWN_MS) return;
    generatedHints = true;
    hintGeneratedAt = Date.now();
    const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels, "conversations");
    if (!provider || !model || (!key && provider !== "grok" && provider !== "device")) return;
    try {
      const labels = app.nodes.slice(0, 24).map((node) => node.label).join(", ");
      const result = await chatCompletion({
        threadId: "conversation-search-hints",
        messages: [{ role: "user", content: `Create three concise natural-language searches for this user's conversations, based only on these local context labels: ${labels}. Return one search per line, no numbering.` }],
        model,
        apiKey: key,
        endpoint,
        engine: app.settings.engine ?? "direct",
        provider,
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
    if (s < 60) return `${Math.round(s)}s`;
    return `${Math.floor(s / 60)}m ${Math.round(s % 60)}s`;
  }

  function formatTime(iso: string): string {
    if (!iso) return "";
    try { return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }); } catch { return ""; }
  }

  function beginWrapUp() {
    meetingPhase = "wrapping-up";
    meetingStartedAt = null;
    meetingElapsed = 0;
    if (wrapUpTimer) clearTimeout(wrapUpTimer);
    wrapUpTimer = setTimeout(() => { meetingPhase = "idle"; wrapUpTimer = null; }, 3000);
  }

  async function startMeeting() {
    if (meetingActive) return;
    const apiKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
    if (!apiKey) {
      showToast("Add a Deepgram key in Settings → Providers.");
      return;
    }
    try {
      await meetingStart(apiKey, meetingTitle.trim(), app.settings.systemAudioCaptureMode, app.settings.vadGate);
      meetingActive = true;
      meetingPhase = "live";
      meetingStartedAt = Date.now();
      meetingElapsed = 0;
      meetingInsights = [];
      meetingTranscript = emptyMeetingTranscript();
      showToast("Meeting mode started");
      await refresh();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting mode failed");
    }
  }

  async function stopMeeting() {
    if (!meetingActive) return;
    await meetingStop();
    meetingActive = false;
    meetingPrompt = "";
    meetingTranscript = emptyMeetingTranscript();
    beginWrapUp();
    await refresh();
  }

  async function toggleMeeting() {
    if (meetingActive) {
      await stopMeeting();
    } else {
      await startMeeting();
    }
  }

  async function addMeetingRecord(kind: "note" | "decision", text = meetingNote) {
    const value = text.trim();
    if (!value) return;
    try {
      await createActiveMeetingRecord(kind, value);
      meetingNote = "";
      showToast(kind === "decision" ? "Decision saved" : "Meeting note saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting note failed");
    }
  }

  async function addMeetingAction(text = meetingAction) {
    const value = text.trim();
    if (!value) return;
    try {
      await createActiveMeetingAction(value);
      meetingAction = "";
      await refresh();
      showToast("Meeting action saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting action failed");
    }
  }

  async function sampleMeetingFrame() {
    try {
      const result = await meetingCaptureFrame(meetingTitle.trim() || "Meeting", app.settings.rewindRetentionDays);
      if (result.persisted) await refresh();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting frame failed");
    }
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
  {#if meetingActive || meetingPhase === "wrapping-up"}
    <section class="meeting-chat">
      <div class="meeting-lifecycle" data-phase={meetingPhase}>
        {#if meetingPhase === "live"}
          <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon live" />
          <span class="lc-label">Live</span>
          <span class="lc-timer">{formatDuration(meetingElapsed)}</span>
        {:else if meetingPhase === "wrapping-up"}
          <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon wrapping" />
          <span class="lc-label">Wrapping up…</span>
        {:else}
          <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon idle" />
          <span class="lc-label">Ready</span>
        {/if}
      </div>
      <div class="meeting-thread">
        {#if meetingPhase === "wrapping-up"}
          <div class="bubble omi">
            <div class="who">Saved</div>
            <div class="text">Meeting saved. Notes, decisions, and actions are in your history.</div>
          </div>
        {/if}
        {#if meetingActive || meetingPrompt}
          {#if meetingTitle.trim()}
            <div class="bubble you">
              <div class="who">You</div>
              <div class="text">{meetingTitle.trim()}</div>
            </div>
          {/if}
          {#if meetingActive}
            <div class="bubble omi">
              <div class="who">Meeting</div>
              <div class="text">{meetingTranscriptText(meetingTranscript) || "Listening for speech…"}</div>
            </div>
          {/if}
          {#if meetingPrompt}
            <div class="bubble omi">
              <div class="who">Insight</div>
              <div class="text">{meetingPrompt}</div>
            </div>
          {/if}
        {:else}
          <div class="meeting-empty">
            <strong>Start a meeting to capture notes, decisions, and actions.</strong>
          </div>
        {/if}
      </div>

      <form
        class="meeting-composer"
        onsubmit={(event) => {
          event.preventDefault();
          void toggleMeeting();
        }}
      >
        <div class="meeting-toolbar">
          <div class="meeting-actions">
            <button type="submit" class="text-btn transition-all duration-200" class:recording={meetingActive}>
              <MaterialIcon name={meetingActive ? "stop" : "mic"} size={14} />
              {meetingActive ? "Stop" : "Start"}
            </button>
            {#if meetingActive}
              <button type="button" class="text-btn transition-all duration-200" onclick={() => void sampleMeetingFrame()}><MaterialIcon name="photo_camera" size={14} /></button>
            {/if}
          </div>
        </div>
      </form>

      {#if meetingActive}
        <div class="meeting-capture">
          <form class="compact-form" onsubmit={(event) => { event.preventDefault(); void addMeetingRecord("note"); }}><input bind:value={meetingNote} placeholder="Capture a note or decision…" aria-label="Meeting note" /><button type="submit" class="ghost xs transition-all duration-200">Note</button><button type="button" class="ghost xs transition-all duration-200" onclick={() => void addMeetingRecord("decision")}>Decision</button></form>
          <form class="compact-form" onsubmit={(event) => { event.preventDefault(); void addMeetingAction(); }}><input bind:value={meetingAction} placeholder="Capture an action…" aria-label="Meeting action" /><button type="submit" class="ghost xs transition-all duration-200">Action</button></form>
        </div>
        {#if meetingInsights.length}<div class="meeting-insights">{#each meetingInsights as insight, index (`${insight.kind}-${index}`)}<button type="button" class="ghost xs transition-all duration-200" onclick={() => insight.kind === "action" ? void addMeetingAction(insight.source_text) : void addMeetingRecord(insight.kind === "decision" ? "decision" : "note", insight.source_text)}>{insight.text}</button>{/each}</div>{/if}
      {/if}
    </section>
  {/if}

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
    {#if hasFilters}
      <div class="flex items-center justify-between gap-3 px-3 py-2">
        <span class="text-text-muted text-xs">Filtering by “{app.globalSearchQuery}”</span>
        <button type="button" class="ghost xs" onclick={clearFilters}>Clear</button>
      </div>
    {/if}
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

  .meeting-chat { display: grid; gap: 10px; padding: 8px 12px; border-bottom: 1px solid var(--border-subtle); background: var(--bg-element); }
  .meeting-lifecycle { display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 12px; border-radius: 999px; background: #3b2a32; color: #ffd7e3; font-size: 11px; width: fit-content; }
  :global(.lc-icon) { display: inline-flex; flex: 0 0 auto; }
  :global(.lc-icon.idle) { color: #8a8a8a; }
  :global(.lc-icon.live) { color: #ff5a5a; animation: lc-pulse 1s ease-in-out infinite alternate; }
  :global(.lc-icon.wrapping) { color: #f5a623; }
  .lc-label { font-weight: 600; letter-spacing: .02em; }
  .lc-timer { margin-left: 2px; color: #efb7c8; font-variant-numeric: tabular-nums; }
  @keyframes lc-pulse { from { opacity: .45; transform: scale(.8); } to { opacity: 1; transform: scale(1); } }
  .meeting-thread { display: flex; min-height: 140px; max-height: 220px; flex-direction: column; gap: 8px; overflow: auto; }
  .meeting-empty { margin: auto; max-width: 420px; text-align: center; color: var(--text-muted); }
  .meeting-empty strong { display: block; margin-bottom: 4px; color: var(--text); font-size: 14px; }
  .bubble { max-width: 88%; border-radius: 14px; padding: 10px 12px; font-size: 13px; line-height: 1.4; }
  .bubble.you { align-self: flex-end; background: #3b2a32; color: #ffd7e3; }
  .bubble.omi { align-self: flex-start; background: #2f3338; color: var(--text); }
  .who { margin-bottom: 4px; font-size: 10px; font-weight: 600; letter-spacing: .08em; text-transform: uppercase; color: var(--text-muted); }
  .meeting-composer { overflow: hidden; border-radius: 14px; background: #3b2a32; padding: 8px; }
  .meeting-toolbar { display: flex; align-items: center; justify-content: flex-end; gap: 8px; min-height: 32px; padding: 4px 4px 0; }
  .meeting-actions { display: flex; align-items: center; gap: 10px; }
  .text-btn { display: inline-flex; align-items: center; gap: 4px; border: 0; background: transparent; color: #ffd7e3; font: inherit; font-size: 12px; cursor: pointer; }
  .text-btn:disabled { opacity: .4; cursor: default; }
  .meeting-capture, .meeting-insights { display: flex; align-items: center; gap: 6px; width: 100%; font-size: 11px; color: var(--text-muted); flex-wrap: wrap; }
  .meeting-capture .compact-form { flex: 1; min-width: 220px; }
  .recording { color: #ff9aa8; }
  .compact-form { display: flex; gap: 8px; }
  .compact-form input { min-width: 0; flex: 1; background: var(--bg-element); border: 0; border-radius: 4px; color: var(--text); padding: 5px 7px; }
</style>
