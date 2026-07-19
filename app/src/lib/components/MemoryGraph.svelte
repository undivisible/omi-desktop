<script lang="ts">
  import type { MemoryEdge, MemoryNode } from "$lib/tauri";
  import { hasMeaningfulMemoryGraph, renderedKnowledgeGraph } from "$lib/knowledge-graph";
  import type { ForceGraph3DInstance, NodeObject } from "3d-force-graph";

  type GraphApi = { focusNode: (nodeId: string) => void; resetView: () => void };

  type Props = {
    nodes: MemoryNode[];
    edges: MemoryEdge[];
    compact?: boolean;
    bare?: boolean;
    path?: string;
    fullscreen?: boolean;
    focusedNodeId?: string | null;
    filterQuery?: string;
    onGraphReady?: (api: GraphApi) => void;
  };

  let {
    nodes,
    edges,
    compact = false,
    bare = false,
    path = "",
    fullscreen = false,
    focusedNodeId = null,
    filterQuery = "",
    onGraphReady = () => {},
  }: Props = $props();

  let container = $state<HTMLDivElement | null>(null);
  let graphInstance = $state<ForceGraph3DInstance | null>(null);
  let initialFitDone = false;

  const renderedGraph = $derived(renderedKnowledgeGraph(nodes, edges));
  const renderedNodes = $derived(renderedGraph[0]);
  const renderedEdges = $derived(renderedGraph[1]);

  const BASE_VAL = $derived(compact ? 1 : 2);

  const NODE_CATEGORIES: { type: string; label: string; color: string }[] = [
    { type: "person", label: "People", color: "#00ffff" },
    { type: "place", label: "Places", color: "#00ff9d" },
    { type: "organization", label: "Organizations", color: "#ffab40" },
    { type: "thing", label: "Things", color: "#448aff" },
    { type: "agent", label: "People", color: "#00ffff" },
    { type: "project", label: "Projects", color: "#4ade80" },
    { type: "technology", label: "Tech", color: "#448aff" },
    { type: "concept", label: "Concepts", color: "#448aff" },
    { type: "memory", label: "Memories", color: "#febc2e" },
    { type: "feature", label: "Features", color: "#67e8f9" },
    { type: "email", label: "Emails", color: "#f472b6" },
    { type: "task", label: "Tasks", color: "#b5b3ad" },
    { type: "conversation", label: "Conversations", color: "#fb923c" },
    { type: "document", label: "Documents", color: "#a78bfa" },
    { type: "application", label: "Applications", color: "#448aff" },
  ];

  const presentCategories = $derived(
    NODE_CATEGORIES.filter((c) =>
      renderedNodes.some((n) => n.node_type === c.type),
    ),
  );

  function colorFor(t: string): string {
    const c: Record<string, string> = {
      user: "#e8e6e3", agent: "#00ffff", person: "#00ffff",
      place: "#00ff9d", organization: "#ffab40", thing: "#448aff",
      concept: "#448aff", technology: "#448aff", project: "#4ade80",
      memory: "#febc2e", feature: "#67e8f9", email: "#f472b6",
      task: "#448aff", conversation: "#fb923c", document: "#a78bfa",
      application: "#448aff", scan: "#00ff9d",
    };
    return c[t] || "#448aff";
  }

  const lowerFilter = $derived(filterQuery.trim().toLowerCase());

  function nodeMatches(n: MemoryNode): boolean {
    if (!lowerFilter) return true;
    return (
      n.label.toLowerCase().includes(lowerFilter) ||
      n.node_type.toLowerCase().includes(lowerFilter)
    );
  }

  function buildGraphData() {
    const matchSet = new Set(renderedNodes.filter(nodeMatches).map((n) => n.id));
    const graphNodes: NodeObject[] = renderedNodes.map((n) => {
      const matches = matchSet.has(n.id);
      const isFocused = focusedNodeId === n.id;
      return {
        id: n.id,
        name: n.label,
        node_type: n.node_type,
        val: isFocused ? BASE_VAL * 3.375 : BASE_VAL,
        color: lowerFilter && !matches ? "#333" : colorFor(n.node_type),
        __dimmed: lowerFilter && !matches,
      };
    });
    const graphLinks = renderedEdges
      .filter((e) => matchSet.has(e.source) && matchSet.has(e.target))
      .map((e) => ({
        source: e.source,
        target: e.target,
        __dimmed: lowerFilter && !(matchSet.has(e.source) && matchSet.has(e.target)),
      }));
    return { nodes: graphNodes, links: graphLinks };
  }

  function zoomToNode(nodeId: string) {
    if (!graphInstance) return;
    const data = graphInstance.graphData();
    const node = data.nodes.find((n) => (n as { id?: string }).id === nodeId);
    if (!node) return;
    const n = node as { x?: number; y?: number; z?: number };
    const distance = 150;
    graphInstance.cameraPosition(
      { x: n.x ?? 0, y: n.y ?? 0, z: (n.z ?? 0) + distance },
      { x: n.x ?? 0, y: n.y ?? 0, z: n.z ?? 0 },
      600,
    );
  }

  function resetView() {
    if (!graphInstance) return;
    graphInstance.zoomToFit(500, 60);
  }

  $effect(() => {
    if (!container) return;
    let destroyed = false;
    let resizeObserver: ResizeObserver | null = null;

    (async () => {
      const ForceGraph3D = (await import("3d-force-graph")).default;
      if (destroyed || !container) return;

      const graph = new ForceGraph3D(container)
        .backgroundColor("rgba(0,0,0,0)")
        .nodeRelSize(5)
        .nodeLabel((n: NodeObject) => (n as { name?: string }).name ?? "")
        .nodeColor((n: NodeObject) => (n as { color?: string }).color ?? "#888")
        .nodeVal((n: NodeObject) => (n as { val?: number }).val ?? 1)
        .linkColor((l: object) => {
          const dimmed = (l as { __dimmed?: boolean }).__dimmed;
          return dimmed ? "rgba(255,255,255,0.04)" : "rgba(255,255,255,0.15)";
        })
        .linkWidth(1)
        .nodeOpacity(0.9)
        .showNavInfo(false);

      const charge = graph.d3Force("charge");
      if (charge) charge.strength(-200);
      const link = graph.d3Force("link");
      if (link) link.distance(60);

      const w = container.clientWidth || 800;
      const h = container.clientHeight || 600;
      graph.width(w).height(h);

      graphInstance = graph;

      resizeObserver = new ResizeObserver(() => {
        if (!container || !graphInstance) return;
        graphInstance.width(container.clientWidth).height(container.clientHeight);
      });
      resizeObserver.observe(container);

      onGraphReady({ focusNode: zoomToNode, resetView });
    })();

    return () => {
      destroyed = true;
      initialFitDone = false;
      if (resizeObserver) resizeObserver.disconnect();
      if (graphInstance) {
        graphInstance._destructor();
        graphInstance = null;
      }
    };
  });

  $effect(() => {
    if (!graphInstance) return;
    const data = buildGraphData();
    graphInstance.graphData(data);
    if (!initialFitDone && data.nodes.length) {
      initialFitDone = true;
      setTimeout(() => graphInstance?.zoomToFit(800, 60), 500);
    }
  });
