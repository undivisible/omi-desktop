<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import MemoryGraph from "$lib/components/MemoryGraph.svelte";
  import { chatProviderConfig } from "$lib/chat-provider";
  import {
    askMemory,
    researchGraph,
    searchLocalEmails,
    searchMemorySources,
    searchWorkspaceFiles,
    type MemorySource,
    type MemoryNode,
    type MemoryEdge,
  } from "$lib/tauri";

  let query = $state("");
  let tab = $state<"results" | "ask" | "map">("results");
  let searching = $state(false);
  let asking = $state(false);
  let answer = $state("");
  let answerModel = $state("");
  let sources = $state<MemorySource[]>([]);
  let nodes = $state<MemoryNode[]>([]);
  let edges = $state<MemoryEdge[]>([]);
  let mapQuery = $state("");

  function iconFor(type: string) {
    switch (type) {
      case "email":
        return "mail";
      case "file":
        return "description";
      case "note":
        return "edit_note";
      case "conversation":
        return "forum";
      case "project":
        return "folder";
      default:
        return "psychology";
    }
  }

  function selectSource(source: MemorySource) {
    if (source.source_type === "note") {
      app.openNotePath = source.id;
      app.screen = "workspace"; app.workspaceView = "notes";
    } else if (source.source_type === "conversation") {
      app.openConversationId = source.id;
      app.screen = "timeline"; app.timelineView = "conversations";
    } else if (source.source_type === "project") {
      app.activeProjectId = source.id.startsWith("project-item-") ? source.id.replace("project-item-", "") : source.id;
      app.screen = "workspace"; app.workspaceView = "projects";
    } else if (source.source_type === "file") {
      void navigator.clipboard?.writeText(source.id);
      showToast("File path copied");
    } else {
      showToast(`Source: ${source.title}`);
    }
  }

  async function runSearch() {
    const text = query.trim();
    if (!text) {
      sources = [];
      return;
    }
    searching = true;
    try {
      const [memory, files, emails] = await Promise.all([
        searchMemorySources(text, 12),
        searchWorkspaceFiles(text, 6).catch(() => [] as MemorySource[]),
        searchLocalEmails(text, 6).catch(() => [] as MemorySource[]),
      ]);
      const merged = new Map<string, MemorySource>();
      for (const source of [...memory, ...files, ...emails]) {
        const existing = merged.get(source.id);
        if (!existing || source.score > existing.score) {
          merged.set(source.id, source);
        }
      }
      sources = [...merged.values()].sort((left, right) => right.score - left.score);
    } finally {
      searching = false;
    }
  }

  async function runAsk() {
    const text = query.trim();
    if (!text) return;
    asking = true;
    answer = "";
    answerModel = "";
    try {
      const config = chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
      if (!config.model || !config.key) {
        showToast("Choose a chat provider with an API key in Settings");
        return;
      }
      const result = await askMemory({ query: text, model: config.model, apiKey: config.key, endpoint: config.endpoint });
      answer = result.answer;
      answerModel = result.model;
      sources = result.sources;
      tab = "ask";
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Ask failed");
    } finally {
      asking = false;
    }
  }

  async function runMap() {
    const text = mapQuery.trim() || query.trim();
    if (!text) return;
    try {
      const graph = await researchGraph(text, 40);
      nodes = graph[0];
      edges = graph[1];
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not load research map");
    }
  }

  $effect(() => {
    if (tab === "map") {
      void runMap();
    }
  });
</script>

