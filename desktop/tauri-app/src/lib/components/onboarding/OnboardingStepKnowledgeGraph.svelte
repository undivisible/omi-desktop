<script lang="ts">
  import MemoryGraph from "../MemoryGraph.svelte";
  import type { MemoryEdge, MemoryNode } from "$lib/tauri";

  let { nodes, edges, next }: { nodes: MemoryNode[]; edges: MemoryEdge[]; next: () => void } = $props();
</script>

<div class="mx-auto flex h-full w-full max-w-[720px] flex-col px-6 pb-8 pt-10 sm:px-10">
  <div class="mb-5 text-center">
    <h1 class="m-0 text-3xl font-bold tracking-tight text-[var(--text)]">What I know about you</h1>
    <p class="mx-auto mt-2 max-w-[480px] text-[15px] leading-6 text-[var(--text-muted)]">
      Your memories connect here so Omi can keep context without asking you to repeat yourself.
    </p>
  </div>
  <div class="min-h-0 flex-1 rounded-[24px] border border-[var(--border-subtle)] p-4">
    <MemoryGraph {nodes} {edges} />
  </div>
  <button class="mt-5 h-14 w-full rounded-full border-0 bg-[var(--text)] text-base font-semibold text-[var(--bg)]" onclick={next}>
    Continue
  </button>
</div>
