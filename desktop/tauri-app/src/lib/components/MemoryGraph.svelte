<script lang="ts">
  import type { MemoryEdge, MemoryNode } from "$lib/tauri";
  import { hasMeaningfulMemoryGraph, renderedKnowledgeGraph } from "$lib/knowledge-graph";

  let {
    nodes,
    edges,
    compact = false,
    bare = false,
    path = "",
  }: {
    nodes: MemoryNode[];
    edges: MemoryEdge[];
    compact?: boolean;
    bare?: boolean;
    path?: string;
  } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let ctx = $state<CanvasRenderingContext2D | null>(null);

  // Simulation state
  let simNodes: SimNode[] = [];
  let simEdges: { source: number; target: number }[] = [];
  let hoveredId: string | null = $state(null);
  let draggedIdx = $state(-1);
  let isPanning = $state(false);
  let panStartX = $state(0);
  let panStartY = $state(0);
  let offsetX = $state(0);
  let offsetY = $state(0);
  let scale = $state(1);
  let animId = $state(0);
  let running = false;
  let settleTimer: number | undefined;
  let canvasW = 800;
  let canvasH = 600;

  const renderedGraph = $derived(renderedKnowledgeGraph(nodes, edges));
  const renderedNodes = $derived(renderedGraph[0]);
  const renderedEdges = $derived(renderedGraph[1]);

  const RADIUS = $derived(compact ? 10 : 16);
  const REPULSION = 8000;
  const ATTRACTION = 0.005;
  const DAMPING = 0.85;
  const CENTER = 0.01;

  type SimNode = {
    id: string;
    label: string;
    type: string;
    x: number;
    y: number;
    vx: number;
    vy: number;
    fx: number;
    fy: number;
    pinned: boolean;
  };

  function colorFor(t: string): string {
    const c: Record<string, string> = {
      user: "var(--text)", agent: "var(--accent)", concept: "var(--text-soft)",
      technology: "#b5b3ad", project: "#4ade80", memory: "#febc2e",
      feature: "#67e8f9", email: "#f472b6", task: "#b5b3ad",
      conversation: "#fb923c",
    };
    return c[t] || "var(--text-muted)";
  }

  function initSim() {
    const nodeMap = new Map<string, number>();
    const cx = canvasW / 2;
    const cy = canvasH / 2;
    simNodes = renderedNodes.map((n, i) => {
      nodeMap.set(n.id, i);
      const angle = (2 * Math.PI * i) / renderedNodes.length;
      const radius = Math.min(Math.min(canvasW, canvasH) * 0.35, 30 + renderedNodes.length * 8);
      return {
        id: n.id, label: n.label, type: n.node_type,
        x: cx + radius * Math.cos(angle),
        y: cy + radius * Math.sin(angle),
        vx: 0, vy: 0, fx: 0, fy: 0, pinned: false,
      };
    });
    simEdges = renderedEdges
      .map(e => ({ source: nodeMap.get(e.source), target: nodeMap.get(e.target) }))
      .filter(e => e.source !== undefined && e.target !== undefined) as { source: number; target: number }[];
  }

  function simulate() {
    if (!simNodes.length) return;
    const n = simNodes.length;
    const cx = canvasW / 2;
    const cy = canvasH / 2;

    // Reset forces
    for (let i = 0; i < n; i++) {
      simNodes[i].fx = 0;
      simNodes[i].fy = 0;
    }

    // Centering
    let gcx = 0, gcy = 0;
    for (let i = 0; i < n; i++) { gcx += simNodes[i].x; gcy += simNodes[i].y; }
    gcx /= n; gcy /= n;
    for (let i = 0; i < n; i++) {
      simNodes[i].fx += (cx - gcx) * CENTER;
      simNodes[i].fy += (cy - gcy) * CENTER;
    }

    // Repulsion (O(n²) for <500 nodes)
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        let dx = simNodes[j].x - simNodes[i].x;
        let dy = simNodes[j].y - simNodes[i].y;
        let dist = Math.sqrt(dx * dx + dy * dy) || 1;
        let force = REPULSION / (dist * dist);
        let fx = (dx / dist) * force;
        let fy = (dy / dist) * force;
        simNodes[i].fx -= fx;
        simNodes[i].fy -= fy;
        simNodes[j].fx += fx;
        simNodes[j].fy += fy;
      }
    }

    // Attraction along edges
    for (const e of simEdges) {
      let dx = simNodes[e.target].x - simNodes[e.source].x;
      let dy = simNodes[e.target].y - simNodes[e.source].y;
      let dist = Math.sqrt(dx * dx + dy * dy) || 1;
      let force = ATTRACTION * (dist - 120);
      let fx = (dx / dist) * force;
      let fy = (dy / dist) * force;
      simNodes[e.source].fx += fx;
      simNodes[e.source].fy += fy;
      simNodes[e.target].fx -= fx;
      simNodes[e.target].fy -= fy;
    }

    // Apply forces
    for (let i = 0; i < n; i++) {
      if (simNodes[i].pinned) continue;
      simNodes[i].vx = (simNodes[i].vx + simNodes[i].fx) * DAMPING;
      simNodes[i].vy = (simNodes[i].vy + simNodes[i].fy) * DAMPING;
      simNodes[i].x += simNodes[i].vx;
      simNodes[i].y += simNodes[i].vy;
    }
  }

  function draw() {
    if (!ctx || !canvas) return;

    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.save();
    ctx.translate(offsetX, offsetY);
    ctx.scale(scale, scale);

    // Edges
    for (const e of simEdges) {
      const src = simNodes[e.source];
      const tgt = simNodes[e.target];
      ctx.beginPath();
      ctx.moveTo(src.x, src.y);
      ctx.lineTo(tgt.x, tgt.y);
      const isHovered = hoveredId === src.id || hoveredId === tgt.id;
      ctx.strokeStyle = isHovered ? "rgba(255,255,255,0.5)" : "rgba(255,255,255,0.12)";
      ctx.lineWidth = isHovered ? 2 : 1;
      ctx.stroke();
    }

    // Nodes
    for (const sn of simNodes) {
      const isHovered = hoveredId === sn.id;
      const r = isHovered ? RADIUS * 1.25 : RADIUS;

      // Glow for hovered
      if (isHovered) {
        ctx.beginPath();
        ctx.arc(sn.x, sn.y, r + 6, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(255,255,255,0.08)";
        ctx.fill();
      }

      // Circle
      ctx.beginPath();
      ctx.arc(sn.x, sn.y, r, 0, Math.PI * 2);
      ctx.fillStyle = colorFor(sn.type);
      ctx.fill();
      if (isHovered) {
        ctx.strokeStyle = "rgba(255,255,255,0.6)";
        ctx.lineWidth = 2;
        ctx.stroke();
      }

      // Label
      if (!compact || isHovered) {
        const label = sn.label.length > 18 ? sn.label.slice(0, 17) + "…" : sn.label;
        ctx.fillStyle = isHovered ? "rgba(255,255,255,0.9)" : "rgba(255,255,255,0.6)";
        ctx.font = "11px system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(label, sn.x, sn.y + r + 14);
      }
    }

    ctx.restore();
  }

  function loop() {
    if (!running) return;
    simulate();
    draw();
    animId = requestAnimationFrame(loop);
  }

  function start() {
    if (running) return;
    running = true;
    loop();
    if (settleTimer) clearTimeout(settleTimer);
    settleTimer = window.setTimeout(stop, 4000);
  }

  function stop() {
    running = false;
    if (animId) { cancelAnimationFrame(animId); animId = 0; }
    if (settleTimer) { clearTimeout(settleTimer); settleTimer = undefined; }
  }

  // Node hit test
  function hitTest(mx: number, my: number): number {
    const x = (mx - offsetX) / scale;
    const y = (my - offsetY) / scale;
    for (let i = simNodes.length - 1; i >= 0; i--) {
      const dx = simNodes[i].x - x;
      const dy = simNodes[i].y - y;
      if (dx * dx + dy * dy < (RADIUS + 8) * (RADIUS + 8)) return i;
    }
    return -1;
  }

  function onPointerDown(e: PointerEvent) {
    if (!canvas) return;
    start();
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const idx = hitTest(mx, my);
    if (idx >= 0) {
      draggedIdx = idx;
      simNodes[idx].pinned = true;
      canvas.style.cursor = "grabbing";
      canvas.setPointerCapture(e.pointerId);
    } else {
      isPanning = true;
      panStartX = mx - offsetX;
      panStartY = my - offsetY;
      canvas.style.cursor = "grabbing";
      canvas.setPointerCapture(e.pointerId);
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;

    if (draggedIdx >= 0) {
      const x = (mx - offsetX) / scale;
      const y = (my - offsetY) / scale;
      simNodes[draggedIdx].x = x;
      simNodes[draggedIdx].y = y;
      simNodes[draggedIdx].vx = 0;
      simNodes[draggedIdx].vy = 0;
      if (!running) draw();
      return;
    }

    if (isPanning) {
      offsetX = mx - panStartX;
      offsetY = my - panStartY;
      if (!running) draw();
      return;
    }

    const idx = hitTest(mx, my);
    hoveredId = idx >= 0 ? simNodes[idx]?.id || null : null;
    canvas.style.cursor = idx >= 0 ? "pointer" : "";
    if (!running) draw();
  }

  function onPointerUp(e: PointerEvent) {
    releaseDrag(e.pointerId);
  }

  function releaseDrag(pointerId?: number) {
    if (draggedIdx >= 0) {
      simNodes[draggedIdx].pinned = false;
      draggedIdx = -1;
    }
    isPanning = false;
    if (canvas) canvas.style.cursor = "";
    if (pointerId !== undefined && canvas?.hasPointerCapture?.(pointerId)) canvas.releasePointerCapture(pointerId);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const delta = e.deltaY > 0 ? 0.9 : 1.1;
    const newScale = Math.max(0.2, Math.min(5, scale * delta));
    // Zoom toward cursor
    if (canvas) {
      const rect = canvas.getBoundingClientRect();
      const mx = e.clientX - rect.left;
      const my = e.clientY - rect.top;
      const wx = (mx - offsetX) / scale;
      const wy = (my - offsetY) / scale;
      scale = newScale;
      offsetX = mx - wx * scale;
      offsetY = my - wy * scale;
    } else {
      scale = newScale;
    }
    if (!running) draw();
  }

  function onResize() {
    if (!canvas) return;
    const parent = canvas.parentElement;
    if (parent) {
      const width = Math.floor(parent.clientWidth * devicePixelRatio);
      const height = Math.floor(parent.clientHeight * devicePixelRatio);
      if (canvas.width === width && canvas.height === height) return;
      canvas.width = width;
      canvas.height = height;
      canvas.style.width = `${parent.clientWidth}px`;
      canvas.style.height = `${parent.clientHeight}px`;
      canvasW = parent.clientWidth;
      canvasH = parent.clientHeight;
      ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
        draw();
      }
    }
  }

  // Reinit when nodes change
  $effect(() => {
    if (canvas && renderedNodes.length) {
      initSim();
      start();
    }
    return () => stop();
  });

  $effect(() => {
    if (canvas) {
      onResize();
      const ro = new ResizeObserver(onResize);
      ro.observe(canvas.parentElement!);
      return () => { ro.disconnect(); stop(); };
    }
  });
</script>

<div class={`flex min-h-0 flex-col ${compact ? "max-h-full" : "h-full"}`}>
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
      <div class="relative flex min-h-[240px] flex-1 items-center justify-center overflow-hidden">
        <canvas
          bind:this={canvas}
          aria-label="Force-directed memory graph"
          class="block touch-none"
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerUp}
          onpointercancel={(event) => releaseDrag(event.pointerId)}
          onlostpointercapture={() => releaseDrag()}
          onwheel={onWheel}
        ></canvas>
      </div>
    {/if}
  {:else}
    <div class={`relative min-h-[240px] flex-1 overflow-hidden ${bare ? "" : "rounded-[var(--radius)] border border-[var(--border-subtle)] bg-[var(--bg)]"}`}>
      <canvas
        bind:this={canvas}
        aria-label="Force-directed memory graph"
        class="block touch-none"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={(event) => releaseDrag(event.pointerId)}
        onlostpointercapture={() => releaseDrag()}
        onwheel={onWheel}
      ></canvas>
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
</div>
