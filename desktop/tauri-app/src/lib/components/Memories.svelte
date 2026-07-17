<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import MemoryGraph from "$lib/components/MemoryGraph.svelte";
  import { chatProviderConfig } from "$lib/chat-provider";
  import {
    askMemory,
    extractKnowledge,
    runDreamCycle,
    searchMemories,
    searchMemorySources,
    type MemoryNode,
    type MemorySearchHit,
    type MemorySource,
  } from "$lib/tauri";

  type GraphApi = { focusNode: (nodeId: string) => void; resetView: () => void };

  type AnyHit = MemorySearchHit | MemoryNode | MemorySource;

  type MemoryMessage =
    | { id: string; role: "user"; text: string }
    | { id: string; role: "assistant"; text: string; results: AnyHit[]; sources?: MemorySource[] };

  let query = $state("");
  let searching = $state(false);
  let messages = $state<MemoryMessage[]>([]);
  let hasSearched = $state(false);
  let dreaming = $state(false);
  let extracting = $state(false);
  let graphApi = $state<GraphApi | null>(null);
  let focusedNodeId = $state<string | null>(null);
  let aiResponse = $state("");
  let aiSources = $state<MemorySource[]>([]);
  let aiLoading = $state(false);
  let liveMatches = $state<MemoryNode[]>([]);

  const recent = $derived(
    app.nodes
      .filter((node) => !["user", "omi"].includes(node.id))
      .slice(0, 18),
  );

  const lowerQuery = $derived(query.trim().toLowerCase());

  const liveFilteredNodes = $derived(
    lowerQuery
      ? app.nodes.filter((node) =>
          !["user", "omi"].includes(node.id) &&
          (node.label.toLowerCase().includes(lowerQuery) ||
           node.node_type.toLowerCase().includes(lowerQuery)),
        )
      : [],
  );

  $effect(() => {
    liveMatches = liveFilteredNodes;
    if (lowerQuery && liveFilteredNodes.length > 0 && liveFilteredNodes.length <= 3) {
      const first = liveFilteredNodes[0];
      if (first && focusedNodeId !== first.id) {
        focusedNodeId = first.id;
        graphApi?.focusNode(first.id);
      }
    } else if (!lowerQuery && focusedNodeId) {
      focusedNodeId = null;
      graphApi?.resetView();
    }
  });

  async function runDream() {
    dreaming = true;
    try {
      const msg = await runDreamCycle();
      showToast(msg);
      await app.refreshGraph();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Dream cycle failed");
    } finally {
      dreaming = false;
    }
  }

  async function extractFromText() {
    const text = query.trim();
    if (!text) return;
    extracting = true;
    try {
      const report = await extractKnowledge(text);
      if (report.entities_added > 0) {
        showToast(`Extracted ${report.entities_added} entities, ${report.relationships_added} relationships`);
        await app.refreshGraph();
      } else {
        showToast("No entities found to extract");
      }
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Extraction failed");
    } finally {
      extracting = false;
    }
  }

  function toneFor(type: string) {
    const key = type.toLowerCase();
    if (key.includes("person") || key.includes("agent") || key.includes("people") || key.includes("contact")) return "bg-[#3b2a32] text-[#ffc4d4]";
    if (key.includes("project") || key.includes("task")) return "bg-[#2a3b2f] text-[#b8f0c8]";
    if (key.includes("tech") || key.includes("feature") || key.includes("concept")) return "bg-[#2a3440] text-[#b7dbff]";
    if (key.includes("email") || key.includes("conversation") || key.includes("meeting")) return "bg-[#3b3424] text-[#ffe0a3]";
    if (key.includes("memory")) return "bg-[#3a2f40] text-[#e6c8ff]";
    if (key.includes("document") || key.includes("file") || key.includes("note")) return "bg-[#2f2a40] text-[#c8b8ff]";
    return "bg-[#2f3338] text-[#d7dde5]";
  }

  function labelFor(item: AnyHit) {
    if ("title" in item) return item.title;
    if ("label" in item) return item.label;
    return "Unknown";
  }

  function typeFor(item: AnyHit) {
    if ("source_type" in item) return item.source_type;
    if ("node_type" in item) return item.node_type;
    return "memory";
  }

  function subtitleFor(item: AnyHit) {
    if ("source" in item && item.source) return item.source;
    if ("body" in item && item.body) return item.body.slice(0, 100);
    if ("snippet" in item && item.snippet) return item.snippet;
    return "";
  }

  function resultKey(item: AnyHit) {
    return item.id;
  }

  async function runSearch(force = false) {
    const text = query.trim();
    if (!text && !force) return;
    hasSearched = true;
    if (!text) {
      focusedNodeId = null;
      aiResponse = "";
      aiLoading = false;
      messages = [{
        id: `a-${Date.now()}`,
        role: "assistant",
        text: recent.length ? "Recent memories from your local graph." : "No memories yet. Chat, scan files, or import notes to build context.",
        results: recent,
      }];
      return;
    }
    searching = true;
    const user: MemoryMessage = { id: `u-${Date.now()}`, role: "user", text };
    messages = [...messages, user];
    query = "";
    try {
      // Use searchMemorySources which searches across gbrain FTS + notes + conversations + files
      const [sources, memoryHits] = await Promise.all([
        searchMemorySources(text, 20).catch(() => [] as MemorySource[]),
        searchMemories(text, 12).catch(() => [] as MemorySearchHit[]),
      ]);

      const fallback = liveMatches.length
        ? liveMatches
        : recent.filter((node) =>
          node.label.toLowerCase().includes(text.toLowerCase()) || node.node_type.toLowerCase().includes(text.toLowerCase()),
        );

      // Convert memory hits to displayable items
      const memoryResults: AnyHit[] = memoryHits.length ? memoryHits : fallback;
      const sourceResults: AnyHit[] = sources;
      const allResults = [...memoryResults, ...sourceResults];

      // Deduplicate by id
      const seen = new Set<string>();
      const deduped = allResults.filter((item) => {
        if (seen.has(item.id)) return false;
        seen.add(item.id);
        return true;
      });

      const sourceCount = sources.length;
      const memoryCount = memoryResults.length;
      messages = [
        ...messages,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          text: deduped.length
            ? `Found ${deduped.length} result${deduped.length === 1 ? "" : "s"} (${memoryCount} memories, ${sourceCount} sources).`
            : `No local matches for "${text}". Try a person, project, company, or note fragment.`,
          results: deduped,
          sources,
        },
      ];
      const firstHit = memoryResults[0];
      if (firstHit && "id" in firstHit) {
        focusedNodeId = firstHit.id;
        graphApi?.focusNode(firstHit.id);
        void fetchAiResponse(text);
      } else if (sources.length > 0) {
        void fetchAiResponse(text);
      } else {
        focusedNodeId = null;
        aiResponse = "";
      }
    } catch {
      messages = [
        ...messages,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          text: "Could not search memories right now.",
          results: [],
        },
      ];
    } finally {
      searching = false;
    }
  }

  async function fetchAiResponse(queryText: string) {
    aiLoading = true;
    aiResponse = "";
    aiSources = [];
    try {
      const config = chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
      if (!config.key) {
        const settingsKey = app.settings.apiKey?.trim();
        if (settingsKey) {
          config.key = settingsKey;
        }
      }
      if (!config.model) {
        config.model = app.settings.chatModel?.trim() || "gpt-4o-mini";
      }
      if (!config.key) {
        aiResponse = "Connect an AI provider in Settings to get insights. You can still search and explore the graph.";
        return;
      }
      const result = await askMemory({ query: queryText, model: config.model, apiKey: config.key, endpoint: config.endpoint || undefined });
      aiResponse = result.answer;
      aiSources = result.sources;
    } catch (e) {
      aiResponse = e instanceof Error ? e.message : "Could not get AI response.";
    } finally {
      aiLoading = false;
    }
  }

  $effect(() => {
    const unlisten = listenGraphUpdated();
    return () => void unlisten.then((fn) => fn?.());
  });

  async function listenGraphUpdated(): Promise<(() => void) | undefined> {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const unlisten = await listen<{ entities_added: number; relationships_added: number }>("graph-updated", () => {
        void app.refreshGraph();
      });
      return unlisten;
    } catch {
      return undefined;
    }
  }
