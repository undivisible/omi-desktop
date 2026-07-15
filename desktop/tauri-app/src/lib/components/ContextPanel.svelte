<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Insight from "$lib/components/Insight.svelte";
  import LiveNotes from "$lib/components/LiveNotes.svelte";
  import MemoryGraph from "$lib/components/MemoryGraph.svelte";
  import Focus from "$lib/components/Focus.svelte";

  let { memoryPath }: { memoryPath: string } = $props();
  let tab = $state("insights");
</script>

<div class="flex h-full min-h-0 flex-col gap-4">
  <div class="flex gap-1 overflow-x-auto border-b border-[var(--border-subtle)] pb-2">
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'insights' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "insights")}><MaterialIcon name="auto_awesome" size={14} />Insights</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'graph' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "graph")}><MaterialIcon name="psychology" size={14} />Graph</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'focus' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "focus")}><MaterialIcon name="center_focus_strong" size={14} />Focus</button>
    <button type="button" class="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs {tab === 'notes' ? 'bg-[var(--accent-dim)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:bg-[var(--bg-element)]'}" onclick={() => (tab = "notes")}><MaterialIcon name="note" size={14} />Notes</button>
  </div>

  {#if tab === "insights"}
    <div class="min-h-0 flex-1"><Insight /></div>
  {:else if tab === "graph"}
    <div class="flex min-h-[360px] flex-1 flex-col">
      <MemoryGraph nodes={app.nodes} edges={app.edges} path={memoryPath} />
      <p class="mt-2 truncate font-mono text-xs text-[var(--text-muted)]">{memoryPath}</p>
    </div>
  {:else if tab === "focus"}
    <Focus />
  {:else}
    <div class="min-h-[300px] flex-1"><LiveNotes /></div>
  {/if}
</div>