</script>

<div class={fullscreen ? "absolute inset-0 overflow-hidden" : `flex min-h-0 flex-col ${compact ? "max-h-full" : "h-full"}`}>
  {#if fullscreen}
    <div
      bind:this={container}
      aria-label="Force-directed memory graph"
      class="absolute inset-0 touch-none"
    ></div>
    {#if presentCategories.length > 1}
      <div class="pointer-events-none absolute bottom-3 left-3 z-10 flex flex-wrap gap-x-3 gap-y-1 max-w-[260px]">
        {#each presentCategories as cat (cat.type)}
          <div class="flex items-center gap-1.5 text-[10px] text-text-muted">
            <span class="h-2 w-2 rounded-full" style={`background:${cat.color}`}></span>
            {cat.label}
          </div>
        {/each}
      </div>
    {/if}
  {:else}
  {#if !bare}
    <div class="mb-1.5 flex shrink-0 items-baseline justify-between">
      <h3 class="m-0 text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--text-soft)]">Memory graph</h3>
      <span class="text-[11px] text-[var(--text-muted)]">{renderedNodes.length}{nodes.length > renderedNodes.length ? ` of ${nodes.length}` : ""} nodes · {renderedEdges.length} edges</span>
    </div>
    {#if path && !compact}
      <div class="mb-1.5 shrink-0 overflow-hidden text-ellipsis whitespace-nowrap font-[var(--mono)] text-[10px] text-[var(--text-muted)]" title={path}>{path}</div>
    {/if}
  {/if}
  {#if !hasMeaningfulMemoryGraph(nodes)}
    {#if !bare}
      <div class="rounded-[var(--radius)] border border-dashed border-[var(--border-subtle)] p-6 text-center text-[13px] text-[var(--text-muted)]">Your graph will appear after Omi has saved memories from chats, scans, or imports.</div>
    {:else}
      <div class="relative flex min-h-[280px] flex-1 items-center justify-center overflow-hidden">
        <div
          bind:this={container}
          aria-label="Force-directed memory graph"
          class="absolute inset-0 touch-none"
        ></div>
        {#if renderedNodes.length}
          <button class="absolute right-2 top-2 border border-[var(--border-subtle)] bg-[var(--bg)] px-2 py-1 text-[10px] text-[var(--text-muted)] hover:text-[var(--text)]" type="button" onclick={resetView}>Fit graph</button>
        {/if}
      </div>
    {/if}
  {:else}
    <div class={`relative min-h-[280px] flex-1 overflow-hidden ${bare ? "" : "rounded-[var(--radius)] border border-[var(--border-subtle)] bg-[var(--bg)]"}`}>
      <div
        bind:this={container}
        aria-label="Force-directed memory graph"
        class="absolute inset-0 touch-none"
      ></div>
      <button class="absolute right-2 top-2 border border-[var(--border-subtle)] bg-[var(--bg)] px-2 py-1 text-[10px] text-[var(--text-muted)] hover:text-[var(--text)]" type="button" onclick={resetView}>Fit graph</button>
    </div>
  {/if}
  {#if compact && nodes.length}
    <ul class="mt-2 flex max-h-[140px] shrink-0 list-none flex-col gap-1 overflow-auto p-0">
      {#each nodes.slice(0, 10) as n (n.id)}
        <li class="flex min-w-0 items-center gap-1.5 overflow-hidden text-ellipsis whitespace-nowrap text-[11px] text-[var(--text-soft)]"><span class="h-1.5 w-1.5 shrink-0 rounded-full" style={`background:${colorFor(n.node_type)}`}></span>{n.label}</li>
      {/each}
      {#if nodes.length > 10}
        <li class="text-[11px] text-[var(--text-muted)]">+{nodes.length - 10} more</li>
      {/if}
    </ul>
  {/if}
  {/if}
</div>