</script>

<div class="relative h-full w-full overflow-hidden">
  <div class="absolute inset-0 z-0">
    <MemoryGraph
      nodes={app.nodes}
      edges={app.edges}
      fullscreen
      {focusedNodeId}
      filterQuery={query}
      onGraphReady={(api) => (graphApi = api)}
    />
  </div>

  <div class="pointer-events-none absolute inset-0 z-10 flex flex-col">
    {#if !hasSearched}
      <div class="pointer-events-auto mx-auto flex max-w-[480px] flex-col items-center justify-center gap-3 px-4 pt-[10vh] text-center">
        <div class="grid h-12 w-12 place-items-center rounded-[14px] bg-[var(--bg-element)] text-[var(--text)]">
          <MaterialIcon name="psychology" size={22} />
        </div>
        <div class="text-[22px] font-semibold tracking-[-0.02em] text-[var(--text)]">Memories</div>
        <p class="m-0 text-[14px] leading-relaxed text-[var(--text-muted)]">
          Search people, companies, projects, and notes from your local knowledge graph.
        </p>
        <div class="flex items-center gap-2 pt-1">
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-full bg-[var(--bg-element)] px-3 py-1.5 text-[11px] font-medium text-[var(--text-soft)] transition-colors hover:bg-[var(--bg-elevated)] hover:text-[var(--text)] disabled:opacity-40"
            onclick={() => void runDream()}
            disabled={dreaming}
            aria-label="Run dream cycle"
            title="Consolidate open loops, link orphans, refresh vectors"
          >
            <MaterialIcon name={dreaming ? "progress_activity" : "auto_awesome"} size={13} />
            {dreaming ? "Dreaming…" : "Dream"}
          </button>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded-full bg-[var(--bg-element)] px-3 py-1.5 text-[11px] font-medium text-[var(--text-soft)] transition-colors hover:bg-[var(--bg-elevated)] hover:text-[var(--text)] disabled:opacity-40"
            onclick={() => void extractFromText()}
            disabled={extracting || !query.trim()}
            aria-label="Extract entities from text"
            title="Extract knowledge graph entities from the search box"
          >
            <MaterialIcon name={extracting ? "progress_activity" : "hub"} size={13} />
            {extracting ? "Extracting…" : "Extract"}
          </button>
        </div>
        {#if app.nodes.length <= 2}
          <p class="m-0 text-[12px] text-[var(--text-muted)] max-w-[360px]">
            Your graph is empty. Chat with the assistant to auto-extract entities, or paste text and click Extract to populate it.
          </p>
        {/if}
      </div>
    {:else}
      <div class="pointer-events-auto mx-auto flex w-full max-w-[760px] flex-1 flex-col gap-3 overflow-auto px-4 pb-28 pt-4">
        {#each messages as message (message.id)}
          {#if message.role === "user"}
            <div class="max-w-[88%] self-end rounded-[14px] bg-[#2a3440] px-3.5 py-3 text-[#dcecff]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[#9ec2ef]">You</div>
              <div class="text-[14px] leading-snug">{message.text}</div>
            </div>
          {:else}
            <div class="max-w-[92%] self-start rounded-[14px] bg-[#2f3338] px-3.5 py-3 text-[var(--text)]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">Memories</div>
              <div class="text-[14px] leading-snug text-[var(--text-soft)]">{message.text}</div>
              {#if message.results.length}
                <div class="mt-2.5 flex flex-col gap-1.5">
                  {#each message.results as item (resultKey(item))}
                    <div class="rounded-[12px] bg-black/20 px-2.5 py-2">
                      <div class="flex items-center gap-2">
                        <span class="rounded-full px-2 py-0.5 text-[10px] font-semibold capitalize {toneFor(typeFor(item))}">{typeFor(item)}</span>
                        <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap text-[13px] text-[var(--text)]">{labelFor(item)}</span>
                        {#if "score" in item && item.score}
                          <span class="text-[10px] text-[var(--text-muted)]">{Math.round((item as { score: number }).score * 100)}%</span>
                        {/if}
                      </div>
                      {#if subtitleFor(item)}
                        <div class="mt-1 line-clamp-2 text-[11px] leading-snug text-[var(--text-muted)]">{subtitleFor(item)}</div>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>

  {#if focusedNodeId && (aiLoading || aiResponse)}
    <div class="pointer-events-auto absolute right-8 top-24 z-20 w-80 rounded-[14px] border border-[var(--border-subtle)] bg-[var(--bg)] p-3 shadow-lg">
      <div class="mb-2 flex items-center justify-between">
        <div class="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--text-soft)]">
          <MaterialIcon name="auto_awesome" size={13} />
          AI Insight
        </div>
        <button
          type="button"
          class="border-0 bg-transparent p-0 text-[var(--text-muted)] cursor-pointer hover:text-[var(--text)]"
          aria-label="Close AI insight"
          onclick={() => { aiResponse = ""; aiLoading = false; aiSources = []; focusedNodeId = null; graphApi?.resetView(); }}
        >
          <MaterialIcon name="close" size={16} />
        </button>
      </div>
      {#if aiLoading}
        <div class="flex items-center gap-2 text-[13px] text-[var(--text-muted)]">
          <MaterialIcon name="progress_activity" size={14} />
          Searching memories and generating answer…
        </div>
      {:else}
        <div class="text-[13px] leading-relaxed text-[var(--text-soft)]">{aiResponse}</div>
        {#if aiSources.length}
          <div class="mt-2.5 border-t border-[var(--border-subtle)] pt-2">
            <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.06em] text-[var(--text-muted)]">Sources ({aiSources.length})</div>
            <div class="flex flex-col gap-1">
              {#each aiSources.slice(0, 6) as source (source.id)}
                <div class="flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                  <span class="rounded px-1 py-0.5 text-[9px] font-semibold uppercase {toneFor(source.source_type)}">{source.source_type}</span>
                  <span class="min-w-0 flex-1 overflow-hidden text-ellipsis whitespace-nowrap">{source.title}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      {/if}
    </div>
  {/if}

  {#if hasSearched && liveMatches.length > 0 && liveMatches.length <= 8}
    <div class="pointer-events-auto absolute bottom-20 left-1/2 z-20 -translate-x-1/2 flex flex-wrap justify-center gap-1.5 max-w-[600px]">
      {#each liveMatches as node (node.id)}
        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-full bg-[var(--bg-element)] px-2.5 py-1 text-[11px] text-[var(--text-soft)] border border-[var(--border-subtle)] cursor-pointer transition-colors hover:bg-[var(--bg-active)] hover:text-[var(--text)] {focusedNodeId === node.id ? 'border-[var(--border-focus)] text-[var(--text)]' : ''}"
          onclick={() => { focusedNodeId = node.id; graphApi?.focusNode(node.id); void fetchAiResponse(node.label); }}
        >
          <span class="h-1.5 w-1.5 rounded-full" style={`background:${node.node_type === 'agent' ? '#7dd3fc' : node.node_type === 'project' ? '#4ade80' : node.node_type === 'memory' ? '#febc2e' : node.node_type === 'feature' ? '#67e8f9' : node.node_type === 'email' ? '#f472b6' : node.node_type === 'conversation' ? '#fb923c' : node.node_type === 'document' ? '#a78bfa' : '#b5b3ad'}`}></span>
          {node.label}
        </button>
      {/each}
    </div>
  {/if}

  <form
    class="pointer-events-auto absolute bottom-4 left-1/2 z-20 w-full max-w-[760px] -translate-x-1/2 overflow-hidden rounded-[14px] bg-[#223041] p-2 px-4"
    onsubmit={(event) => {
      event.preventDefault();
      void runSearch();
    }}
  >
    <div class="rounded-[12px] bg-[#1a2430] px-3.5 py-3">
      <input
        class="w-full border-0 bg-transparent text-[15px] leading-6 text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
        bind:value={query}
        placeholder="Search memories, people, companies, notes, files, conversations…"
        aria-label="Search memories"
        disabled={searching}
      />
    </div>
    <div class="flex h-8 items-center justify-between gap-2 px-1 pt-1">
      <div class="text-[11px] text-[#9db4cf]">{app.nodes.length} local nodes{liveMatches.length ? ` · ${liveMatches.length} matching` : ''} · enter to search</div>
      <button
        type="submit"
        class="inline-flex items-center gap-1 border-0 bg-transparent p-0 text-[12px] text-[#dcecff] cursor-pointer disabled:opacity-40"
        disabled={searching || !query.trim()}
        aria-label="Search memories"
      >
        <MaterialIcon name={searching ? "progress_activity" : "arrow_upward"} size={15} />
        Search
      </button>
    </div>
  </form>
</div>