<div class="research-shell">
  <div class="research-header">
    <h1>Research</h1>
    <div class="research-tabs">
      <button type="button" class:active={tab === "results"} onclick={() => (tab = "results")}>
        <MaterialIcon name="search" size={16} /> Results
      </button>
      <button type="button" class:active={tab === "ask"} onclick={() => (tab = "ask")}>
        <MaterialIcon name="auto_awesome" size={16} /> Ask
      </button>
      <button type="button" class:active={tab === "map"} onclick={() => (tab = "map")}>
        <MaterialIcon name="hub" size={16} /> Map
      </button>
    </div>
  </div>

  <div class="research-query">
    <MaterialIcon name="search" size={18} />
    <input
      bind:value={query}
      placeholder="Search memories, notes, files, and emails…"
      aria-label="Research query"
      onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); void runSearch(); } }}
    />
    <button type="button" class="search-action" onclick={() => void runSearch()} disabled={searching || !query.trim()}>
      <MaterialIcon name={searching ? "progress_activity" : "search"} size={16} />
      Search
    </button>
    <button type="button" class="ask-action" onclick={() => void runAsk()} disabled={asking || !query.trim()}>
      <MaterialIcon name={asking ? "progress_activity" : "auto_awesome"} size={16} />
      Ask
    </button>
  </div>

  {#if tab === "results"}
    <div class="research-results">
      {#if !sources.length && !searching}
        <p class="empty">Search everything in your local workspace.</p>
      {:else}
        {#each sources as source (source.id)}
          <button type="button" class="source-card" onclick={() => selectSource(source)}>
            <div class="source-header">
              <MaterialIcon name={iconFor(source.source_type)} size={16} />
              <span class="source-title">{source.title}</span>
              <span class="source-type">{source.source_type}</span>
              {#if source.score}<span class="source-score">{Math.round(source.score * 100)}%</span>{/if}
            </div>
            <div class="source-body">{source.body}</div>
            <div class="source-id">{source.id}</div>
          </button>
        {/each}
      {/if}
    </div>
  {:else if tab === "ask"}
    <div class="research-ask">
      {#if answer}
        <div class="answer">{answer}</div>
        {#if answerModel}<div class="answer-model">{answerModel}</div>{/if}
      {:else if asking}
        <div class="empty">Thinking…</div>
      {:else}
        <div class="empty">Ask a question and Omi will answer from your sources.</div>
      {/if}
      {#if sources.length}
        <div class="answer-sources">
          <h3>Sources</h3>
          {#each sources as source (source.id)}
            <button type="button" class="source-chip" onclick={() => selectSource(source)}>
              <MaterialIcon name={iconFor(source.source_type)} size={14} />
              {source.title}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {:else if tab === "map"}
    <div class="research-map">
      <div class="map-search">
        <input
          bind:value={mapQuery}
          placeholder="Filter the research map…"
          aria-label="Map filter"
        />
        <button type="button" onclick={() => void runMap()}>Update</button>
      </div>
      <div class="map-canvas">
        <MemoryGraph {nodes} {edges} />
      </div>
    </div>
  {/if}
</div>

<style>
  .research-shell { display: flex; flex-direction: column; height: 100%; min-height: 0; padding: 24px; background: var(--bg); color: var(--text); }
  .research-header { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 16px; }
  .research-header h1 { margin: 0; font-size: 22px; font-weight: 700; letter-spacing: -0.02em; }
  .research-tabs { display: flex; gap: 4px; padding: 3px; background: var(--bg-element); border-radius: 8px; }
  .research-tabs button { display: flex; align-items: center; gap: 5px; border: 0; padding: 6px 10px; background: transparent; color: var(--text-muted); font-size: 12px; font-weight: 600; cursor: pointer; border-radius: 6px; }
  .research-tabs button.active { background: var(--bg-active); color: var(--text); }
  .research-query { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--bg-element); border-radius: 12px; margin-bottom: 16px; }
  .research-query input { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--text); font-size: 15px; outline: 0; }
  .research-query button { display: flex; align-items: center; gap: 5px; border: 0; padding: 6px 10px; border-radius: 8px; font-size: 12px; font-weight: 600; cursor: pointer; }
  .search-action { background: var(--bg-active); color: var(--text); }
  .ask-action { background: var(--text); color: var(--bg); }
  .research-query button:disabled { opacity: 0.5; cursor: default; }
  .research-results { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 8px; }
  .source-card { text-align: left; border: 1px solid var(--border-subtle); border-radius: 12px; padding: 12px; background: var(--bg-elevated); color: var(--text); cursor: pointer; }
  .source-card:hover { border-color: var(--border-strong); }
  .source-header { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .source-title { flex: 1; min-width: 0; font-weight: 600; font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .source-type { font-size: 10px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--text-muted); padding: 2px 6px; background: var(--bg-active); border-radius: 4px; }
  .source-score { font-size: 11px; color: var(--text-muted); }
  .source-body { font-size: 12px; line-height: 1.5; color: var(--text-soft); margin-bottom: 6px; }
  .source-id { font-size: 11px; color: var(--text-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .empty { color: var(--text-muted); font-size: 13px; padding: 24px; text-align: center; }
  .research-ask { flex: 1; min-height: 0; overflow: auto; }
  .answer { white-space: pre-wrap; font-size: 14px; line-height: 1.65; padding: 16px; background: var(--bg-elevated); border-radius: 12px; margin-bottom: 12px; }
  .answer-model { font-size: 11px; color: var(--text-muted); text-align: right; margin-bottom: 16px; }
  .answer-sources h3 { margin: 0 0 8px; font-size: 12px; text-transform: uppercase; color: var(--text-muted); letter-spacing: 0.05em; }
  .source-chip { display: inline-flex; align-items: center; gap: 4px; margin: 0 6px 6px 0; padding: 5px 8px; border: 1px solid var(--border-subtle); border-radius: 20px; background: var(--bg-element); color: var(--text); font-size: 12px; cursor: pointer; }
  .source-chip:hover { background: var(--bg-hover); }
  .research-map { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 12px; }
  .map-search { display: flex; gap: 8px; }
  .map-search input { flex: 1; border: 0; background: var(--bg-element); color: var(--text); padding: 8px 10px; border-radius: 8px; outline: 0; }
  .map-search button { border: 0; padding: 6px 12px; border-radius: 8px; background: var(--bg-active); color: var(--text); font-size: 12px; cursor: pointer; }
  .map-canvas { flex: 1; min-height: 0; border: 1px solid var(--border-subtle); border-radius: 12px; overflow: hidden; }
</style>
