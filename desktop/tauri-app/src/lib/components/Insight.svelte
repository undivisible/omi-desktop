<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { showToast } from "$lib/app.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import {
    listInsights,
    dismissInsight,
    markInsightRead,
    markAllInsightsRead,
    deleteInsight,
    clearAllInsights,
    getInsightStats,
    analyzeInsights,
    analyzeInsightsAi,
    exportInsightsCsv,
    type Insight,
  } from "$lib/tauri";
  import { onMount } from "svelte";

  let insights = $state<Insight[]>([]);
  let loading = $state(true);
  let selectedCategory = $state<string | null>(null);
  let searchText = $state("");
  let showDismissed = $state(false);
  let selectedInsight = $state<Insight | null>(null);
  let totalCount = $state(0);
  let unreadCount = $state(0);
  let showJson = $state(false);
  let aiAnalyzing = $state(false);

  const CATEGORIES = ["Productivity", "Health", "Communication", "Learning", "Work patterns", "Other"];
  const CATEGORY_ICONS: Record<string, string> = {
    productivity: "trending_up",
    health: "favorite",
    communication: "forum",
    learning: "menu_book",
    "work patterns": "work",
    other: "lightbulb",
  };

  onMount(async () => {
    try {
      insights = await listInsights();
      const stats = await getInsightStats();
      totalCount = stats[0];
      unreadCount = stats[1];
    } catch { insights = []; }
    loading = false;
  });

  function reloadInsights() {
    listInsights().then((i) => { insights = i; });
    getInsightStats().then((s) => { totalCount = s[0]; unreadCount = s[1]; });
  }

  // Listen for AI insight completion events
  $effect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    (async () => {
      try {
        const { listen } = await import("@tauri-apps/api/event");
        unlisten = await listen("insights-updated", () => reloadInsights());
        if (cancelled) unlisten?.();
      } catch { /* non-tauri env */ }
    })();
    return () => { cancelled = true; unlisten?.(); };
  });

  const filtered = $derived.by(() => {
    let result = insights.filter((i) => showDismissed || !i.is_dismissed);
    if (selectedCategory) {
      result = result.filter((i) => i.category === selectedCategory);
    }
    if (searchText) {
      const q = searchText.toLowerCase();
      result = result.filter(
        (i) =>
          i.insight.toLowerCase().includes(q) ||
          i.context_summary.toLowerCase().includes(q) ||
          i.current_activity.toLowerCase().includes(q)
      );
    }
    return result;
  });

  function categoryIcon(cat: string): string {
    return CATEGORY_ICONS[cat] || "lightbulb";
  }

  async function exportCsv() {
    const destination = await save({
      defaultPath: "omi-insights.csv",
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!destination) return;
    const [path, size] = await exportInsightsCsv(destination);
    showToast(`Exported ${size}B to ${path}`);
  }

  async function handleDismiss(id: string) {
    await dismissInsight(id);
    reloadInsights();
  }

  async function handleRead(id: string) {
    await markInsightRead(id);
    reloadInsights();
  }

  async function handleDelete(id: string) {
    await deleteInsight(id);
    reloadInsights();
  }

  async function handleMarkAllRead() {
    await markAllInsightsRead();
    reloadInsights();
  }

  async function handleClearAll() {
    await clearAllInsights();
    reloadInsights();
  }

  function formatDate(dateStr: string): string {
    try {
      const d = new Date(dateStr);
      const now = new Date();
      const diff = now.getTime() - d.getTime();
      const mins = Math.floor(diff / 60000);
      if (mins < 1) return "just now";
      if (mins < 60) return `${mins}m ago`;
      const hours = Math.floor(mins / 60);
      if (hours < 24) return `${hours}h ago`;
      const days = Math.floor(hours / 24);
      return `${days}d ago`;
    } catch {
      return dateStr;
    }
  }

  function catColor(cat: string): string {
    const map: Record<string, string> = {
      productivity: "#4ade80",
      health: "#f87171",
      communication: "#60a5fa",
      learning: "#fbbf24",
      "work patterns": "#a78bfa",
      other: "#b5b3ad",
    };
    return map[cat] || "#b5b3ad";
  }
</script>

<div class="flex h-full flex-col gap-2.5 py-1">
  <!-- Header -->
  <div class="flex items-start justify-between">
    <div class="flex items-baseline gap-3">
      <h2 class="m-0 text-lg font-semibold">Insights</h2>
      <div class="flex items-center gap-2">
        <span class="text-xs text-[var(--text-muted)]">{totalCount} insights</span>
        {#if unreadCount > 0}
          <span class="rounded bg-[var(--accent)] px-2 py-0.5 text-[11px] font-medium text-[var(--bg)]">{unreadCount} new</span>
        {/if}
      </div>
    </div>
    <div class="flex items-center gap-1.5">
        <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={async () => { try { const n = await analyzeInsights(); reloadInsights(); showToast(`Generated ${n} insights`); } catch(e) { showToast(e instanceof Error ? e.message : 'Analysis failed'); } }} title="Statistical analysis">
          <MaterialIcon name="analytics" size={14} />
          <span>Stats</span>
        </button>
        <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)] disabled:opacity-40" onclick={async () => { aiAnalyzing = true; try { const n = await analyzeInsightsAi(); reloadInsights(); showToast(n > 0 ? `AI generated ${n} insights` : 'No new insights from AI'); } catch(e) { showToast(e instanceof Error ? e.message : 'AI analysis failed'); } finally { aiAnalyzing = false; } }} disabled={aiAnalyzing} title="AI-powered analysis using your configured LLM">
          <MaterialIcon name={aiAnalyzing ? "progress_activity" : "auto_awesome"} size={14} />
          <span>{aiAnalyzing ? "Analyzing…" : "AI Analyze"}</span>
        </button>
      {#if unreadCount > 0}
        <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={handleMarkAllRead}>
          <MaterialIcon name="check_circle" size={14} />
          <span>Mark All Read</span>
        </button>
      {/if}
      <div class="flex gap-0.5">
        <button type="button" class="inline-flex items-center rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => void exportCsv().catch((error) => showToast(error instanceof Error ? error.message : "Export failed"))} title="Export CSV">
          <MaterialIcon name="file_download" size={14} />
        </button>
        <button type="button" class="inline-flex items-center rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => showJson = !showJson} title="Toggle JSON view">
          <MaterialIcon name="code" size={14} />
        </button>
        <button type="button" class="inline-flex items-center rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => {
          if (confirm("Clear all insight history? This cannot be undone.")) handleClearAll();
        }} title="Clear all">
          <MaterialIcon name="delete_sweep" size={14} />
        </button>
      </div>
    </div>
  </div>

  <!-- Search -->
  <div class="flex items-center gap-2 rounded-lg bg-[var(--bg-secondary)] px-3 py-2">
    <MaterialIcon name="search" size={16} />
    <input class="min-w-0 flex-1 border-0 bg-transparent text-[13px] text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]" type="text" placeholder="Search insights..." bind:value={searchText} />
    {#if searchText}
      <button type="button" class="inline-flex items-center rounded border-0 bg-transparent px-2 py-[5px] text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => searchText = ""}>
        <MaterialIcon name="close" size={14} />
      </button>
    {/if}
  </div>

  <!-- Category tabs -->
  <div class="flex gap-1.5 overflow-x-auto py-0.5">
    <button type="button" class={`inline-flex shrink-0 items-center gap-1 rounded-md border-0 px-2.5 py-[5px] text-xs ${selectedCategory === null ? "bg-[var(--accent)]/20 font-medium text-[var(--text)]" : "bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-secondary)]"}`} onclick={() => selectedCategory = null}>
      <span>All</span>
      <span class="rounded-full bg-[var(--bg-tertiary)] px-1.5 py-px text-[10px]">{insights.length}</span>
    </button>
    {#each CATEGORIES as cat (cat)}
      {@const key = cat.toLowerCase()}
      {@const count = insights.filter((i) => i.category === key).length}
      <button type="button" class={`inline-flex shrink-0 items-center gap-1 rounded-md border-0 px-2.5 py-[5px] text-xs ${selectedCategory === key ? "bg-[var(--accent)]/20 font-medium text-[var(--text)]" : "bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-secondary)]"}`} onclick={() => selectedCategory = key}>
        <MaterialIcon name={categoryIcon(key)} size={12} />
        <span>{cat}</span>
        {#if count > 0}
          <span class="rounded-full bg-[var(--bg-tertiary)] px-1.5 py-px text-[10px]">{count}</span>
        {/if}
      </button>
    {/each}
  </div>

  <!-- Content -->
  {#if loading}
    <div class="grid gap-2.5 p-5" role="status" aria-live="polite" aria-label="Loading insights">
      <span class="h-12 animate-pulse rounded-[10px] bg-[var(--bg-secondary)]"></span>
      <span class="h-12 w-4/5 animate-pulse rounded-[10px] bg-[var(--bg-secondary)]"></span>
      <span class="h-12 w-3/5 animate-pulse rounded-[10px] bg-[var(--bg-secondary)]"></span>
    </div>
  {:else if filtered.length === 0 && insights.length === 0}
    <div class="flex flex-col items-center justify-center gap-2 p-5 text-center">
      <MaterialIcon name="auto_awesome" size={48} />
      <h3 class="m-0 text-lg">No Insights Yet</h3>
      <p class="m-0 max-w-[420px] text-[13px] text-[var(--text-muted)]">Click <strong>AI Analyze</strong> above to generate contextual insights from your workspace, conversations, tasks, and knowledge graph.</p>
    </div>
  {:else if filtered.length === 0}
    <div class="flex flex-col items-center justify-center gap-2 p-5 text-center">
      <MaterialIcon name="search_off" size={36} />
      <h3 class="m-0 text-lg">No Results</h3>
      <p class="m-0 max-w-[420px] text-[13px] text-[var(--text-muted)]">Try a different search or filter.</p>
      {#if selectedCategory || searchText}
        <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-transparent px-2 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => { selectedCategory = null; searchText = ""; }}>
          Clear Filters
        </button>
      {/if}
    </div>
  {:else}
    <div class="flex flex-1 flex-col gap-1.5 overflow-y-auto">
      {#each filtered as ins (ins.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class={`group flex items-start gap-2.5 rounded-[10px] bg-[var(--bg-secondary)] px-3 py-2.5 text-left ${ins.is_dismissed ? "opacity-50" : "hover:bg-[var(--bg-tertiary)]"}`}
          role="button"
          tabindex="0"
          onclick={async () => {
            if (!ins.is_read) await handleRead(ins.id);
            selectedInsight = ins;
          }}
        >
          <div class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full" style="background: {catColor(ins.category)}20; color: {catColor(ins.category)}">
            <MaterialIcon name={categoryIcon(ins.category)} size={16} />
          </div>
          <div class="flex min-w-0 flex-1 flex-col gap-1">
            <div class="flex items-start gap-1.5">
              {#if !ins.is_read}
                <span class="mt-[5px] h-[7px] w-[7px] shrink-0 rounded-full bg-[var(--accent)]"></span>
              {/if}
              <span class="line-clamp-2 text-[13px] leading-[1.4]">{ins.insight}</span>
            </div>
            <div class="flex items-center gap-2.5 text-[10px] text-[var(--text-muted)]">
              <span class="flex items-center gap-0.5"><MaterialIcon name="circle" size={8} /> {ins.source_app}</span>
              {#if ins.source_app === "ai_analysis"}
                <span class="flex items-center gap-0.5 text-[var(--accent)]"><MaterialIcon name="auto_awesome" size={10} /> AI</span>
              {/if}
              <span class="flex items-center gap-0.5"><MaterialIcon name="signal_cellular_alt" size={10} /> {Math.round(ins.confidence * 100)}%</span>
              <span>{formatDate(ins.created_at)}</span>
            </div>
          </div>
          <div class="flex shrink-0 gap-0.5 opacity-0 group-hover:opacity-100">
            <button type="button" class="inline-flex items-center rounded border-0 bg-transparent p-1 text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={(e) => { e.stopPropagation(); handleDismiss(ins.id); }} title="Dismiss">
              <MaterialIcon name="visibility_off" size={14} />
            </button>
            <button type="button" class="inline-flex items-center rounded border-0 bg-transparent p-1 text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={(e) => { e.stopPropagation(); handleDelete(ins.id); }} title="Delete">
              <MaterialIcon name="delete" size={14} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<!-- Detail modal -->
{#if selectedInsight}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="fixed inset-0 z-[1000] flex items-center justify-center bg-black/50" role="dialog" aria-label="Insight detail" tabindex="-1" onclick={(event) => { if (event.target === event.currentTarget) selectedInsight = null; }}>
    <div class="flex max-h-[80vh] w-[440px] flex-col gap-4 overflow-y-auto rounded-xl bg-[var(--bg)] p-6">
      <div class="flex items-center justify-between">
        <span class="flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium" style="color: {catColor(selectedInsight.category)}; background: {catColor(selectedInsight.category)}20">
          <MaterialIcon name={categoryIcon(selectedInsight.category)} size={14} />
          {selectedInsight.category}
        </span>
        <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-transparent px-2 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--bg-tertiary)] hover:text-[var(--text)]" onclick={() => selectedInsight = null}>
          <MaterialIcon name="close" size={20} />
        </button>
      </div>

      <div class="text-base font-medium leading-normal">{selectedInsight.insight}</div>

      {#if selectedInsight.reasoning}
        <div class="flex flex-col gap-1.5 rounded-lg bg-[var(--bg-secondary)] p-3">
          <span class="text-[11px] font-semibold uppercase text-[var(--text-muted)]">Why this insight?</span>
          <p class="m-0 text-[13px]">{selectedInsight.reasoning}</p>
        </div>
      {/if}

      <div class="flex flex-col gap-1.5 rounded-lg bg-[var(--bg-secondary)] p-3">
        <span class="text-[11px] font-semibold uppercase text-[var(--text-muted)]">Context</span>
        <div class="flex items-center gap-1.5 text-[13px]"><MaterialIcon name="circle" size={12} /> {selectedInsight.source_app}</div>
        <div class="flex items-center gap-1.5 text-[13px]"><MaterialIcon name="directions_walk" size={12} /> {selectedInsight.current_activity || "Unknown"}</div>
        <div class="flex items-center gap-1.5 text-[13px]"><MaterialIcon name="description" size={12} /> {selectedInsight.context_summary || "No context summary"}</div>
      </div>

      <div class="flex justify-between text-[11px] text-[var(--text-muted)]">
        <span class="flex items-center gap-1"><MaterialIcon name="signal_cellular_alt" size={11} /> {Math.round(selectedInsight.confidence * 100)}% confidence</span>
        <span>{formatDate(selectedInsight.created_at)}</span>
      </div>
    </div>
  </div>
{/if}
