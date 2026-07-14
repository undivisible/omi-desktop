<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Insight from "$lib/components/Insight.svelte";
  import LiveNotes from "$lib/components/LiveNotes.svelte";
  import MemoryGraph from "$lib/components/MemoryGraph.svelte";

  let { memoryPath }: { memoryPath: string } = $props();
  let tab = $state("graph");
  const focusItems = $derived(
    app.nodes.filter((node) => ["project", "technology", "folder"].includes(node.node_type)).slice(0, 30),
  );
</script>

<div class="flex h-full min-h-0 flex-col gap-4">
  <div class="flex gap-1 overflow-x-auto border-b border-[var(--border-subtle)] pb-2">
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'graph' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "graph")}><MaterialIcon name="psychology" size={14} />Graph</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'focus' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "focus")}><MaterialIcon name="center_focus_strong" size={14} />Focus</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'insights' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "insights")}><MaterialIcon name="lightbulb" size={14} />Insights</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'notes' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "notes")}><MaterialIcon name="note" size={14} />Notes</button>
  </div>

  {#if tab === "graph"}
    <div class="flex min-h-[360px] flex-1 flex-col">
      <MemoryGraph nodes={app.nodes} edges={app.edges} path={memoryPath} />
      <p class="mt-2 truncate font-mono text-xs text-[var(--text-muted)]">{memoryPath}</p>
    </div>
  {:else if tab === "focus"}
    <div>
      <p class="mb-3 text-sm text-[var(--text-muted)]">Active focus sessions and tracked apps from your workspace.</p>
      <div class="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
        {#each focusItems as item (item.id)}
          <div class="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-3">
            <div class="flex items-center gap-2 text-xs text-[var(--text-muted)]"><MaterialIcon name="center_focus_strong" size={18} />{item.node_type}</div>
            <div class="mt-2 text-sm font-medium text-[var(--text)]">{item.label}</div>
            <div class="mt-1 text-xs text-[var(--text-muted)]">Focus candidate from memory graph</div>
          </div>
        {/each}
      </div>
    </div>
  {:else if tab === "insights"}
    <div class="min-h-0 flex-1"><Insight /></div>
  {:else}
    <div class="min-h-[300px] flex-1"><LiveNotes /></div>
  {/if}
</div>
